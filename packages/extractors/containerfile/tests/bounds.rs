//! Hostile text costs a skipped instruction, named by its line, never memory or time: variable expansion and the
//! script given to the shell parser are bounded.

use projections_extractor_containerfile::{MAX_EXPANDED, MAX_FILE_EXPANDED, Options, defaults, extract, parse};
use serde_json::Value;
use std::time::{Duration, Instant};

fn extraction(text: &str) -> Value {
    extract(vec![parse("Dockerfile", text).unwrap()], defaults(&Options::default())).unwrap()
}

fn limitations(extraction: &Value) -> Vec<String> {
    extraction["metadata"]["limitations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|limitation| limitation.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_variable_doubled_line_after_line_is_skipped_past_the_limit() {
    let mut text = String::from("FROM alpine:3.20\nARG A=fixture-secret-0123456789\n");
    for _ in 0..40 {
        text.push_str("ARG A=\"${A}${A}\"\n");
    }
    text.push_str("RUN curl -fsSLO https://example.test/tool/1.0.0/tool.tgz?q=$A\n");
    let started = Instant::now();
    let extraction = extraction(&text);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    let limitations = limitations(&extraction);
    // 30 bytes doubled 11 times is 61,440 bytes; the 12th doubling, on line 14, is past the limit.
    let skipped = format!("Skipped the ARG on line 14, whose variables expand past {MAX_EXPANDED} bytes in Dockerfile.");
    assert!(limitations.contains(&skipped), "{limitations:#?}");
    let text = extraction.to_string();
    assert!(!text.contains("fixture-secret"), "never quoted");
    assert!(text.len() < 64 * 1024, "{} bytes", text.len());
}

#[test]
fn a_run_expanding_past_the_limit_is_skipped_by_its_line() {
    let half = "x".repeat(MAX_EXPANDED / 2 + 1);
    let text = format!("FROM alpine:3.20\nARG A={half}\nRUN apk add $A $A\nRUN apk add curl\n");
    let extraction = extraction(&text);
    let limitations = limitations(&extraction);
    let skipped = format!("Skipped the RUN on line 3, whose variables expand past {MAX_EXPANDED} bytes in Dockerfile.");
    assert!(limitations.contains(&skipped), "{limitations:#?}");
    assert!(extraction.to_string().contains("package:Dockerfile#alpine/apk/curl"));
}

#[test]
fn a_run_longer_than_the_parser_is_given_is_skipped_by_its_line() {
    let words = "true && ".repeat(10_000);
    let text = format!("FROM alpine:3.20\nRUN {words}apk add jq\nRUN apk add curl\n");
    let extraction = extraction(&text);
    let limitations = limitations(&extraction);
    assert!(
        limitations.contains(&"Skipped the RUN on line 2, whose script is longer than the shell parser is given in Dockerfile.".to_owned()),
        "{limitations:#?}"
    );
    let text = extraction.to_string();
    assert!(!text.contains("apk/jq") && text.contains("apk/curl"), "{text}");
}

#[test]
fn a_long_value_copied_line_after_line_is_skipped_past_the_file_limit() {
    let mut text = String::from("FROM alpine:3.20\nARG A=fixture-secret-0123456789\n");
    for _ in 0..11 {
        text.push_str("ARG A=\"${A}${A}\"\n");
    }
    // Each line adds 60 KiB; 200 of them would hold 12 MiB.
    for n in 0..200 {
        text.push_str(&format!("ENV B{n}=$A\n"));
    }
    text.push_str("RUN apk add curl\n");
    let started = Instant::now();
    let extraction = extraction(&text);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    let limitations = limitations(&extraction);
    let past = format!("whose variables expand past the {MAX_FILE_EXPANDED} bytes a file's may expand to in all");
    let skipped: Vec<&String> = limitations.iter().filter(|note| note.contains(&past)).collect();
    assert!(
        skipped.first().is_some_and(|note| note.starts_with("Skipped the ENV on line ")),
        "{limitations:#?}"
    );
    assert!(
        limitations
            .iter()
            .any(|note| note.starts_with("Skipped ") && note.ends_with(" more.")),
        "{limitations:#?}"
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-secret"), "never quoted");
    assert!(text.contains("package:Dockerfile#alpine/apk/curl"), "what adds nothing still reads");
}

#[test]
fn env_inherited_stage_after_stage_is_skipped_past_the_file_limit() {
    let mut text = String::from("FROM alpine:3.20 AS s0\nARG A=fixture-secret-0123456789\n");
    for _ in 0..11 {
        text.push_str("ARG A=\"${A}${A}\"\n");
    }
    text.push_str("ENV A=$A\n");
    // Each stage built on the one before copies its 60 KiB of ENV; 200 of them would hold 12 MiB.
    for n in 1..200 {
        text.push_str(&format!("FROM s{} AS s{n}\n", n - 1));
    }
    text.push_str("RUN apk add curl\n");
    let started = Instant::now();
    let extraction = extraction(&text);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    let limitations = limitations(&extraction);
    let past = format!("inherits, past the {MAX_FILE_EXPANDED} bytes a file's variables may expand to in all");
    assert!(
        limitations
            .iter()
            .any(|note| note.starts_with("Skipped the ENV the FROM on line ") && note.contains(&past)),
        "{limitations:#?}"
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-secret"), "never quoted");
    assert!(text.contains("package:Dockerfile#s199/apk/curl"), "{text}");
}

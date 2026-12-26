//! spring-di's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and input,
//! byte for byte, so a change to how it is built can prove its output unchanged.
//!
//! The cases that answer each tool like the real one (a failed build, a missing JDK, a helper's diagnosis) always run.
//! The cases that build the fixture application with Gradle and Maven and run its context with the user's JDK need
//! them, and the network for the application's dependencies, so they run with `PROJECTIONS_NATIVE_SPRING=1` (or
//! `PROJECTIONS_NATIVE_TESTS=1`), as `packages/cli/tests/native_tools/spring.rs` does; the application's own logging
//! (timestamps, process IDs) is their diagnostics, so only their extraction or failure is pinned.

use projections_extractor_sdk::{Context, Failure, Output, testing};
use projections_extractor_spring_beans::{Application, Model, VOCABULARY, analyze, compose, defaults, options};
use projections_extractor_spring_di::{ID, collect};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn goldens() -> PathBuf {
    fixtures().join("goldens")
}

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// `text` without `root`'s spelling, so a golden doesn't depend on where the test ran.
fn portable(text: &str, root: &Path) -> String {
    let mut text = text.to_owned();
    for spelling in [root.canonicalize().unwrap_or_else(|_| root.to_path_buf()), root.to_path_buf()] {
        text = text.replace(&*spelling.to_string_lossy(), "<root>");
    }
    // The extraction's scratch directory, which a failure can name (a class file the build wrote there).
    let marker = std::env::temp_dir().join(SCRATCH).to_string_lossy().into_owned();
    while let Some(start) = text.find(&marker) {
        let name = start + marker.len();
        let end = text[name..].find(std::path::MAIN_SEPARATOR).map_or(text.len(), |at| name + at);
        text.replace_range(start..end, "<scratch>");
    }
    // A missing file, as the system says it (a build that wrote no report), spelled as Linux does.
    for code in MISSING_FILE_CODES {
        text = text.replace(&std::io::Error::from_raw_os_error(*code).to_string(), MISSING_FILE);
    }
    text
}

/// How Linux says a file is missing, as the goldens spell it.
const MISSING_FILE: &str = "No such file or directory (os error 2)";
/// The system's error codes for a missing file: Windows also says a missing directory on its path with its own.
#[cfg(windows)]
const MISSING_FILE_CODES: &[i32] = &[2, 3];
#[cfg(not(windows))]
const MISSING_FILE_CODES: &[i32] = &[2];

/// The start of an extraction's scratch directory's name, in the system's temporary directory.
const SCRATCH: &str = ".projections-spring-";

/// Pins what collecting with `cx` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`), and, with
/// `diagnostics`, its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, cx: &Context, root: &Path, diagnostics: bool) {
    match testing::extract(cx, collect) {
        Ok(extraction) => golden(
            &goldens().join(format!("{name}.json")),
            &portable(&format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()), root),
        ),
        Err(error) => golden(&goldens().join(format!("{name}.txt")), &portable(&format!("{error:#}\n"), root)),
    }
    if !diagnostics {
        return;
    }
    let written = cx.diagnostics();
    let file = goldens().join(format!("{name}.diagnostics.txt"));
    if !written.is_empty() || file.exists() {
        golden(&file, &portable(&written, root));
    }
}

fn definition(inputs: Value) -> Value {
    json!({"id": "beans", "extractor": ID, "inputs": inputs})
}

/// A scratch revision under the workspace's `target/`, named for the case.
fn scratch(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/spring-di-output-tests")
        .join(format!("{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// What each tool answers, by its name (`gradle`, `mvn`, `javac`, `java`): its output, or how it failed. A tool
/// without an answer is missing.
#[derive(Clone, Default)]
struct Tools {
    gradle: Option<Answer>,
    maven: Option<Answer>,
    javac: Option<Answer>,
    java: Option<Answer>,
    /// The runtime classpath and class directories the build reports, one line each; none writes no report.
    report: Option<&'static str>,
}

#[derive(Clone)]
enum Answer {
    Writes(&'static str, &'static str),
    Fails(&'static str, &'static str),
}

/// Pins a run of `inputs` on an empty project with a build of its own, whose tools answer as `tools` says.
fn orchestrated(name: &str, inputs: Value, tools: Tools) {
    let root = scratch(name);
    fs::write(root.join("build.gradle"), "plugins { id 'java' }\n").unwrap();
    fs::write(root.join("pom.xml"), "<project/>\n").unwrap();
    let cx = testing::trusted(&root, definition(inputs)).with_tools(move |call| {
        let argv = call.argv;
        let tool = Path::new(&argv[0]).file_stem().unwrap().to_string_lossy().into_owned();
        let report = argv.iter().find_map(|arg| {
            arg.strip_prefix("-Pprojections.output=")
                .or_else(|| arg.strip_prefix("-Dmdep.outputFile="))
        });
        let answer = match tool.as_str() {
            "gradle" => tools.gradle.clone(),
            "mvn" => tools.maven.clone(),
            "javac" => tools.javac.clone(),
            "java" => tools.java.clone(),
            _ => None,
        };
        let Some(answer) = answer else {
            let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file");
            return Err(anyhow::Error::new(missing).context(format!("Could not start {}", argv[0])));
        };
        if let (Some(file), Some(text)) = (report, tools.report) {
            fs::write(file, text)?;
        }
        match answer {
            Answer::Writes(stdout, stderr) => Ok(Output {
                stdout: stdout.into(),
                stderr: stderr.into(),
            }),
            Answer::Fails(stdout, stderr) => Err(Failure {
                message: format!("{} exited with exit code 1", argv[0]),
                stdout: stdout.into(),
                stderr: stderr.into(),
            }
            .into()),
        }
    });
    check(name, &cx, &root, true);
    let _ = fs::remove_dir_all(&root);
}

const CLASSPATH: &str = "/deps/spring-core.jar:/build/classes\n/build/classes\n";

/// What javac writes about the application's sources while the build succeeds.
const WARNINGS: &str = "/app/src/main/java/com/example/Client.java:31: warning: Not generating getKey(): A method with that name already exists\nNote: Recompile with -Xlint:deprecation for details.\n2 warnings\n";

/// The helper's diagnosis after the application's logging and stack trace, and its shutdown's logging after it.
const DIAGNOSED: &str = "2026-12-08T10:00:00.000Z ERROR 1 --- [main] o.s.boot.SpringApplication : Application run failed\n\
org.springframework.beans.factory.BeanCreationException: Error creating bean with name 'client'\n\
\tat org.springframework.beans.factory.support.AbstractAutowireCapableBeanFactory.doCreateBean(AbstractAutowireCapableBeanFactory.java:1)\n\
Caused by: java.net.ConnectException: Connection refused\n\n\
Projections.Spring failure:\n\
com.example.App's application context can't start without a service it connects to while starting (java.net.ConnectException: Connection refused). Activate a profile that uses an embedded database or other in-process alternatives (inputs.profiles), or set inputs.properties to reach a running service.\n\
2026-12-08T10:00:00.100Z INFO 1 --- [ionShutdownHook] o.s.b.SpringApplicationShutdownHook : closed\n";

fn built(report: &'static str) -> Tools {
    Tools {
        gradle: Some(Answer::Writes("", "")),
        maven: Some(Answer::Writes("", "")),
        javac: Some(Answer::Writes("", WARNINGS)),
        report: Some(report),
        ..Tools::default()
    }
}

#[test]
fn snapshots_inputs_and_trust() {
    let root = fixtures();
    let pinned = |name: &str, inputs: Value| check(name, &testing::trusted(&root, definition(inputs)), &root, true);
    pinned("snapshot", json!({"snapshot": "spring.json"}));
    pinned("snapshot-absent", json!({"snapshot": "missing.json"}));
    check(
        "untrusted",
        &testing::context(&root, definition(json!({"project": "app"}))),
        &root,
        true,
    );
    pinned("project-absent", json!({"project": "missing"}));
    pinned("project-file", json!({"project": "spring.json"}));
    pinned("no-build", json!({}));
    pinned("build-invalid", json!({"project": "app", "build": "ant"}));
    pinned("include-invalid", json!({"project": "app", "include": "some"}));
    pinned("properties-not-strings", json!({"project": "app", "properties": {"a": 1}}));
    pinned("properties-multiline", json!({"project": "app", "properties": {"a": "x\ny"}}));
    pinned("profiles-invalid", json!({"project": "app", "profiles": "demo"}));
    pinned("gradle-missing", json!({"project": "app"}));
    pinned("maven-missing", json!({"project": "app", "build": "maven"}));
}

#[test]
fn builds() {
    let gradle = json!({"build": "gradle", "mainClass": "com.example.App"});
    let maven = json!({"build": "maven", "mainClass": "com.example.App"});
    let failed = |stdout, stderr| Tools {
        gradle: Some(Answer::Fails(stdout, stderr)),
        maven: Some(Answer::Fails(stdout, stderr)),
        ..Tools::default()
    };
    // Maven reports its errors on stdout.
    orchestrated(
        "maven-failed",
        maven.clone(),
        failed("[ERROR] No compiler is provided in this environment\n", ""),
    );
    orchestrated(
        "gradle-failed",
        gradle.clone(),
        failed("", "Cannot find a Java installation matching languageVersion=17\n"),
    );
    orchestrated(
        "gradle-not-java",
        gradle.clone(),
        failed("", "Task 'projectionsClasspath' not found in root project 'app'.\n"),
    );
    let unreported = Tools {
        gradle: Some(Answer::Writes("", "")),
        maven: Some(Answer::Writes("", "")),
        ..Tools::default()
    };
    orchestrated("gradle-unreported", gradle.clone(), unreported.clone());
    orchestrated("maven-unreported", maven.clone(), unreported);
    orchestrated("gradle-empty-classpath", gradle.clone(), built("\n\n"));
    orchestrated("maven-classes-only", maven.clone(), built(""));
}

#[test]
fn the_helper() {
    let gradle = json!({"build": "gradle"});
    orchestrated(
        "javac-missing",
        gradle.clone(),
        Tools {
            javac: None,
            ..built(CLASSPATH)
        },
    );
    orchestrated(
        "javac-boot-2",
        gradle.clone(),
        Tools {
            javac: Some(Answer::Fails(
                "",
                "/helper/projections/spring/Extractor.java:21: error: cannot find symbol\nimport org.springframework.boot.SpringApplicationHook;\n",
            )),
            ..built(CLASSPATH)
        },
    );
    orchestrated(
        "javac-failed",
        gradle.clone(),
        Tools {
            javac: Some(Answer::Fails("", "error: invalid source release: 17\n")),
            ..built(CLASSPATH)
        },
    );
    orchestrated("java-missing", gradle.clone(), built(CLASSPATH));
    orchestrated(
        "helper-diagnosed",
        gradle.clone(),
        Tools {
            java: Some(Answer::Fails("", DIAGNOSED)),
            ..built(CLASSPATH)
        },
    );
    orchestrated(
        "helper-undiagnosed",
        gradle.clone(),
        Tools {
            java: Some(Answer::Fails(
                "",
                "Error: Could not find or load main class projections.spring.Extractor\n",
            )),
            ..built(CLASSPATH)
        },
    );
    orchestrated(
        "helper-not-json",
        gradle,
        Tools {
            java: Some(Answer::Writes("Started OrdersApplication\n", "")),
            ..built(CLASSPATH)
        },
    );
}

/// Whether the native suite is selected.
fn native() -> bool {
    ["PROJECTIONS_NATIVE_SPRING", "PROJECTIONS_NATIVE_TESTS"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| value == "1"))
}

/// The fixture application (with `overlays` copied over it) built and run with the user's JDK, Gradle and Maven.
fn native_case(name: &str, overlays: &[&str], inputs: Value) {
    let root = scratch(name);
    copy(&fixtures().join("app"), &root);
    for overlay in overlays {
        copy(&fixtures().join(overlay), &root);
    }
    let cx = Context::new(ID, testing::request(&root, definition(inputs), true)).unwrap();
    check(name, &cx, &root, false);
    if name == MODELED {
        let application = Application::read(&cx, &options(cx.definition()).unwrap()).unwrap().unwrap();
        let model = analyze(&cx, &application).unwrap();
        golden(
            &goldens().join(format!("{name}.model.json")),
            &pretty(&serde_json::to_value(model).unwrap()),
        );
    }
    let _ = fs::remove_dir_all(&root);
}

/// The native case whose bean model, as the helper writes it, is pinned beside its extraction (`<name>.model.json`),
/// so the stages' drawing of it is checked without a JDK.
const MODELED: &str = "gradle";

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

/// The default stages draw the pinned bean model of the fixture application as the built-in drew it, byte for byte.
#[test]
fn the_default_stages_draw_the_pinned_bean_model() {
    let model: Model = serde_json::from_str(&fs::read_to_string(goldens().join(format!("{MODELED}.model.json"))).unwrap()).unwrap();
    let root = fixtures();
    let cx = testing::trusted(&root, definition(json!({"project": "app"})));
    let extraction = testing::extract(&cx, |cx| {
        let options = options(cx.definition())?;
        Application::read(cx, &options)?.expect("the fixture application");
        let mut extraction = compose(model, &defaults(&options))?;
        extraction["vocabularies"] = json!([VOCABULARY]);
        Ok(extraction)
    })
    .unwrap();
    let expected = fs::read_to_string(goldens().join(format!("{MODELED}.json"))).unwrap();
    assert!(
        pretty(&extraction) == expected,
        "the passes draw {MODELED}.model.json differently from {MODELED}.json"
    );
}

#[test]
fn native_spring_boot_contexts() {
    if !native() {
        return;
    }
    native_case("gradle", &[], json!({}));
    native_case("gradle-after", &["after"], json!({}));
    native_case(
        "gradle-all",
        &[],
        json!({"include": "all", "properties": {"spring.docker.compose.enabled": "true"}}),
    );
    native_case(
        "gradle-properties",
        &[],
        json!({"profiles": ["demo", "local"], "properties": {"orders.fraud-check.enabled": "false"}, "mainClass": "com.example.orders.OrdersApplication"}),
    );
    native_case("maven", &[], json!({"build": "maven"}));
    native_case("maven-after", &["after"], json!({"build": "maven"}));
    native_case("maven-all", &[], json!({"build": "maven", "include": "all"}));
    native_case(
        "unreachable",
        &["unreachable"],
        json!({"properties": {"spring.datasource.url": "jdbc:h2:tcp://127.0.0.1:1/orders"}}),
    );
    native_case("main-class-missing", &[], json!({"mainClass": "com.example.Missing"}));
}

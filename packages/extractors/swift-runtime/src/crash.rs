//! What Swift's backtracer reported of a crash in a tool's stderr, for a failure to say what crashed and where: its
//! output ends with registers and loaded images, so the end a failure otherwise keeps holds neither.

/// The most of a crash report a failure keeps, in bytes: it stays inside the 4,096 characters of an extractor's stderr
/// that the runner shows, with the extractor's context around it.
const CRASH_SHOWN: usize = 3 * 1024;

/// What marks a crash in the backtracer's report: `*** Program crashed: Bad pointer dereference at 0x0 ***`.
const CRASHED: &str = "Program crashed: ";

/// The crash `stderr` reports, if any: from its `Program crashed` line through the crashed thread's frames, up to the
/// next thread, its registers or its images, at most [`CRASH_SHOWN`] bytes of whole lines.
pub(crate) fn crash_report(stderr: &str) -> Option<String> {
    let start = stderr.find(CRASHED)?;
    let from = stderr[..start].rfind('\n').map_or(0, |newline| newline + 1);
    let mut kept = String::new();
    let mut threads = 0;
    for line in stderr[from..].lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Registers") || trimmed.starts_with("Images") {
            break;
        }
        if trimmed.starts_with("Thread ") {
            threads += 1;
            if threads > 1 {
                break;
            }
        }
        if trimmed.is_empty() {
            continue;
        }
        if kept.len() + line.len() + 1 > CRASH_SHOWN {
            break;
        }
        kept.push_str(line.trim_end());
        kept.push('\n');
    }
    Some(kept.trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::crash_report;

    #[test]
    fn a_crash_keeps_its_reason_and_the_crashed_thread_not_the_others_registers_or_images() {
        let stderr = [
            "Building for production...",
            "",
            "*** Program crashed: Bad pointer dereference at 0x0000000000000000 ***",
            "",
            "Thread 7 crashed:",
            "",
            "0 0x00007f0000000001 BuildPlan.plan() + 52 in swift-package at /swiftpm/BuildPlan.swift:42:7",
            "1 [ra] 0x00007f0000000002 closure in Workspace.load() + 40 in swift-package",
            "",
            "Thread 19 \"DispatchWorker\":",
            "0 0x00007f0000000003 <unknown> in libc.so.6",
            "",
            "Registers:",
            "rax 0x0000000000000007",
            "",
            "Images (68 omitted):",
        ]
        .join("\n");
        assert_eq!(
            crash_report(&stderr).unwrap(),
            [
                "*** Program crashed: Bad pointer dereference at 0x0000000000000000 ***",
                "Thread 7 crashed:",
                "0 0x00007f0000000001 BuildPlan.plan() + 52 in swift-package at /swiftpm/BuildPlan.swift:42:7",
                "1 [ra] 0x00007f0000000002 closure in Workspace.load() + 40 in swift-package",
            ]
            .join("\n")
        );
    }

    #[test]
    fn a_long_crashed_thread_is_cut_at_a_line_within_the_bound_and_a_failure_without_a_crash_has_none() {
        let frames: Vec<String> = (0..200)
            .map(|index| format!("{index} [ra] 0x00007f00000000{index:02x} frame{index} in libswiftCore.so"))
            .collect();
        let stderr = format!("*** Program crashed: Aborted ***\nThread 0 crashed:\n{}\n", frames.join("\n"));
        let report = crash_report(&stderr).unwrap();
        assert!(report.len() <= super::CRASH_SHOWN, "{}", report.len());
        assert!(report.ends_with("in libswiftCore.so"), "{report}");
        assert_eq!(crash_report("error: no such module 'Foundation'\n"), None);
    }
}

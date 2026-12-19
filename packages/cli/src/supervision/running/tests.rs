use super::*;
use std::os::unix::{fs::PermissionsExt, process::CommandExt};
use std::process::{Child, Command, Stdio};

/// A private records directory in a slot.
fn slot() -> (tempfile::TempDir, std::path::PathBuf) {
    let slot = tempfile::tempdir().unwrap();
    let directory = slot.path().join("running");
    prepare(&directory).unwrap();
    (slot, directory)
}

/// A process leading its own group, as a run's extractor does.
fn leader() -> Child {
    Command::new("sleep").arg("30").process_group(0).spawn().unwrap()
}

fn alive(group: u32) -> bool {
    unsafe { libc::kill(-(group as i32), 0) == 0 }
}

#[test]
fn a_record_never_stops_a_process_it_cant_confirm() {
    let mut other = leader();
    let pid = other.id();
    let (_slot, directory) = slot();
    let record = directory.join(pid.to_string());
    // Another process has the recorded leader's ID: the recorded group ended, and the process is left alone.
    fs::write(&record, format!("{}0", started(pid).unwrap())).unwrap();
    reclaim(&directory).unwrap();
    assert!(!record.exists());
    // A record without its leader's start, or one cut short, can't be confirmed: it stays, and the lease fails
    // without telling anyone to stop a group it can't vouch for.
    for (name, text) in [(pid.to_string(), String::new()), (format!("{pid}{PARTIAL}"), started(pid).unwrap())] {
        let record = directory.join(name);
        fs::write(&record, text).unwrap();
        let error = format!("{:#}", reclaim(&directory).unwrap_err());
        assert!(error.contains("can't confirm") && !error.contains("kill"), "{error}");
        assert!(record.exists());
        fs::remove_file(&record).unwrap();
    }
    // Nor is this CLI's own process ever one.
    let own = directory.join(std::process::id().to_string());
    fs::write(&own, started(std::process::id()).unwrap()).unwrap();
    reclaim(&directory).unwrap();
    assert!(!own.exists());
    assert!(other.try_wait().unwrap().is_none());
    other.kill().unwrap();
    other.wait().unwrap();
}

#[test]
fn a_group_whose_leader_exited_is_left_alone_unless_it_is_from_another_boot() {
    // The leader starts a member of its group, then exits, as an extractor that started a tool might.
    let mut exiting = Command::new("/bin/sh")
        .args(["-c", "sleep 30 & read line"])
        .process_group(0)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = exiting.id();
    let recorded = started(pid).unwrap();
    drop(exiting.stdin.take());
    exiting.wait().unwrap();
    assert!(alive(pid));
    let (_slot, directory) = slot();
    let record = directory.join(pid.to_string());
    fs::write(&record, &recorded).unwrap();
    let error = format!("{:#}", reclaim(&directory).unwrap_err());
    let kept = alive(pid);
    // From another boot, or cut short there, no record names a group of this one: whatever has the ID is left.
    let another = format!("another-boot/{}", recorded.split_once('/').unwrap().1);
    let mut dropped = Vec::new();
    for name in [pid.to_string(), format!("{pid}{PARTIAL}")] {
        fs::write(directory.join(&name), &another).unwrap();
        dropped.push(reclaim(&directory).is_ok() && !directory.join(&name).exists());
    }
    let still = alive(pid);
    unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
    assert!(error.contains("can't confirm") && !error.contains("kill"), "{error}");
    assert!(kept && still);
    assert_eq!(dropped, [true, true]);
}

#[test]
fn a_mark_left_starting_holds_the_slot_only_in_its_own_boot() {
    let (_slot, directory) = slot();
    starting(&directory).unwrap();
    let error = format!("{:#}", reclaim(&directory).unwrap_err());
    assert!(error.contains(&directory.join(STARTING).display().to_string()), "{error}");
    fs::write(directory.join(STARTING), "another-boot").unwrap();
    reclaim(&directory).unwrap();
    assert!(!directory.join(STARTING).exists());
}

#[test]
fn records_are_read_only_from_a_private_directory() {
    let (slot, directory) = slot();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o777)).unwrap();
    assert!(format!("{:#}", reclaim(&directory).unwrap_err()).contains("only you"));
    let linked = slot.path().join("linked");
    std::os::unix::fs::symlink(&directory, &linked).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(format!("{:#}", reclaim(&linked).unwrap_err()).contains("only you"));
}

/// Linux keeps an exited group's leader, and so its group, until its parent reaps it: here, never.
#[cfg(target_os = "linux")]
#[test]
fn a_group_left_unreaped_is_stopped() {
    let mut exited = Command::new("true").process_group(0).spawn().unwrap();
    let pid = exited.id();
    let (_slot, directory) = slot();
    let start = Instant::now();
    while fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z ")) {
        assert!(start.elapsed() < Duration::from_secs(10), "it never exited");
        std::thread::sleep(Duration::from_millis(5));
    }
    fs::write(directory.join(pid.to_string()), started(pid).unwrap()).unwrap();
    reclaim(&directory).unwrap();
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
    exited.wait().unwrap();
}

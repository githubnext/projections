use super::container_environment;
use std::collections::BTreeMap;

#[test]
fn a_container_mounts_its_result_directory_each_file_bounded_by_the_kernel() {
    let parent = tempfile::tempdir().unwrap();
    let result = super::super::result_file::ResultFile::new(parent.path(), 100 * 1024 * 1024).unwrap();
    let root = tempfile::tempdir().unwrap();
    let (request, environment) = (serde_json::json!({}), BTreeMap::new());
    let run = super::ContainerRun {
        argv: &["node".to_owned()],
        root: root.path(),
        program: root.path(),
        project: "",
        request: &request,
        timeout: 1000,
        environment: &environment,
        selected: &[],
        python: None,
        node: None,
        swift: None,
        java: None,
        bounds: super::super::process::Bounds {
            stdout: 1,
            drain: 1,
            log: None,
            memory: None,
            running: None,
            result: Some(&result),
            own: false,
        },
    };
    let argv = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &[]).unwrap();
    let mount = format!("type=bind,src={},dst=/result", result.directory().display());
    assert!(argv.windows(2).any(|pair| pair == ["--mount", mount.as_str()]), "{argv:?}");
    // Twice the larger bound, here the definition's 100 MiB.
    assert!(argv.windows(2).any(|pair| pair == ["--ulimit", "fsize=209715200"]), "{argv:?}");
}

#[test]
fn a_container_mounts_the_java_sdk_and_puts_it_on_a_bare_javas_class_path() {
    let root = tempfile::tempdir().unwrap();
    let jar = root.path().join("projections-extractor.jar");
    let (request, environment) = (serde_json::json!({}), BTreeMap::new());
    let run = super::ContainerRun {
        argv: &["java".to_owned(), "Extract.java".to_owned()],
        root: root.path(),
        program: root.path(),
        project: "",
        request: &request,
        timeout: 1000,
        environment: &environment,
        selected: &[],
        python: None,
        node: None,
        java: Some(&jar),
        swift: None,
        bounds: super::super::process::Bounds {
            stdout: 1,
            drain: 1,
            log: None,
            memory: None,
            running: None,
            result: None,
            own: false,
        },
    };
    let argv = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &[]).unwrap();
    let mount = format!("type=bind,src={},dst={},readonly", jar.display(), crate::java::CONTAINER_JAR);
    assert!(argv.windows(2).any(|pair| pair == ["--mount", mount.as_str()]), "{argv:?}");
    assert!(
        argv.ends_with(&["image", "java", "-cp", &format!(".:{}", crate::java::CONTAINER_JAR), "Extract.java"].map(str::to_owned)),
        "{argv:?}"
    );
    // The class path the image sets stays first.
    let image = ["PATH=/usr/bin".to_owned(), "CLASSPATH=/opt/x/*".to_owned()];
    let argv = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &image).unwrap();
    assert!(
        argv.ends_with(
            &[
                "image",
                "java",
                "-cp",
                &format!("/opt/x/*:{}", crate::java::CONTAINER_JAR),
                "Extract.java"
            ]
            .map(str::to_owned)
        ),
        "{argv:?}"
    );
    // Launcher options the image sets that name a class path keep it: the command runs as written.
    let image = ["JDK_JAVA_OPTIONS=-cp /opt/libs/*".to_owned()];
    let argv = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &image).unwrap();
    assert!(argv.ends_with(&["image", "java", "Extract.java"].map(str::to_owned)), "{argv:?}");
    assert!(
        !argv.iter().any(|argument| argument.contains(crate::java::CONTAINER_JAR)),
        "{argv:?}"
    );
}

#[test]
fn a_container_gets_none_of_the_hosts_machine_variables_unless_granted() {
    let host = BTreeMap::from(
        [
            ("PATH", r"C:\Windows"),
            ("OS", "Windows_NT"),
            ("ComSpec", r"C:\Windows\cmd.exe"),
            ("LANG", "C.UTF-8"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
    let container = container_environment(&host, &["ComSpec".to_owned()]);
    assert!(!container.contains_key("PATH") && !container.contains_key("OS"), "{container:?}");
    assert_eq!(container["ComSpec"], r"C:\Windows\cmd.exe");
    assert_eq!(container["LANG"], "C.UTF-8");
    assert_eq!(container["HOME"], "/tmp");
}

#[test]
fn a_container_builds_a_swift_package_on_the_mounted_sdk_where_it_may_run_what_it_built() {
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("projections-swift");
    let (request, environment) = (serde_json::json!({}), BTreeMap::new());
    let argv = ["swift", "run", "--package-path", "p"].map(str::to_owned);
    let run = super::ContainerRun {
        argv: &argv,
        root: root.path(),
        program: root.path(),
        project: "",
        request: &request,
        timeout: 1000,
        environment: &environment,
        selected: &[],
        python: None,
        node: None,
        java: None,
        swift: Some(&package),
        bounds: super::super::process::Bounds {
            stdout: 1,
            drain: 1,
            log: None,
            memory: None,
            running: None,
            result: None,
            own: false,
        },
    };
    let created = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &[]).unwrap();
    let mount = format!(
        "type=bind,src={},dst={},readonly",
        package.display(),
        crate::swift::CONTAINER_DIRECTORY
    );
    assert!(created.windows(2).any(|pair| pair == ["--mount", mount.as_str()]), "{created:?}");
    assert!(
        created
            .windows(2)
            .any(|pair| pair == ["--tmpfs", crate::swift::CONTAINER_SCRATCH_MOUNT]),
        "an executable build directory, unlike /tmp: {created:?}"
    );
    let variable = format!("{}={}", crate::swift::VARIABLE, crate::swift::CONTAINER_DIRECTORY);
    assert!(created.windows(2).any(|pair| pair == ["--env", variable.as_str()]), "{created:?}");
    // SwiftPM runs its manifest's program from its temporary directory, so that is executable too.
    let temporary = format!("TMPDIR={}", crate::swift::CONTAINER_TEMPORARY);
    assert!(created.windows(2).any(|pair| pair == ["--env", temporary.as_str()]), "{created:?}");
    // An image that names an SDK of its own keeps it: the bundled package isn't mounted, but SwiftPM still builds
    // where it may run what it built.
    let image = [format!("{}=/opt/projections-swift", crate::swift::VARIABLE)];
    let own = super::create_argv("docker", "image", "name", &run, super::paths(&run).unwrap(), &image).unwrap();
    assert!(!own.windows(2).any(|pair| pair == ["--mount", mount.as_str()]), "{own:?}");
    let named = format!("{}=", crate::swift::VARIABLE);
    assert!(!own.iter().any(|argument| argument.starts_with(&named)), "{own:?}");
    assert!(
        own.windows(2)
            .any(|pair| pair == ["--tmpfs", crate::swift::CONTAINER_SCRATCH_MOUNT]),
        "{own:?}"
    );
    // A package the runner gives that a mount can't name, here one whose path has a comma, fails the run unless the
    // image names an SDK of its own; either way the host path never reaches the container.
    let comma = root.path().join("projections,swift");
    let injected = BTreeMap::from([(crate::swift::VARIABLE.to_owned(), comma.display().to_string())]);
    let unmounted = super::ContainerRun {
        environment: &injected,
        swift: Some(&comma),
        ..run
    };
    // Nor a host path the definition grants for an SDK of its own, when the runner gives none.
    let granted = super::ContainerRun {
        swift: None,
        bounds: super::super::process::Bounds {
            stdout: 1,
            drain: 1,
            log: None,
            memory: None,
            running: None,
            result: None,
            own: false,
        },
        ..unmounted
    };
    let refused = super::create_argv("docker", "i", "n", &unmounted, super::paths(&unmounted).unwrap(), &[]).unwrap_err();
    assert!(refused.to_string().contains(crate::cache::VARIABLE), "{refused}");
    for (run, image) in [(&unmounted, &image[..]), (&granted, &image[..]), (&granted, &[])] {
        let created = super::create_argv("docker", "i", "n", run, super::paths(run).unwrap(), image).unwrap();
        assert!(!created.iter().any(|argument| argument.starts_with(&named)), "{created:?}");
    }
    let tail = [
        "image",
        "swift",
        "run",
        "--scratch-path",
        crate::swift::CONTAINER_SCRATCH,
        "--package-path",
        "p",
    ];
    assert!(created.ends_with(&tail.map(str::to_owned)), "{created:?}");
}

#[cfg(unix)]
#[test]
fn a_container_engine_is_found_once_on_path_and_on_windows_only_as_its_exe() {
    use std::os::unix::fs::PermissionsExt;
    let machine = tempfile::tempdir().unwrap();
    let machine = machine.path();
    for name in ["docker", "docker.cmd", "docker.exe"] {
        std::fs::write(machine.join(name), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(machine.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::join_paths([machine]).unwrap();
    let engine = super::engine_program("docker", Some(&path), false).unwrap();
    assert_eq!(engine, machine.join("docker").to_string_lossy());
    // On Windows, only its `.exe`.
    let windows = super::engine_program("docker", Some(&path), true).unwrap();
    assert_eq!(windows, machine.join("docker.exe").to_string_lossy());
}

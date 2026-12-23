use super::*;

#[test]
fn files_only_extractors_leave_repository_urls_inert() {
    use projections_extractor_sdk::Access;
    use projections_extractor_sdk::testing::context;
    use std::fs;
    use std::io::{ErrorKind, Write};
    use std::net::TcpListener;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };
    use std::thread;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/a.tgz", listener.local_addr().unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let connections = Arc::new(AtomicUsize::new(0));
    let worker_stop = Arc::clone(&stop);
    let worker_connections = Arc::clone(&connections);
    let worker = thread::spawn(move || {
        loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    worker_connections.fetch_add(1, Ordering::SeqCst);
                    if let Err(error) = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n") {
                        eprintln!("canary response failed: {error}");
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if worker_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("canary listener failed: {error}"),
            }
        }
    });
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    fs::create_dir_all(root.join(".github/workflows")).unwrap();
    fs::create_dir_all(root.join("rewrite")).unwrap();
    for (path, contents) in [
        ("Dockerfile", format!("FROM scratch\nRUN curl -fsSLo a.tgz {url}\n")),
        (
            "package.json",
            format!(r#"{{"name":"fixture","version":"1.0.0","dependencies":{{"fixture":"{url}"}}}}"#),
        ),
        (
            ".github/workflows/ci.yml",
            format!(
                "name: fixture\non: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    container: {url}\n    steps:\n      - run: echo hello\n"
            ),
        ),
        ("README.md", format!("[fixture]({url})\n")),
        (
            "openapi.yaml",
            format!("openapi: 3.0.0\ninfo:\n  title: fixture\n  version: 1.0.0\nservers:\n  - url: {url}\npaths: {{}}\n"),
        ),
        (
            "rewrite/org.openrewrite.java.table.TypeUses.csv",
            format!("Source file,Concrete type\nsrc/Example.java,{url}\n"),
        ),
    ] {
        fs::write(root.join(path), contents).unwrap();
    }

    // These require a checkout or may run ecosystem tools, rather than being files-only:
    let excluded = [
        "typescript-public-api",
        "rust-public-api",
        "go-public-api",
        "go-request-flows",
        "swift-public-api",
        "cargo-dependencies",
        "swift-package-dependencies",
        "nuget-dependencies",
        "terraform-infrastructure",
        "azure-what-if",
        "kubernetes-resources",
        "tetragon-policies",
        "dotnet-public-api",
        "dotnet-di",
        "effect-di",
        "nestjs-di",
        "spring-di",
        "efcore-schema",
        "django-schema",
        "scip-file-references",
        "command-output",
        "mcp-server",
    ];
    let actual_excluded: Vec<_> = EXTRACTORS
        .iter()
        .filter(|extractor| {
            let descriptor = (extractor.descriptor)();
            descriptor.access != Access::Files || descriptor.trust != Trust::None
        })
        .map(|extractor| extractor.id)
        .collect();
    assert_eq!(actual_excluded, excluded, "update the excluded built-ins and their reason");

    for extractor in EXTRACTORS {
        let descriptor = (extractor.descriptor)();
        if descriptor.access != Access::Files || descriptor.trust != Trust::None {
            continue;
        }
        let inputs = match extractor.id {
            "github-actions-jobs" => json!({"workflowPath": ".github/workflows/ci.yml"}),
            "openapi-spec" => json!({"document": "openapi.yaml"}),
            "openrewrite-data-tables" => json!({"tables": "rewrite"}),
            _ => descriptor.template_inputs.unwrap_or_else(|| json!({})),
        };
        let cx = context(root, json!({"id": "subject", "extractor": extractor.id, "inputs": inputs}));
        (extractor.collect)(&cx).unwrap_or_else(|error| panic!("{}: {error:#}", extractor.id));
        assert_eq!(
            connections.load(Ordering::SeqCst),
            0,
            "{} connected to a repository URL",
            extractor.id
        );
    }
    stop.store(true, Ordering::SeqCst);
    worker.join().unwrap();
    assert_eq!(connections.load(Ordering::SeqCst), 0, "an extractor connected to a repository URL");
}

#[test]
fn descriptors_match_their_registered_ids_and_ids_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for (id, extractor) in IDS.iter().zip(EXTRACTORS) {
        assert_eq!((extractor.descriptor)().id, *id);
        assert_eq!(extractor.id, *id);
        assert!(seen.insert(*id), "{id} is registered twice");
        // An extractor that only reads files is a function of them.
        let descriptor = (extractor.descriptor)();
        if descriptor.access == projections_extractor_sdk::Access::Files {
            assert_eq!(descriptor.determinism, projections_extractor_sdk::Determinism::Pure, "{id}");
        }
    }
    assert_eq!(IDS.len(), EXTRACTORS.len());
}

#[test]
fn every_built_in_that_may_run_a_tool_says_whose_packages_it_reads() {
    for (id, extractor) in IDS.iter().zip(EXTRACTORS) {
        let checkout = (extractor.descriptor)().access == projections_extractor_sdk::Access::Checkout;
        assert!(
            !checkout || PACKAGES.iter().any(|(listed, _)| listed == id),
            "{id} is missing from PACKAGES"
        );
    }
    for (id, _) in PACKAGES {
        assert!(IDS.contains(id), "{id} is no built-in extractor");
    }
    assert_eq!(packages("dotnet-public-api"), Packages::Of(&[Ecosystem::DotNet]));
    assert_eq!(packages("github-actions-jobs"), Packages::Of(&[]));
    assert_eq!(packages("no-such-extractor"), Packages::Any);
}

#[test]
fn every_built_in_that_runs_a_tool_says_what_it_reaches_over_the_network() {
    for (id, extractor) in IDS.iter().zip(EXTRACTORS) {
        let runs_tools = (extractor.descriptor)().trust == projections_extractor_sdk::Trust::WhenExecutingTools;
        assert!(
            !runs_tools || TOOLS.iter().any(|(listed, ..)| listed == id),
            "{id} is missing from TOOLS"
        );
    }
    for (id, ..) in TOOLS {
        assert!(IDS.contains(id), "{id} is no built-in extractor");
    }
    let definition = |extractor: &str, inputs: Value| json!({"extractor": extractor, "inputs": inputs});
    // A live service, unless a saved result is read.
    let live = network(&definition("azure-what-if", json!({"templateFile": "main.bicep"}))).unwrap();
    assert_eq!(live.kind, projections_extractor_sdk::NetworkKind::LiveService);
    assert!(network(&definition("azure-what-if", json!({"whatIfJsonPath": "w.json"}))).is_none());
    assert_eq!(
        network(&definition("terraform-infrastructure", json!({}))).unwrap().kind,
        projections_extractor_sdk::NetworkKind::LiveService
    );
    assert!(network(&definition("terraform-infrastructure", json!({"planPath": "p.tfplan"}))).is_none());
    // A registry, with an offline mode or none.
    let cargo = network(&definition("cargo-dependencies", json!({}))).unwrap();
    assert_eq!(cargo.offline, projections_extractor_sdk::Offline::Supported);
    let restore = network(&definition("nuget-dependencies", json!({}))).unwrap();
    assert!(matches!(restore.offline, projections_extractor_sdk::Offline::Unavailable(Some(_))));
    assert!(network(&definition("nuget-dependencies", json!({"assetsPaths": ["a.json"]}))).is_none());
    // Nothing, for a built-in that reads files or runs only the project's own compiler, or a custom extractor.
    assert!(network(&definition("typescript-public-api", json!({}))).is_none());
    assert!(network(&definition("github-actions-jobs", json!({}))).is_none());
    assert!(network(&json!({"extractor": {"command": ["npx", "-y", "tool"]}})).is_none());
}

#[test]
fn identity_versions_name_registered_extractors() {
    for (id, version) in IDENTITY_VERSIONS {
        assert!(IDS.contains(id), "{id} is no built-in extractor");
        assert!(version.parse::<u32>().is_ok_and(|number| number > 1), "{id}: {version}");
    }
    assert_eq!(identity_version("cargo-dependencies"), "2");
    assert_eq!(identity_version("nestjs-di"), "4");
    assert_eq!(identity_version("spring-di"), "2");
    assert_eq!(identity_version("dotnet-public-api"), "2");
    assert_eq!(identity_version("dotnet-di"), "3");
    assert_eq!(identity_version("aspire-app-model"), "2");
    assert_eq!(identity_version("workspace-dependencies"), "1");
}

#[test]
fn extractors_that_only_read_files_keep_the_static_timeout_and_toolchains_get_minutes() {
    for extractor in EXTRACTORS {
        let descriptor = (extractor.descriptor)();
        let id = extractor.id;
        assert!(extractor.timeout_ms <= 3_600_000, "{id} exceeds the longest execution.timeoutMs");
        if descriptor.access == projections_extractor_sdk::Access::Files && descriptor.trust == Trust::None {
            assert_eq!(extractor.timeout_ms, STATIC_TIMEOUT_MS, "{id}");
        } else if descriptor.trust != Trust::None {
            // Minutes: three to five, or what a cold run on a small machine was seen to need.
            assert!(
                (180_000..=300_000).contains(&extractor.timeout_ms)
                    || [GO_PUBLIC_API_TIMEOUT_MS, NUGET_DEPENDENCIES_TIMEOUT_MS].contains(&extractor.timeout_ms),
                "{id}"
            );
        }
        // A proposal relies on the default rather than writing a shorter timeout of its own.
        if let Some(timeout) = descriptor
            .template_execution
            .as_ref()
            .and_then(|execution| execution["timeoutMs"].as_u64())
        {
            assert!(timeout >= extractor.timeout_ms, "{id}'s template shortens its default");
        }
    }
    assert_eq!(default_timeout_ms("dotnet-di"), Some(300_000));
    assert_eq!(default_timeout_ms("github-actions-jobs"), Some(STATIC_TIMEOUT_MS));
    assert_eq!(default_timeout_ms("no-such-extractor"), None);
}

#[test]
fn public_api_templates_name_the_api_compatibility_comparator() {
    let catalog = catalog();
    let comparator = |id: &str| {
        catalog["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|extractor| extractor["id"] == id)
            .unwrap()["template"]["comparator"]
            .clone()
    };
    for (id, _) in COMPARATORS {
        assert_eq!(comparator(id), "api-compatibility", "{id}");
    }
    // Only the ecosystems the comparator has rules for.
    assert!(comparator("swift-public-api").is_null());
    assert!(comparator("workspace-dependencies").is_null());
}

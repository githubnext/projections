//! The Go helper and the Go public API.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use projections_cli::engine;
use serde_json::{Value, json};

use crate::common::{Scratch, api_compatibility, collect, copy, definition, fixtures, items, selected, succeed, tool, verdicts};

/// An extractor process context for the Go helper: a trusted request examining
/// `root` with `definition`, and exactly `granted` (plus `PATH`) as the
/// variables the process received.
fn go_context(root: &Path, definition: &Value, granted: &std::collections::BTreeMap<String, String>) -> projections_extractor_sdk::Context {
    let request = json!({"protocolVersion": 0,
        "projection": {"id": definition["id"], "definition": definition},
        "repository": {"root": root, "checkout": root,
            "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0000000000000000000000000000000000000000", "dirty": false}},
        "capabilities": {"trusted": true, "network": false}});
    let mut environment = granted.clone();
    environment.insert("PATH".into(), std::env::var("PATH").unwrap());
    projections_extractor_sdk::Context::new("go-support", request)
        .unwrap()
        .with_environment(environment)
}

#[test]
fn native_go_helper_loads_and_type_checks_packages_offline_with_the_users_caches() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    copy(&fixtures("go-support").join("go"), root, &[]);
    // Empty caches, no module proxy and no toolchain switching: the helper uses only
    // the standard library and must build offline. The fixture project has no module
    // dependencies, and the granted GOFLAGS must not change how the helper is built.
    let modules = scratch.0.join("modules");
    let cache = scratch.0.join("cache");
    fs::create_dir_all(&modules).unwrap();
    fs::create_dir_all(&cache).unwrap();
    let values = [
        ("GOMODCACHE", modules.to_string_lossy().into_owned()),
        ("GOCACHE", cache.to_string_lossy().into_owned()),
        ("GOPROXY", "off".into()),
        ("GOFLAGS", "-mod=mod".into()),
    ];
    let define = definition;
    let definition = definition(
        "go-support",
        json!({"goPath":tool("PROJECTIONS_GO","go")}),
        json!({"timeoutMs":300000,"environment":values.clone().map(|(name, _)| name),"network":false}),
    );
    let granted: std::collections::BTreeMap<String, String> = values.into_iter().map(|(name, value)| (name.into(), value)).collect();
    let packages = |root: &Path, definition: &Value, granted: &std::collections::BTreeMap<String, String>, patterns: &[&str]| {
        projections_extractor_go_support::run_helper(
            &go_context(root, definition, granted),
            "packages",
            patterns.iter().map(|pattern| pattern.to_string()).collect(),
        )
        .unwrap()
    };
    let loaded = packages(root, &definition, &granted, &["./..."]);
    assert_eq!(loaded["packages"][0]["path"], "example.org/interfaces");
    assert!(loaded["packages"][0]["names"].as_array().unwrap().contains(&json!("StringWriter")));
    assert!(
        fs::read_dir(&modules)
            .unwrap()
            .all(|entry| entry.unwrap().file_name().to_string_lossy().starts_with("cache")),
        "the helper must not populate the module cache"
    );
    assert!(!modules.join("golang.org").exists());
    // Without a granted GOMODCACHE, Go uses the module cache the user's own Go
    // configuration reports, located through the granted HOME; the fixture has no
    // dependencies, so nothing is added to it.
    let ungranted = define(
        "go-support",
        json!({"goPath":tool("PROJECTIONS_GO","go")}),
        json!({"timeoutMs":300000,"environment":["GOCACHE","GOPROXY","HOME"],"network":false}),
    );
    let granted: std::collections::BTreeMap<String, String> = [
        ("GOCACHE", cache.to_string_lossy().into_owned()),
        ("GOPROXY", "off".into()),
        ("HOME", std::env::var("HOME").unwrap()),
    ]
    .into_iter()
    .map(|(name, value)| (name.into(), value))
    .collect();
    assert_eq!(packages(root, &ungranted, &granted, &["./..."]), loaded);
    // Several packages with internal imports, standard library dependencies and a
    // narrower pattern: only matched packages are reported.
    let tree = scratch.0.join("packages");
    copy(&fixtures("go-support").join("go-packages"), &tree, &[]);
    let paths = |patterns: &[&str]| -> Vec<String> {
        packages(&tree, &ungranted, &granted, patterns)["packages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|package| package["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        paths(&["./..."]),
        [
            "example.org/packages/api",
            "example.org/packages/internal/codec",
            "example.org/packages/memory",
            "example.org/packages/store",
        ]
    );
    assert_eq!(
        paths(&["./api", "./memory"]),
        ["example.org/packages/api", "example.org/packages/memory"]
    );
}

/// A stored (uncompressed) zip archive of `files`, as Go's module zips are read.
fn zip(files: &[(String, &str)]) -> Vec<u8> {
    let crc32 = |data: &[u8]| {
        let mut crc = !0u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    };
    let (mut archive, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let offset = u32::try_from(archive.len()).unwrap();
        let (crc, size, length) = (
            crc32(data.as_bytes()),
            u32::try_from(data.len()).unwrap(),
            u16::try_from(name.len()).unwrap(),
        );
        // Version 2.0, no flags, stored, 1980-01-01.
        let common = |out: &mut Vec<u8>| {
            for value in [20u16, 0, 0, 0, 33] {
                out.extend(value.to_le_bytes());
            }
            for value in [crc, size, size] {
                out.extend(value.to_le_bytes());
            }
            out.extend(length.to_le_bytes());
            out.extend(0u16.to_le_bytes());
        };
        archive.extend(0x0403_4b50u32.to_le_bytes());
        common(&mut archive);
        archive.extend(name.as_bytes());
        archive.extend(data.as_bytes());
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        common(&mut central);
        // No comment, disk 0, no attributes.
        central.extend([0u8; 10]);
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let (start, count) = (u32::try_from(archive.len()).unwrap(), u16::try_from(files.len()).unwrap());
    let size = u32::try_from(central.len()).unwrap();
    archive.extend(central);
    archive.extend(0x0605_4b50u32.to_le_bytes());
    archive.extend([0u8; 4]);
    archive.extend(count.to_le_bytes());
    archive.extend(count.to_le_bytes());
    archive.extend(size.to_le_bytes());
    archive.extend(start.to_le_bytes());
    archive.extend(0u16.to_le_bytes());
    archive
}

/// Publishes `version` of the module `example.test/dep` to the file module proxy `proxy`.
fn publish(proxy: &Path, version: &str) {
    let directory = proxy.join("example.test/dep/@v");
    fs::create_dir_all(&directory).unwrap();
    let go_mod = "module example.test/dep\n\ngo 1.24\n";
    let source =
        format!("// Package dep is a dependency.\npackage dep\n\n// Version is the dependency's version.\nconst Version = \"{version}\"\n");
    fs::write(directory.join(format!("{version}.mod")), go_mod).unwrap();
    fs::write(
        directory.join(format!("{version}.info")),
        format!("{{\"Version\":\"{version}\",\"Time\":\"2026-01-01T00:00:00Z\"}}"),
    )
    .unwrap();
    let files = [
        (format!("example.test/dep@{version}/go.mod"), go_mod),
        (format!("example.test/dep@{version}/dep.go"), source.as_str()),
    ];
    fs::write(directory.join(format!("{version}.zip")), zip(&files)).unwrap();
}

/// Every file below `directory`, with its size.
fn listing(directory: &Path) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        let metadata = fs::symlink_metadata(entry.path()).unwrap();
        if metadata.is_dir() {
            found.extend(listing(&entry.path()));
        } else {
            found.push((entry.path(), metadata.len()));
        }
    }
    found.sort();
    found
}

/// The module cache the runner gives Go extractions (Projections' own) is shared by every cell of a sweep, holding
/// one directory per module version rather than one per cell, and given offline what the user's own module cache
/// holds of the versions go.sum names, which is left as it was. The versions a cell loads are marked as used, so a trim keeps them longest.
#[test]
fn native_go_helper_fills_the_runners_module_cache_from_the_users_and_shares_it() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let go = tool("PROJECTIONS_GO", "go");
    let scratch = Scratch::new();
    let (proxy, home, runner, build) = (
        scratch.0.join("proxy"),
        scratch.0.join("home"),
        scratch.0.join("toolchains/go-modules"),
        scratch.0.join("toolchains/go-build"),
    );
    for version in ["v1.0.0", "v1.1.0"] {
        publish(&proxy, version);
    }
    fs::write(proxy.join("example.test").join("dep").join("@v").join("list"), "v1.0.0\nv1.1.0\n").unwrap();
    // The user downloaded both versions before, into their default module cache (`~/go/pkg/mod`).
    fs::create_dir_all(&home).unwrap();
    let download = Command::new(&go)
        .args(["mod", "download", "-json", "example.test/dep@v1.0.0", "example.test/dep@v1.1.0"])
        .current_dir(&home)
        .env("HOME", &home)
        .env("GOPROXY", format!("file://{}", proxy.display()))
        .env("GOSUMDB", "off")
        .env("GOFLAGS", "")
        .env_remove("GOMODCACHE")
        .env_remove("GOPATH")
        .output()
        .unwrap();
    assert!(download.status.success(), "{}", String::from_utf8_lossy(&download.stderr));
    // Each version's go.sum lines, from the checksums Go recorded as it downloaded them.
    let sums: std::collections::BTreeMap<String, String> = serde_json::Deserializer::from_slice(&download.stdout)
        .into_iter::<Value>()
        .map(|module| {
            let module = module.unwrap();
            let version = module["Version"].as_str().unwrap().to_owned();
            let lines = format!(
                "example.test/dep {version} {}\nexample.test/dep {version}/go.mod {}\n",
                module["Sum"].as_str().unwrap(),
                module["GoModSum"].as_str().unwrap()
            );
            (version, lines)
        })
        .collect();
    let users = home.join("go/pkg/mod");
    let before = listing(&users);
    assert!(!before.is_empty());

    // Offline but for the user's cache: every cell finds its module there.
    let granted: std::collections::BTreeMap<String, String> = [
        ("HOME", home.to_string_lossy().into_owned()),
        ("GOMODCACHE", runner.to_string_lossy().into_owned()),
        ("GOCACHE", build.to_string_lossy().into_owned()),
        (projections_extractor_sdk::TOOLCHAIN_CACHES, "GOCACHE,GOMODCACHE".into()),
        ("GOPROXY", "off".into()),
        ("GOSUMDB", "off".into()),
        ("GOFLAGS", "-mod=mod".into()),
    ]
    .into_iter()
    .map(|(name, value)| (name.into(), value))
    .collect();
    let definition = definition(
        "go-support",
        json!({"goPath": go}),
        json!({"timeoutMs":300000,"environment":["HOME","GOPROXY","GOSUMDB","GOFLAGS"],"network":false}),
    );
    let repository = scratch.0.join("repository");
    fs::create_dir_all(&repository).unwrap();
    fs::write(
        repository.join("app.go"),
        "// Package app uses its dependency.\npackage app\n\nimport \"example.test/dep\"\n\n// Dep is the dependency's version.\nconst Dep = dep.Version\n",
    )
    .unwrap();
    let extracted = |version: &str| runner.join(format!("example.test/dep@{version}"));
    // Three cells, the last at the first cell's version again.
    for version in ["v1.0.0", "v1.1.0", "v1.0.0"] {
        fs::write(
            repository.join("go.mod"),
            format!("module example.test/app\n\ngo 1.24\n\nrequire example.test/dep {version}\n"),
        )
        .unwrap();
        fs::write(repository.join("go.sum"), &sums[version]).unwrap();
        let loaded =
            projections_extractor_go_support::run_helper(&go_context(&repository, &definition, &granted), "packages", vec!["./...".into()])
                .unwrap();
        assert_eq!(loaded["packages"][0]["path"], "example.test/app", "{loaded}");
        assert!(extracted(version).join("dep.go").is_file(), "{version}");
    }
    let versions: Vec<String> = fs::read_dir(runner.join("example.test"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(versions.len(), 2, "one directory per module version, not per cell: {versions:?}");
    let used = |version: &str| fs::metadata(extracted(version)).unwrap().modified().unwrap();
    assert!(
        used("v1.0.0") > used("v1.1.0"),
        "the version the last cell loaded is the most recently used"
    );
    assert_eq!(listing(&users), before, "the user's module cache is left as it was");

    // A prebuilt helper runs `go` too, and finds its module in the user's cache just the same.
    let prebuilt = scratch.0.join("go-helper");
    let built = Command::new(&go)
        .args(["build", "-o"])
        .arg(&prebuilt)
        .arg("./internal/helper")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../extractors/sdk-go"))
        .env("GOCACHE", &build)
        .env("GOFLAGS", "-mod=mod")
        .env("GOTOOLCHAIN", "local")
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let fresh = scratch.0.join("toolchains/go-modules-prebuilt");
    let mut granted = granted;
    granted.insert("GOMODCACHE".into(), fresh.to_string_lossy().into_owned());
    let definition = super::common::definition(
        "go-support",
        json!({"goPath": go, "goHelperPath": prebuilt}),
        json!({"timeoutMs":300000,"environment":["HOME","GOPROXY","GOSUMDB","GOFLAGS"],"network":false}),
    );
    let loaded =
        projections_extractor_go_support::run_helper(&go_context(&repository, &definition, &granted), "packages", vec!["./...".into()])
            .unwrap();
    assert_eq!(loaded["packages"][0]["path"], "example.test/app", "{loaded}");
    assert!(fresh.join("example.test/dep@v1.0.0/dep.go").is_file());
    assert_eq!(listing(&users), before);
    // Go's module cache is read-only; the scratch directory's removal needs it writable.
    Command::new("chmod").arg("-R").arg("u+w").arg(&scratch.0).status().unwrap();
}

/// go-public-api on a module below the repository root (no root `go.mod`, as in
/// polyglot monorepos): with `inputs.module` it reads the same API as the module
/// at the root, with its sources named from the repository root.
#[test]
fn native_go_public_api_reads_a_module_below_the_root() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let go = tool("PROJECTIONS_GO", "go");
    let scratch = Scratch::new();
    let fixture = fixtures("go-public-api").join("compatibility").join("before");
    let execution = json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false});
    let at_root = scratch.0.join("root");
    copy(&fixture, &at_root, &[]);
    let expected = collect(
        &at_root,
        &definition("go-public-api", json!({"goPath": go}), execution.clone()),
        true,
    )
    .unwrap();
    let nested = scratch.0.join("nested");
    copy(&fixture, &nested.join("samples/ledger"), &[]);
    fs::write(nested.join("README.md"), "A polyglot repository\n").unwrap();
    let module = definition("go-public-api", json!({"goPath": go, "module": "samples/ledger"}), execution);
    let extraction = collect(&nested, &module, true).unwrap();
    let entities = items(&extraction, "entities");
    assert!(entities.iter().any(|entity| entity["id"] == "go:example.com/ledger.Ledger"));
    let sources: Vec<&str> = entities
        .iter()
        .flat_map(|entity| entity["evidence"].as_array().into_iter().flatten())
        .map(|evidence| evidence["source"].as_str().unwrap())
        .collect();
    assert!(
        !sources.is_empty() && sources.iter().all(|source| source.starts_with("samples/ledger/")),
        "{sources:?}"
    );
    // Apart from where its sources are, it is the module's API as read at the root.
    let mut rerooted = extraction.clone();
    for entity in rerooted["entities"].as_array_mut().unwrap() {
        for evidence in entity.get_mut("evidence").and_then(Value::as_array_mut).into_iter().flatten() {
            let source = evidence["source"]
                .as_str()
                .unwrap()
                .trim_start_matches("samples/ledger/")
                .to_owned();
            evidence["source"] = json!(source);
        }
    }
    assert_eq!(rerooted["entities"], expected["entities"]);
    assert_eq!(rerooted["relationships"], expected["relationships"]);
    // Without the input, the root has no module: no API, as for a revision before the module was added, naming the
    // manifest it lacks.
    let root = definition(
        "go-public-api",
        json!({"goPath": go}),
        json!({"timeoutMs":300000,"environment":["HOME"],"network":false}),
    );
    let absent = collect(&nested, &root, true).unwrap();
    assert_eq!(absent["presence"], "absent");
    assert!(items(&absent, "entities").is_empty());
    assert!(absent["missingInputs"].as_array().unwrap().contains(&json!("go.mod")), "{absent}");
    // A module of only `package main`, as a service's is, exports no API.
    fs::create_dir_all(nested.join("services/api")).unwrap();
    fs::write(nested.join("services/api/go.mod"), "module example.com/service\n\ngo 1.24\n").unwrap();
    fs::write(
        nested.join("services/api/main.go"),
        "package main\n\nfunc Serve() {}\n\nfunc main() { Serve() }\n",
    )
    .unwrap();
    let service = definition(
        "go-public-api",
        json!({"goPath": go, "module": "services/api"}),
        json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false}),
    );
    let extraction = collect(&nested, &service, true).unwrap();
    assert_eq!(extraction["entities"], json!([]));
    assert_eq!(extraction["relationships"], json!([]));
}

/// A directory of only `_test.go` files can't be imported, so it is no package of the API, whether its tests are
/// in-package (`ledgertest`) or external (`integration`, `package integration_test`); nor are an external test
/// package's declarations beside a real package (`ledger_test.go`).
#[test]
fn native_go_public_api_skips_test_only_directories() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    copy(&fixtures("go-public-api").join("test-only"), root, &[]);
    let d = definition(
        "go-public-api",
        json!({"goPath": tool("PROJECTIONS_GO", "go")}),
        json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false}),
    );
    let extraction = collect(root, &d, true).unwrap();
    let mut ids: Vec<&str> = items(&extraction, "entities")
        .iter()
        .map(|entity| entity["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        ["go:example.com/ledger", "go:example.com/ledger.Ledger", "go:example.com/ledger.New"],
        "{extraction}"
    );
}

/// apidiff, pinned: the Go team's compatibility checker, run with `go run` only
/// when `PROJECTIONS_APIDIFF=1` allows downloading it.
const APIDIFF: &str = "golang.org/x/exp/cmd/apidiff@v0.0.0-20261014143641-f0251eb4aa3e";

/// A module that respells the empty interface (`interface{}` to `any`), which Go treats as the same type, in fields,
/// methods, a generic alias's argument and an abbreviated constraint among others, and makes
/// three real changes: a parameter's type, a struct tag that reads `interface{}` and then `any`, and a parameter of a
/// package whose own type is named `any`. Only the real changes are breaking.
#[test]
fn native_go_public_api_compares_any_and_interface_as_one_type() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let go = tool("PROJECTIONS_GO", "go");
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    let fixture = fixtures("go-public-api").join("respelled");
    let collect_side = |side: &str| {
        let _ = fs::remove_dir_all(root);
        copy(&fixture.join(side), root, &[]);
        let d = definition(
            "go-public-api",
            json!({"goPath": go}),
            json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false}),
        );
        let extraction = collect(root, &d, true).unwrap();
        engine("normalize", json!({"extraction":extraction})).unwrap()
    };
    let before = collect_side("before");
    let after = collect_side("after");
    // The display text keeps each side's spelling; the contract has one.
    let put = |extraction: &Value| -> Value {
        items(extraction, "entities")
            .iter()
            .find(|entity| entity["label"] == "Put")
            .cloned()
            .unwrap()
    };
    assert!(
        put(&before)["data"]["signature"].as_str().unwrap().contains("interface{}"),
        "{}",
        put(&before)
    );
    assert!(
        put(&after)["data"]["signature"].as_str().unwrap().contains("any"),
        "{}",
        put(&after)
    );
    assert_eq!(put(&before)["data"]["contract"], put(&after)["data"]["contract"]);
    let comparison = api_compatibility(&before, &after);
    let verdicts = verdicts(&comparison, &before, &after);
    let mut breaking: Vec<&str> = verdicts
        .iter()
        .filter(|(_, level, _)| level == "breaking")
        .map(|(label, ..)| label.as_str())
        .collect();
    breaking.sort_unstable();
    assert_eq!(breaking, ["Convert", "Encode", "Tagged"], "{verdicts:?}");
    assert!(!verdicts.iter().any(|(_, level, _)| level == "unknown"), "{verdicts:?}");
}

/// go-public-api on two real revisions of a module, classified by the
/// api-compatibility comparator. With `PROJECTIONS_APIDIFF=1`, apidiff runs on
/// the same pair and must report exactly the changes classified as breaking as
/// incompatible, and the rest as compatible.
#[test]
fn native_go_public_api_classifies_apidiff_changes() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let go = tool("PROJECTIONS_GO", "go");
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    let fixture = fixtures("go-public-api").join("compatibility");
    let collect_side = |side: &str| {
        let _ = fs::remove_dir_all(root);
        copy(&fixture.join(side), root, &[]);
        let d = definition(
            "go-public-api",
            json!({"goPath": go}),
            json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false}),
        );
        let extraction = collect(root, &d, true).unwrap();
        engine("normalize", json!({"extraction":extraction})).unwrap()
    };
    let before = collect_side("before");
    let after = collect_side("after");
    assert_eq!(after["metadata"]["ecosystem"], "go");
    assert!(
        !items(&after, "entities")
            .iter()
            .any(|entity| entity["id"].as_str().unwrap().contains("internal")),
        "internal packages aren't importable, so they aren't API"
    );
    let comparison = api_compatibility(&before, &after);
    let verdicts = verdicts(&comparison, &before, &after);
    let mut breaking: Vec<String> = verdicts
        .iter()
        .filter(|(_, level, _)| level == "breaking")
        .map(|(label, ..)| label.clone())
        .collect();
    let mut other: Vec<String> = verdicts
        .iter()
        .filter(|(_, level, _)| level != "breaking")
        .map(|(label, ..)| label.clone())
        .collect();
    breaking.sort();
    other.sort();
    assert_eq!(
        breaking,
        ["Delete", "Entry", "Len", "MaxEntries", "New", "ReadOnlyStore", "Total", "Version"]
    );
    assert_eq!(other, ["Amount", "Option", "Tags", "WithLimit"]);
    assert!(!verdicts.iter().any(|(_, level, _)| level == "unknown"));

    if std::env::var("PROJECTIONS_APIDIFF").as_deref() != Ok("1") {
        eprintln!("PROJECTIONS_APIDIFF is not 1; skipping the apidiff cross-check");
        return;
    }
    let export = |side: &str| {
        let directory = scratch.0.join(format!("apidiff-{side}"));
        copy(&fixture.join(side), &directory, &[]);
        let file = scratch.0.join(format!("{side}.export"));
        succeed(
            Command::new(&go)
                .current_dir(&directory)
                .args(["run", APIDIFF, "-w"])
                .arg(&file)
                .arg("example.com/ledger"),
        );
        file
    };
    let (old, new) = (export("before"), export("after"));
    let output = Command::new(&go).args(["run", APIDIFF]).arg(&old).arg(&new).output().unwrap();
    let report = String::from_utf8_lossy(&output.stdout).into_owned();
    let section = |heading: &str| -> Vec<String> {
        let mut names: Vec<String> = report
            .split(heading)
            .nth(1)
            .unwrap_or("")
            .lines()
            .skip(1)
            .take_while(|line| line.starts_with("- "))
            .map(|line| {
                let name = line[2..].split(':').next().unwrap();
                name.rsplit('.').next().unwrap().trim_matches(['(', ')', '*']).to_owned()
            })
            .collect();
        names.sort();
        names
    };
    assert_eq!(section("Incompatible changes:"), breaking, "{report}");
    assert_eq!(section("Compatible changes:"), other, "{report}");
}

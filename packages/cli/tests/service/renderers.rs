//! Assets and renderer bundles: what is served, and under which trust.

use std::{fs, path::Path};

use projections_cli::service;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::{Fixture, assets, commit_all, git};

#[tokio::test]
async fn renderer_traversal_symlinks_and_size_are_rejected() {
    let fixture = Fixture::new(false, true, false).await;
    let renderers = fixture.root.join("viewer/renderers");
    fs::create_dir_all(renderers.join("basic")).unwrap();
    fs::write(renderers.join("basic/index.html"), "<!doctype html>").unwrap();
    for path in [
        "/renderers/%2e%2e/secret",
        "/renderers/a/%2e/secret",
        "/renderers/a//secret",
        "/renderers/a%5csecret",
        "/renderers/%00",
        "/renderers/%ff",
        "/renderers/%xx",
    ] {
        assert_eq!(fixture.request("GET", path, vec![], b"").await.status, 400, "{path}");
    }
    assert_eq!(fixture.get("/renderers/absent/index.html").await.status, 404);
    assert_eq!(
        fixture
            .request("POST", "/renderers/basic/index.html", fixture.auth(), b"{}")
            .await
            .status,
        405
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("basic/index.html", renderers.join("link.html")).unwrap();
        std::os::unix::fs::symlink("basic", renderers.join("link")).unwrap();
        assert_eq!(fixture.get("/renderers/link.html").await.status, 403);
        assert_eq!(fixture.get("/renderers/link/index.html").await.status, 403);
    }
    fs::File::create(renderers.join("large.html"))
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    assert_eq!(fixture.get("/renderers/large.html").await.status, 404);
    fixture.close().await;
}

#[tokio::test]
async fn missing_source_and_incompatible_browser_assets_fail_before_startup() {
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("inspector-assets-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let options = || service::InspectorOptions {
        repo: root.clone(),
        trust: false,
        document: Some(Value::Null),
        custom_renderers: false,
        renderer_bundle: None,
        assets: root.clone(),
        fixtures: None,
        executable: Some(env!("CARGO_BIN_EXE_projections").into()),
        explore: None,
        candidates: Vec::new(),
        execution: crate::support::policy(),
    };
    assert!(service::Service::new(options()).await.is_err());
    assets(&root);
    // The mountable bundle hosts load must be a prebuilt script.
    fs::write(root.join("mount.js"), "").unwrap();
    assert!(service::Service::new(options()).await.is_err());
    assets(&root);
    fs::remove_file(root.join("mount.css")).unwrap();
    assert!(service::Service::new(options()).await.is_err());
    assets(&root);
    fs::write(root.join("engine/engine.wasm"), b"not Wasm").unwrap();
    assert!(service::Service::new(options()).await.is_err());
    assets(&root);
    fs::remove_file(root.join("engine/worker-entry.js")).unwrap();
    assert!(service::Service::new(options()).await.is_err());
    fs::remove_dir_all(root).unwrap();
}

/// The renderer `ui` with its manifest and this page, and the projection `custom` that uses it.
fn custom_renderer(repo: &Path, html: &str) {
    fs::create_dir_all(repo.join("ui")).unwrap();
    fs::write(
        repo.join("ui/renderer.json"),
        r#"{"format":"projections.renderer","version":0,"name":"flags","title":"Flags","handles":[]}"#,
    )
    .unwrap();
    fs::write(repo.join("ui/index.html"), html).unwrap();
    crate::support::write(
        repo.join(".projections/custom/projection.json"),
        serde_json::to_vec(&json!({"id": "custom", "extractor": "repository-map", "renderer": {"bundle": "ui"}})).unwrap(),
    )
    .unwrap();
}

/// Makes `commit` the default branch, as a clone's `refs/remotes/origin/HEAD` names it.
fn default_branch(repo: &Path, commit: &str) {
    git(repo, &["update-ref", "refs/remotes/origin/main", commit]);
    git(repo, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
}

/// The status of each revision's `custom/index.html` from the service.
async fn renderer_statuses(fixture: &Fixture, revisions: &[&str]) -> Vec<u16> {
    let prefix = fixture.get("/api/renderers").await.json()["customRendererBase"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut statuses = Vec::new();
    for revision in revisions {
        let response = fixture
            .request("GET", &format!("{prefix}{revision}/custom/index.html"), vec![], b"")
            .await;
        statuses.push(response.status);
    }
    statuses
}

#[tokio::test]
async fn custom_renderers_need_trust_on_every_revision() {
    let fixture = Fixture::new(false, false, false).await;
    let repo = fixture.root.join("repo");
    custom_renderer(&repo, "<!doctype html><p>base</p>");
    let base = commit_all(&repo);
    git(&repo, &["checkout", "--quiet", "-b", "side"]);
    custom_renderer(&repo, "<!doctype html><p>side</p>");
    let side = commit_all(&repo);
    git(&repo, &["checkout", "--quiet", &base]);
    // The working tree and HEAD hold the default branch's bundle, byte for byte: it is repository code all the same.
    default_branch(&repo, &base);

    let policy = |definitions: &Value| definitions["policies"][0].clone();
    let definitions = fixture.get("/api/definitions").await.json();
    assert_eq!(definitions["executionAuthorized"], false);
    // The policies' fields are deprecated, and always false: only a service without trust withholds the renderer.
    assert_eq!(
        definitions["policies"],
        json!([
            {"id": "custom", "requiresTrust": false, "rendererRequiresTrust": false},
            {"id": "example", "requiresTrust": false, "rendererRequiresTrust": false},
        ])
    );
    let definitions = fixture.get(&format!("/api/definitions?ref={side}")).await.json();
    assert_eq!(
        policy(&definitions),
        json!({"id": "custom", "requiresTrust": false, "rendererRequiresTrust": false})
    );
    let revisions = ["working-tree", base.as_str(), side.as_str()];
    assert_eq!(renderer_statuses(&fixture, &revisions).await, [403, 403, 403]);
    let prefix = fixture.get("/api/renderers").await.json()["customRendererBase"].clone();
    let response = fixture
        .request("GET", &format!("{}{base}/custom/index.html", prefix.as_str().unwrap()), vec![], b"")
        .await;
    assert!(
        response.text().contains("serves no repository's custom renderer"),
        "{}",
        response.text()
    );

    // A built-in extractor that runs no repository code needs no --trust; the built-in renderer draws its extraction.
    let job = fixture.job(json!({"projectionId": "custom", "before": "HEAD"})).await;
    let job = fixture.finished(job["id"].as_str().unwrap()).await;
    assert_eq!(job["status"], "completed", "{job}");

    // A symbolic revision isn't a renderer URL segment: its definitions name the commit, which is.
    let head = fixture.get("/api/definitions?ref=HEAD").await.json();
    assert_eq!(head["ref"], "HEAD");
    assert_eq!(head["commit"], base.as_str());
    assert_eq!(definitions["commit"], json!(side));
    assert!(fixture.get("/api/definitions").await.json().get("commit").is_none());
    assert_eq!(
        renderer_statuses(&fixture, &["HEAD", head["commit"].as_str().unwrap()]).await,
        [400, 403]
    );
    fixture.close().await;
}

#[tokio::test]
async fn trusted_services_run_every_custom_renderer() {
    let fixture = Fixture::new(true, false, false).await;
    let repo = fixture.root.join("repo");
    custom_renderer(&repo, "<!doctype html><p>base</p>");
    let base = commit_all(&repo);
    git(&repo, &["checkout", "--quiet", "-b", "side"]);
    custom_renderer(&repo, "<!doctype html><p>side</p>");
    let side = commit_all(&repo);
    // The pull request head checked out, with no default branch at all.
    let definitions = fixture.get("/api/definitions").await.json();
    assert_eq!(definitions["executionAuthorized"], true);
    assert_eq!(definitions["policies"][0]["rendererRequiresTrust"], false);
    let statuses = renderer_statuses(&fixture, &["working-tree", base.as_str(), side.as_str()]).await;
    assert_eq!(statuses, [200, 200, 200]);
    fixture.close().await;
}

/// A renderer development server serves the package's live sources, repository
/// code like the built bundle, so the Inspector is offered one only with --trust.
#[tokio::test]
async fn renderer_development_servers_need_trust() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let manifest = r#"{"format":"projections.renderer","version":0,"name":"flags","title":"Flags","handles":[]}"#;
        for mut stream in listener.incoming().flatten() {
            // The whole request first: closing with unread bytes resets the connection, losing the response.
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => request.extend_from_slice(&buffer[..read]),
                }
            }
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{manifest}",
                manifest.len()
            );
            let _ = stream.shutdown(std::net::Shutdown::Write);
        }
    });
    for trust in [false, true] {
        let fixture = Fixture::new(trust, false, false).await;
        let repo = fixture.root.join("repo");
        custom_renderer(&repo, "<!doctype html><p>built</p>");
        // The bundle as a renderer package's build output: `ui/dist` beside its package.json.
        fs::rename(repo.join("ui"), repo.join("dist")).unwrap();
        fs::create_dir_all(repo.join("ui")).unwrap();
        fs::rename(repo.join("dist"), repo.join("ui/dist")).unwrap();
        fs::write(repo.join("ui/package.json"), r#"{"name":"flags","private":true}"#).unwrap();
        crate::support::write(
            repo.join(".projections/custom/projection.json"),
            serde_json::to_vec(&json!({"id": "custom", "extractor": "repository-map", "renderer": {"bundle": "ui/dist"}})).unwrap(),
        )
        .unwrap();
        commit_all(&repo);
        fs::create_dir_all(repo.join("ui/node_modules/.projections")).unwrap();
        fs::write(
            repo.join("ui/node_modules/.projections/renderer-dev-server.json"),
            serde_json::to_vec(&json!({"format": "projections.renderer-dev-server", "version": 0,
                "url": format!("http://127.0.0.1:{port}/"), "name": "flags"}))
            .unwrap(),
        )
        .unwrap();
        // The CLI gives a development server 300 ms to answer; under load a trusted read may miss it, so it is retried.
        let mut policy = Value::Null;
        for _ in 0..10 {
            policy = fixture.get("/api/definitions").await.json()["policies"][0].clone();
            if !trust || policy.get("rendererDevServer").is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        assert_eq!(policy["rendererRequiresTrust"], false, "deprecated, and always false");
        assert_eq!(policy.get("rendererDevServer").is_some(), trust, "{trust}: {policy}");
        fixture.close().await;
    }
}

/// A renderer by its package (`{source}`): the package's `renderer.json` says where its output is. Committed output and
/// a single HTML document are read from each revision; a build's output only from the working tree, where it's built.
#[tokio::test]
async fn renderer_packages_serve_their_output() {
    let fixture = Fixture::new(true, false, false).await;
    let repo = fixture.root.join("repo");
    let manifest = json!({"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": []});
    let source = |fields: Value| {
        let mut source = manifest.clone();
        source.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        serde_json::to_vec(&source).unwrap()
    };
    let define = |id: &str, package: &str| {
        crate::support::write(
            repo.join(format!(".projections/{id}/projection.json")),
            serde_json::to_vec(&json!({"id": id, "extractor": "repository-map", "renderer": {"source": package}})).unwrap(),
        )
        .unwrap();
    };
    // Committed output.
    fs::create_dir_all(repo.join("committed/dist")).unwrap();
    fs::write(repo.join("committed/renderer.json"), source(json!({"output": "dist"}))).unwrap();
    fs::write(repo.join("committed/dist/index.html"), "<p>committed</p>").unwrap();
    fs::write(repo.join("committed/dist/renderer.json"), manifest.to_string()).unwrap();
    define("committed", "committed");
    // A raw HTML renderer: its manifest is the package's own, less `output`.
    fs::create_dir_all(repo.join("page")).unwrap();
    fs::write(
        repo.join("page/renderer.json"),
        source(json!({"output": "page.html", "nests": ["graph"]})),
    )
    .unwrap();
    fs::write(repo.join("page/page.html"), "<p>page</p>").unwrap();
    define("page", "page");
    // Built by its command into a directory Git ignores.
    fs::create_dir_all(repo.join("built/out")).unwrap();
    let build = json!({"build": {"command": ["node", "build.js"], "output": "out"}});
    fs::write(repo.join("built/renderer.json"), source(build)).unwrap();
    fs::write(repo.join("built/.gitignore"), "out/\n").unwrap();
    define("built", "built");
    let base = commit_all(&repo);
    fs::write(repo.join("built/out/index.html"), "<p>built</p>").unwrap();
    fs::write(repo.join("built/out/renderer.json"), manifest.to_string()).unwrap();

    let prefix = fixture.get("/api/renderers").await.json()["customRendererBase"]
        .as_str()
        .unwrap()
        .to_owned();
    let get = async |revision: &str, path: &str| {
        let response = fixture.request("GET", &format!("{prefix}{revision}/{path}"), vec![], b"").await;
        (response.status, response.text())
    };
    for revision in ["working-tree", base.as_str()] {
        assert_eq!(get(revision, "committed/index.html").await, (200, "<p>committed</p>".to_owned()));
        assert_eq!(get(revision, "page/index.html").await, (200, "<p>page</p>".to_owned()));
        let (status, served) = get(revision, "page/renderer.json").await;
        assert_eq!(status, 200);
        let mut expected = manifest.clone();
        expected["nests"] = json!(["graph"]);
        assert_eq!(serde_json::from_str::<Value>(&served).unwrap(), expected);
    }
    assert_eq!(get("working-tree", "built/index.html").await, (200, "<p>built</p>".to_owned()));
    let (status, message) = get(&base, "built/index.html").await;
    assert_eq!(status, 404);
    assert!(message.contains("only the working tree's is built locally"), "{message}");

    // The commit's definitions say so, and the Inspector draws with the built-in renderer instead.
    let policies = |definitions: Value| definitions["policies"].as_array().unwrap().clone();
    let at_base = policies(fixture.get(&format!("/api/definitions?ref={base}")).await.json());
    let unavailable: Vec<_> = at_base.iter().filter(|policy| policy["rendererUnavailable"].is_string()).collect();
    assert_eq!(unavailable.len(), 1, "{at_base:?}");
    assert_eq!(unavailable[0]["id"], "built");
    assert!(unavailable[0]["rendererUnavailable"].as_str().unwrap().contains("`node build.js`"));
    let working = policies(fixture.get("/api/definitions").await.json());
    assert!(
        working.iter().all(|policy| policy.get("rendererUnavailable").is_none()),
        "{working:?}"
    );
    fixture.close().await;
}

//! Go request flows: each HTTP route a Go module registers (net/http, chi, gorilla/mux, gin, echo and fiber), the
//! module functions its handler and middleware reach, and the storage and outside services those reach.
//!
//! The built-in is decomposable (docs/design/decomposable-built-ins.md): everything it extracts is the Go SDK's public
//! `requestflows` package, and the program it runs, `cmd/go-request-flows` in the Go SDK module, is that package's
//! default composition, `requestflows.Main(requestflows.Default)`. This crate only describes it and starts that program
//! with the project's own Go toolchain, passing it the extractor request, as the runner passes one to a custom
//! extractor that composes its own passes on top.

use anyhow::Result;
use projections_extractor_go_support::{module, package_sources, run_program};
use projections_extractor_sdk::{Context, Descriptor, Trust, exported, path};
use serde_json::{Value, json};

pub const ID: &str = "go-request-flows";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Go request flows",
        description: "The HTTP routes a Go module registers (net/http, chi, gorilla/mux, gin, echo, fiber), the module functions they call and the databases, caches, queues, outside services and feature flags those read, write, call or check",
        schema: "architecture/v0",
        renderer: "architecture",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "module": "Module directory (holding go.mod), relative to the repository root; default the root",
            "patterns": "Go package patterns, relative to the module; default [\"./...\"]. Flows are followed only through the packages they match",
            "detail": "functions (the default) or packages: draw each package's entry functions, or only its packages, an overview in which a comparison shows only the relationships between packages that change",
            "flagChecks": "The module's own feature-flag checks, by name relative to the module (`internal/flags.(*Flags).Enabled`, `internal/flags.Enabled`): each function's first string parameter is the flag's key, so a call passing a constant there, also through the module's own wrappers, is gated by that flag",
            "goHelperPath": "Optional compatible helper executable",
            "goPath": "Go executable"
        }),
        template_inputs: None,
        // Go finds the user's module cache through HOME, or on Windows these. Type-checking a mid-size module with a
        // cold build cache takes longer than the default 30 s.
        template_execution: Some(
            json!({"environment": ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "GOPATH", "GOCACHE", "GOMODCACHE"]}),
        ),
        // Explore proposes it only for a module whose Go sources serve HTTP (see `serves_http`).
        detects: &["go.mod", "**/go.mod"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    true
}

/// The files whose changes may change what it shows, given `inputs`: the module's Go sources its `patterns` match,
/// and its `go.mod`. Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let sources = package_sources(inputs);
    let mut patterns: Vec<&str> = sources.iter().map(String::as_str).collect();
    patterns.push("go.mod");
    under(&path(inputs, "module").unwrap_or_default(), &patterns)
}

/// The router packages whose import marks a Go source as serving HTTP.
const ROUTER_IMPORTS: [&str; 5] = [
    "\"github.com/go-chi/chi",
    "\"github.com/gorilla/mux\"",
    "\"github.com/gin-gonic/gin\"",
    "\"github.com/labstack/echo",
    "\"github.com/gofiber/fiber",
];

/// What a Go source registering net/http handlers calls.
const NET_HTTP_REGISTRATIONS: [&str; 4] = [".HandleFunc(", ".Handle(", "http.HandlerFunc(", "ServeMux"];

/// Whether Go `source` likely serves HTTP, cheaply, without parsing: it imports one of the router libraries the
/// extractor reads, or imports `net/http` and registers a handler. Explore proposes the extractor for a module with
/// such a source.
pub fn serves_http(source: &str) -> bool {
    if ROUTER_IMPORTS.iter().any(|import| source.contains(import)) {
        return true;
    }
    source.contains("\"net/http\"") && NET_HTTP_REGISTRATIONS.iter().any(|call| source.contains(call))
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    // A prebuilt helper runs instead of `go run` of the shipped one.
    if let Some(helper) = inputs.get("goHelperPath").and_then(Value::as_str) {
        return vec![projections_extractor_sdk::Program {
            input: Some("goHelperPath"),
            ..projections_extractor_sdk::Program::fixed(
                helper,
                "build the Go helper inputs.goHelperPath names, or remove inputs.goHelperPath to run the shipped helper with go",
            )
        }];
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "goPath",
        "go",
        "install Go (https://go.dev/doc/install)",
    )]
}

/// The Go SDK module's program that is this built-in.
pub const PROGRAM: &str = "./cmd/go-request-flows";

pub fn collect(cx: &Context) -> Result<Value> {
    // The module must stay inside the repository, without symlinks on the way; the program reads it from the request.
    if let Some(module) = module(cx.definition())? {
        path(cx.root(), &module, false, true)?;
    }
    let request = serde_json::to_string(cx.request())?;
    exported(run_program(cx, PROGRAM, vec![], Some(&request))?, "architecture/v0")
}

#[cfg(test)]
mod tests {
    use super::*;
    use projections_extractor_sdk::{Output, testing};
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn relevance_hints_are_the_modules_go_sources() {
        assert_eq!(relevance(&json!({})), ["**/*.go", "go.mod"]);
        assert_eq!(
            relevance(&json!({"module": "services/api", "patterns": ["./internal/..."]})),
            ["services/api/internal/**/*.go", "services/api/go.mod"]
        );
    }

    #[test]
    fn a_source_serves_http_when_it_imports_a_router_or_registers_a_handler() {
        assert!(serves_http("import \"github.com/go-chi/chi/v5\"\n"));
        assert!(serves_http("import (\n\t\"github.com/gin-gonic/gin\"\n)\n"));
        assert!(serves_http("import \"net/http\"\nfunc main() { http.HandleFunc(\"/\", index) }"));
        assert!(serves_http("import \"net/http\"\nvar mux = http.NewServeMux()"));
        // An HTTP client isn't a server.
        assert!(!serves_http(
            "import \"net/http\"\nfunc get() { http.Get(\"https://example.com\") }"
        ));
        assert!(!serves_http("package main\nfunc main() {}"));
    }

    fn scratch() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/go-request-flows-unit-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("go.mod"), "module example.com/shop\n").unwrap();
        projections_extractor_sdk::canonical(&root).unwrap()
    }

    /// The built-in is the Go SDK's program: it gets the extractor request on stdin, as an extension would, and its
    /// extraction is the built-in's, unchanged.
    #[test]
    fn the_program_gets_the_request_and_its_extraction_is_the_built_ins() {
        let root = scratch();
        let extraction = json!({"protocolVersion": 0, "schema": "architecture/v0", "presence": "present",
            "entities": [{"id": "route:GET /items", "kind": "route", "label": "GET /items"}], "relationships": [],
            "metadata": {"ecosystem": "go", "detail": "functions"}});
        let returned = extraction.clone();
        let definition = json!({"id": ID, "extractor": ID, "inputs": {"goHelperPath": "/opt/go-request-flows", "detail": "packages"}});
        let cx = testing::trusted(&root, definition).with_tools(move |call| {
            assert_eq!(call.argv, ["/opt/go-request-flows"]);
            let request: Value = serde_json::from_str(call.stdin.unwrap()).unwrap();
            assert_eq!(request["projection"]["definition"]["inputs"]["detail"], "packages");
            Ok(Output {
                stdout: returned.to_string(),
                stderr: String::new(),
            })
        });
        assert_eq!(collect(&cx).unwrap(), extraction);
        fs::remove_dir_all(&root).unwrap();
    }

    /// The module the program reads stays inside the repository.
    #[test]
    fn a_module_outside_the_repository_is_refused() {
        let root = scratch();
        for module in ["../elsewhere", "/etc"] {
            let definition = json!({"id": ID, "extractor": ID, "inputs": {"goHelperPath": "/opt/go-request-flows", "module": module}});
            let cx = testing::trusted(&root, definition).with_tools(|_| unreachable!("the program never runs"));
            assert!(collect(&cx).is_err(), "{module}");
        }
        fs::remove_dir_all(&root).unwrap();
    }
}

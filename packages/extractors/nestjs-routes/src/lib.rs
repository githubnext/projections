//! NestJS routes: the routes a NestJS application's controllers declare, read from their TypeScript source without the
//! TypeScript compiler, the repository's `node_modules` or running the application.
//!
//! The built-in is the TypeScript library `@githubnext/projections-sdk/extractors/nestjs-routes`'s default composition
//! (`packages/extractors/nestjs-routes/src/routes.ts`), which the Node helper Projections ships runs
//! (`../typescript-support`) with the machine's Node.js. It reads files alone: the runner may give it a commit as Git
//! objects, and it needs no `--trust`. This crate describes it, and holds what must run before or without Node: its
//! inputs' checks, the extraction of a revision without TypeScript source, and what `projections explore` reads (which
//! files it reads, and a cheap check for a computed global prefix).

mod absent;
mod prefix;
mod sources;

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor, Program, Trust};
use serde_json::{Value, json};

pub use prefix::computed_global_prefix;
pub use sources::{discovered as discovered_source, source_file};

pub const ID: &str = "nestjs-routes";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "NestJS routes",
        description: "A NestJS application's controllers: each route's method, path, controller handler, version and guards",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "sources": "TypeScript files, folders or globs to read; otherwise every .ts file outside node_modules, build output and tests",
            "globalPrefix": "The global prefix every route has, in place of what setGlobalPrefix sets (\"\" for none); otherwise read from each application's setGlobalPrefix call",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &[
            "*.controller.ts",
            "**/*.controller.ts",
            "*.controller.mts",
            "**/*.controller.mts",
            "*.controller.cts",
            "**/*.controller.cts",
        ],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let sources = globs(inputs, &["sources"]);
    if sources.is_empty() {
        under(".", &["**/*.ts", "**/*.mts", "**/*.cts"])
    } else {
        sources
    }
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// Node.js the built-in itself runs on, which reads files alone.
pub fn programs(_inputs: &Value) -> Vec<Program> {
    vec![Program::fixed("node", projections_extractor_typescript_support::INSTALL_NODE)]
}

/// The routes the revision's controllers declare, read by the TypeScript library in the Node helper.
pub fn collect(cx: &Context) -> Result<Value> {
    // Checked here too, as the library checks them, so an invalid input fails the same way without Node, and a revision
    // without TypeScript source to discover is absent without it.
    absent::check_inputs(&cx.definition()["inputs"])?;
    if let Some(extraction) = absent::without_source(cx)? {
        return Ok(extraction);
    }
    let mut extraction = projections_extractor_typescript_support::node_helper(cx)?;
    // A status code past JavaScript's safe integers comes as the exact number it is.
    projections_extractor_sdk::numbers::read_written(&mut extraction);
    Ok(extraction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_files_alone_with_the_machine_s_node() {
        let described = descriptor();
        assert!(matches!(described.access, projections_extractor_sdk::Access::Files));
        assert!(matches!(described.trust, Trust::None));
        assert!(!requires_trust(&json!({})));
        assert_eq!(programs(&json!({}))[0].program, "node");
    }
}

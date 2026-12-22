//! NestJS routes: the routes a NestJS application's controllers declare, read from their TypeScript source without
//! Node, the TypeScript compiler, the repository's `node_modules` or running the application.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-nestjs-routing` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_nestjs_routing::{NEST_CORE, Nest, Scanned, application, defaults, extract, nest_packages, scan};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_nestjs_routing::sources::{discovered as discovered_source, source_file};

pub const ID: &str = "nestjs-routes";

/// The path of the first of `sources` (each a TypeScript file's path and text) that sets a global prefix whose value
/// the route reader can't infer: a computed `setGlobalPrefix` argument on an application `NestFactory` created, or on
/// a parameter of a function among `sources` that the application is passed to, as the reader counts them. A call on
/// anything else, such as NestJS's own `this.config.setGlobalPrefix(prefix)`, sets no application's prefix; a file
/// that can't be tokenized is skipped.
pub fn computed_global_prefix<'s>(sources: impl IntoIterator<Item = (&'s str, &'s str)>) -> Option<&'s str> {
    let mut packages = nest_packages();
    packages.push(NEST_CORE.to_owned());
    let (paths, files): (Vec<&str>, Vec<Scanned>) = sources
        .into_iter()
        .filter_map(|(path, source)| Some((path, scan(source).ok()?)))
        .unzip();
    let scanned: Vec<&Scanned> = files.iter().collect();
    let core: Vec<Nest> = files.iter().map(|file| Nest::of(&file.imports, &packages)).collect();
    let on = application::on_applications(&scanned, &core);
    let computed = |(file, on): (&Scanned, &Vec<bool>)| {
        file.calls
            .iter()
            .zip(on)
            .any(|(call, on)| *on && call.method() == "setGlobalPrefix" && application::global_prefix(call).is_err())
    };
    let first = files.iter().zip(&on).position(computed)?;
    Some(paths[first])
}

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

/// The default pipeline of the `nestjs-routing` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computed_prefix_detection_uses_the_route_scanner() {
        let main = "import { NestFactory } from '@nestjs/core';\nconst app = await NestFactory.create(AppModule);\n";
        for (call, computed) in [
            ("app.setGlobalPrefix(config.get('prefix'), {exclude: ['/']})", true),
            ("app.setGlobalPrefix('api' + suffix)", true),
            ("app.setGlobalPrefix(`api/${version}`)", true),
            ("app.setGlobalPrefix('api', {exclude: ['/']})", false),
            (
                "// app.setGlobalPrefix(config.value)\nconst text = 'app.setGlobalPrefix(value)'",
                false,
            ),
        ] {
            let source = format!("{main}{call}");
            assert_eq!(
                computed_global_prefix([("src/main.ts", source.as_str())]),
                computed.then_some("src/main.ts"),
                "{call}"
            );
        }
    }

    #[test]
    fn only_a_computed_prefix_on_an_application_nest_factory_created_counts() {
        // NestJS's own implementation, and an application a testing module creates, set no application's prefix.
        let framework =
            "export class NestApplication {\n  setGlobalPrefix(prefix: string) {\n    this.config.setGlobalPrefix(prefix);\n  }\n}\n";
        let test = "const app = moduleRef.createNestApplication();\napp.setGlobalPrefix(prefix);\n";
        let main = "import { NestFactory } from '@nestjs/core';\nconst app = await NestFactory.create(AppModule);\nconfigure(app);\n";
        let setup = "export function configure(app) {\n  app.setGlobalPrefix(process.env.PREFIX);\n}\n";
        let sources = [("packages/core/nest-application.ts", framework), ("integration/e2e.ts", test)];
        assert_eq!(computed_global_prefix(sources), None);
        // A helper the application is passed to, in another file, sets it.
        assert_eq!(computed_global_prefix([("src/setup.ts", setup)]), None);
        let sources = [sources[0], ("src/setup.ts", setup), ("src/main.ts", main)];
        assert_eq!(computed_global_prefix(sources), Some("src/setup.ts"));
    }
}

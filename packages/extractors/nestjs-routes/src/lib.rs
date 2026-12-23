//! NestJS routes: the routes a NestJS application's controllers declare, read from their TypeScript source without
//! Node, the TypeScript compiler, the repository's `node_modules` or running the application.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-nestjs-routing` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_nestjs_routing::application::Receiver;
use projections_extractor_nestjs_routing::{NEST_CORE, Nest, Scanned, application, defaults, extract, nest_packages, scan};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_nestjs_routing::sources::{discovered as discovered_source, source_file};

pub const ID: &str = "nestjs-routes";

/// The path of the first of `sources` (each a TypeScript file's path and text) that sets a global prefix whose value
/// the route reader can't infer: a computed `setGlobalPrefix` argument on anything but what the reader proves is no
/// application `NestFactory` created (NestJS's own `this.config.setGlobalPrefix(prefix)` inside its `setGlobalPrefix`,
/// an application a testing module creates). A file that can't be tokenized is skipped. Each source is scanned as it is
/// read, and only what it declares is kept.
pub fn computed_global_prefix<P: AsRef<str>, S: AsRef<str>>(sources: impl IntoIterator<Item = (P, S)>) -> Option<String> {
    let mut packages = nest_packages();
    packages.push(NEST_CORE.to_owned());
    let (paths, files): (Vec<String>, Vec<Scanned>) = sources
        .into_iter()
        .filter_map(|(path, source)| Some((path.as_ref().to_owned(), scan(source.as_ref()).ok()?)))
        .unzip();
    let scanned: Vec<&Scanned> = files.iter().collect();
    let core: Vec<Nest> = files.iter().map(|file| Nest::of(&file.imports, &packages)).collect();
    let receivers = application::receivers(&scanned, &core);
    let computed = |(file, receivers): (&Scanned, &Vec<Receiver>)| {
        file.calls.iter().zip(receivers).any(|(call, receiver)| {
            *receiver != Receiver::Other && call.method() == "setGlobalPrefix" && application::global_prefix(call).is_err()
        })
    };
    let first = files.iter().zip(&receivers).position(computed)?;
    paths.into_iter().nth(first)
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
                computed_global_prefix([("src/main.ts", source.as_str())]).as_deref(),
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
        // A helper no application is passed to by name may still set one's prefix; one it is passed to, in another
        // file, sets it.
        assert_eq!(computed_global_prefix([("src/setup.ts", setup)]).as_deref(), Some("src/setup.ts"));
        let sources = [sources[0], ("src/setup.ts", setup), ("src/main.ts", main)];
        assert_eq!(computed_global_prefix(sources).as_deref(), Some("src/setup.ts"));
        // Through a helper that only forwards it, and a generic one called with a type argument.
        let forward = "export function configure(app) {\n  prefix<INestApplication>(app);\n}\n";
        let prefix = "export function prefix<T extends INestApplication>(app: T) {\n  app.setGlobalPrefix(process.env.PREFIX);\n}\n";
        let sources = [("src/main.ts", main), ("src/setup.ts", forward), ("src/prefix.ts", prefix)];
        assert_eq!(computed_global_prefix(sources).as_deref(), Some("src/prefix.ts"));
    }
}

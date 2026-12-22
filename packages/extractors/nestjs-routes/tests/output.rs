//! nestjs-routes' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and input,
//! byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_nestjs_routes::collect;
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(files);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

const HELPERS: [(&str, &str); 6] = [
    (
        "src/main.ts",
        "import { NestFactory as Factory } from '@nestjs/core';\nimport { configure } from './setup';\n\nconst app = await Factory.create(AppModule);\nconfigure(app);\n",
    ),
    (
        "src/setup.ts",
        "export function configure(app) {\n  app.setGlobalPrefix('api');\n  app.enableVersioning();\n}\n",
    ),
    (
        "src/app.module.ts",
        "import { Module } from '@nestjs/common';\nimport * as core from '@nestjs/core';\nimport { RouterModule as Router } from '@nestjs/core';\n\n@Module({ imports: [Router.register([{ path: 'admin', module: AdminModule }]), core.RouterModule.register([{ path: 'ops', module: OpsModule }])] })\nexport class AppModule {}\n\n@Module({ controllers: [UsersController] })\nexport class AdminModule {}\n\n@Module({ controllers: [HealthController] })\nexport class OpsModule {}\n",
    ),
    (
        "src/users.controller.ts",
        "import {} {x} from '@nestjs/common';\nimport { Controller, Get } from '@nestjs/common';\n\n@Controller('users')\nexport class UsersController {\n  @Get()\n  list() {\n    if (true) /}/.test('x');\n  }\n\n  @Get(':id')\n  one() {}\n}\n\n@Controller('health')\nexport class HealthController {\n  @Get()\n  check() {\n    return `${/`/.test('x')}`;\n  }\n}\n",
    ),
    (
        "src/options.controller.ts",
        "import { Controller, Get } from '@nestjs/common';\nimport { options } from './options';\n\n@Controller({ ...options })\nexport class SpreadController {\n  @Get()\n  a() {}\n}\n\n@Controller({ path: 'safe', ...options })\nexport class SafeController {\n  @Get()\n  b() {}\n}\n\nabstract class Base {\n  @Get('x')\n  foo() {}\n\n  @Get('y')\n  bar() {}\n}\n\nclass Middle extends Base {\n  foo() {}\n}\n\n@Controller('c')\nexport class LeafController extends Middle {}\n",
    ),
    (
        "src/page.controller.tsx",
        "import { Controller, Get } from '@nestjs/common';\n\n@Controller('page')\nexport class PageController {\n  @Get()\n  render() {\n    return <main />;\n  }\n}\n",
    ),
];

const COMPUTED: [(&str, &str); 2] = [
    (
        "src/main.ts",
        "import { NestFactory } from '@nestjs/core';\n\nconst app = await NestFactory.create(AppModule);\napp.setGlobalPrefix(process.env.PREFIX ?? 'api');\n",
    ),
    (
        "src/orders.controller.ts",
        "import { Controller, Get } from '@nestjs/common';\n\n@Controller('orders')\nexport class OrdersController {\n  @Get()\n  list() {}\n}\n",
    ),
];

const OUTSIDE: [(&str, &str); 5] = [
    (
        "apps/api/src/main.ts",
        "import { NestFactory } from '@nestjs/core';\nimport { configure } from '@app/shared';\nconst app = await NestFactory.create(ApiModule);\nconfigure(app);\n",
    ),
    (
        "apps/api/src/orders.controller.ts",
        "import { Controller, Get } from '@nestjs/common';\n@Controller('orders')\nexport class OrdersController {\n  @Get()\n  list() {}\n}\n",
    ),
    (
        "apps/admin/src/main.ts",
        "import { NestFactory } from '@nestjs/core';\nconst app = await NestFactory.create(AdminModule);\napp.setGlobalPrefix('admin');\n",
    ),
    (
        "apps/admin/src/users.controller.ts",
        "import { Controller, Get } from '@nestjs/common';\n@Controller('users')\nexport class UsersController {\n  @Get()\n  list() {}\n}\n",
    ),
    (
        "libs/shared/src/setup.ts",
        "export function configure(app) {\n  app.enableVersioning({ type: VersioningType.URI, defaultVersion: '1' });\n}\n",
    ),
];

#[test]
fn nestjs_routes_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = |name: &str| {
        let root = scratch.path().join(name);
        fs::create_dir_all(&root).unwrap();
        root
    };

    for revision in ["v1", "v2"] {
        let at = root(&format!("orders-{revision}"));
        copy(&fixtures().join("orders").join(revision), &at);
        check(&format!("orders-{revision}"), &at, json!({}));
    }
    let orders = root("orders");
    copy(&fixtures().join("orders/v2"), &orders);
    check("prefix-input", &orders, json!({"globalPrefix": "internal"}));
    check("prefix-none", &orders, json!({"globalPrefix": ""}));
    check("prefix-not-text", &orders, json!({"globalPrefix": 7}));

    let monorepo = root("monorepo");
    copy(&fixtures().join("monorepo"), &monorepo);
    write(
        &monorepo,
        "node_modules/@nestjs/core/router/dummy.controller.ts",
        "import { Controller } from '@nestjs/common';\n@Controller('dependency')\nexport class DependencyController {}\n",
    );
    check("monorepo", &monorepo, json!({}));
    check("monorepo-prefix-input", &monorepo, json!({"globalPrefix": "edge"}));
    check(
        "selected",
        &monorepo,
        json!({"sources": ["apps/admin/src", "apps/missing", "libs/**/*.controller.ts"]}),
    );
    check("selected-missing", &monorepo, json!({"sources": "apps/missing"}));
    check("selected-none", &monorepo, json!({"sources": []}));
    check("selected-not-typescript", &monorepo, json!({"sources": "package.json"}));

    // Configuration in a helper without NestJS's name in it, read through aliases; options a spread may set; a handler
    // an intermediate class overrides without a decorator; a regular expression after a control head; a malformed
    // import; a controller in TSX.
    let helpers = root("helpers");
    for (path, text) in HELPERS {
        write(&helpers, path, text);
    }
    check("helpers", &helpers, json!({}));

    // Configuration the source doesn't show: every route depending on it is unresolved, until an input says it.
    let computed = root("computed");
    for (path, text) in COMPUTED {
        write(&computed, path, text);
    }
    check("computed", &computed, json!({}));
    check("computed-input", &computed, json!({"globalPrefix": "api"}));
    write(
        &computed,
        "src/app.module.ts",
        "import { Module } from '@nestjs/common';\nimport { RouterModule } from '@nestjs/core';\n@Module({ imports: [RouterModule.register(routes)], controllers: [OrdersController] })\nexport class AppModule {}\n",
    );
    check("computed-modules", &computed, json!({"globalPrefix": "api"}));

    // A configuration call outside every application's directory, on an application passed to it, may configure any
    // of them.
    let outside = root("outside");
    for (path, text) in OUTSIDE {
        write(&outside, path, text);
    }
    check("outside", &outside, json!({}));

    let empty = root("empty");
    write(&empty, "README.md", "No application yet\n");
    write(&empty, "src/main.ts", "console.log('not yet')\n");
    check("absent", &empty, json!({}));
}

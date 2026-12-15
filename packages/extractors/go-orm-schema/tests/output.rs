//! go-orm-schema's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_go_orm_schema::collect;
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
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": inputs});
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

/// GORM models beside the shop's that exercise what it doesn't: a field encoded in one column by its tag's serializer
/// or type, an embedded struct, a `TableName()` in another file, a many-to-many join table, a pointer association, an
/// explicit foreign key and references, and a snapshot an excluded migration syncs.
const SETTINGS: &str = r#"package models

import "time"

// Audit is embedded in the models that keep who changed them.
type Audit struct {
	ChangedBy uint
	ChangedAt time.Time `gorm:"index"`
}

// StoreSettings keeps copies of a profile, encoded in single columns, so neither is an association.
type StoreSettings struct {
	ID       uint    `gorm:"primaryKey"`
	Contact  Profile `gorm:"serializer:json"`
	Fallback Profile `gorm:"type:json"`
	Audit
}

// Coupon is a discount, its table named in coupons.go.
type Coupon struct {
	Code      string `gorm:"primaryKey;size:32"`
	Percent   int    `gorm:"check:percent > 0"`
	Orders    []Order `gorm:"many2many:order_coupons"`
	IssuerID  *uint
	Issuer    *Customer `gorm:"foreignKey:IssuerID;references:ID"`
}
"#;

const COUPONS: &str = r#"package models

func (Coupon) TableName() string { return "discount_coupons" }
"#;

const REGISTER: &str = "package main\n\nimport (\n\t\"example.com/shop/models\"\n\t\"other.com/billing\"\n\t\"gorm.io/gorm\"\n)\n\nfunc settings(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.StoreSettings{}, &models.Coupon{}, &billing.Invoice{})\n}\n";

const MIGRATION: &str = "package migrations\n\nimport \"gorm.io/gorm\"\n\nfunc AddBio(tx *gorm.DB) error {\n\ttype Profile struct {\n\t\tID  uint `gorm:\"primaryKey\"`\n\t\tBio string\n\t}\n\treturn tx.AutoMigrate(&Profile{})\n}\n";

/// An xorm application that lists its models, with a mapper of its own and a migration that syncs a snapshot.
const LISTED: &str = "package main\n\nimport (\n\t\"xorm.io/xorm\"\n\t\"xorm.io/xorm/names\"\n)\n\ntype User struct {\n\tID     int64  `xorm:\"pk autoincr\"`\n\tTeamID int64  `xorm:\"index\"`\n\tName   string `xorm:\"varchar(64) notnull unique\"`\n}\n\ntype Team struct {\n\tID   int64 `xorm:\"pk autoincr\"`\n\tName string\n}\n\ntype userV2 struct {\n\tID   int64\n\tName string\n}\n\nfunc (userV2) TableName() string { return \"user\" }\n\nfunc RegisterModel(beans ...any) {}\n\nfunc init() { RegisterModel(new(User), new(Team)) }\n\nfunc engine(x *xorm.Engine) error {\n\tx.SetTableMapper(names.SameMapper{})\n\treturn x.Sync(new(userV2))\n}\n";

#[test]
fn go_orm_schema_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = |name: &str| {
        let root = scratch.path().join(name);
        fs::create_dir_all(&root).unwrap();
        root
    };

    for (name, fixture) in [("forge-v1", "forge/v1"), ("forge-v2", "forge/v2"), ("shop", "shop")] {
        let at = root(name);
        copy(&fixtures().join(fixture), &at);
        check(name, &at, json!({}));
    }
    let forge = scratch.path().join("forge-v2");
    check("forge-v2-declared-keys", &forge, json!({"inferForeignKeys": false}));
    check("forge-v2-models", &forge, json!({"paths": ["models"]}));
    check("forge-v2-invalid-infer", &forge, json!({"inferForeignKeys": "yes"}));
    check("forge-v2-paths-none", &forge, json!({"paths": []}));

    let shop = root("shop-mixed");
    copy(&fixtures().join("shop"), &shop);
    write(&shop, "models/settings.go", SETTINGS);
    write(&shop, "models/coupons.go", COUPONS);
    write(&shop, "cmd/server/settings.go", REGISTER);
    write(&shop, "migrations/0002_add_bio.go", MIGRATION);
    write(&shop, "vendor/gorm.io/gorm/model.go", "package gorm\n\ntype Model struct{}\n");
    write(
        &shop,
        "models/models_test.go",
        "package models\n\nfunc migrateTest(db *gorm.DB) { db.AutoMigrate(&Customer{}) }\n",
    );
    check("shop-mixed", &shop, json!({}));
    check("shop-mixed-excluded", &shop, json!({"exclude": "migrations"}));
    check(
        "shop-mixed-path",
        &shop,
        json!({"paths": "./models", "exclude": ["migrations", "cmd"]}),
    );

    let listed = root("listed");
    write(&listed, "main.go", LISTED);
    check("listed", &listed, json!({}));

    let empty = root("empty");
    write(&empty, "main.go", "package main\n\nfunc main() {}\n");
    check("absent", &empty, json!({}));
}

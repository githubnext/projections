//! `go-orm-schema` detects every Go source, so a candidate keeps only the files that register models with an ORM:
//! xorm's `RegisterModel`, `Sync` or `Sync2`, or GORM's `AutoMigrate`, called with a model (`new(T)` or `&T{}`).

use std::path::Path;

/// The extractor this filters for.
const EXTRACTOR: &str = "go-orm-schema";

/// The calls that register a model, each as it starts when a model is its first argument.
const REGISTRATIONS: [&str; 8] = [
    "RegisterModel(new(",
    "RegisterModel(&",
    "Sync(new(",
    "Sync2(new(",
    "Sync(&",
    "Sync2(&",
    "AutoMigrate(&",
    "AutoMigrate(new(",
];

/// The files of `matched` that register a model, when `extractor` is `go-orm-schema`; else `matched` unchanged.
pub(super) fn sources<'a>(extractor: &str, root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    if extractor != EXTRACTOR {
        return matched;
    }
    let project = crate::project::directory(root);
    matched
        .into_iter()
        .filter(|(_, file)| !file.ends_with("_test.go") && !file.split('/').any(|segment| segment == "vendor" || segment == "testdata"))
        .filter(|(_, file)| super::tetragon::read(&project.join(file)).is_some_and(|text| registers(&text)))
        .collect()
}

/// Whether Go `text` registers a model.
fn registers(text: &str) -> bool {
    let compact: String = text.chars().filter(|character| !character.is_whitespace()).collect();
    REGISTRATIONS.iter().any(|call| compact.contains(call))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_that_register_models_are_kept() {
        assert!(registers("func init() {\n\tdb.RegisterModel(new(ActionRunnerGroup))\n}"));
        assert!(registers("return db.AutoMigrate(\n\t&models.Customer{},\n)"));
        assert!(registers("x.Sync2(new(User), new(Repo))"));
        assert!(!registers("func RegisterModel(bean any) { tables = append(tables, bean) }"));
        assert!(!registers("package main\nfunc main() {}"));
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("models")).unwrap();
        std::fs::write(root.path().join("models/user.go"), "func init() { db.RegisterModel(new(User)) }").unwrap();
        std::fs::write(root.path().join("main.go"), "package main").unwrap();
        let files = ["models/user.go".to_owned(), "main.go".to_owned(), "models/user_test.go".to_owned()];
        let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/*.go", file)).collect();
        assert_eq!(sources(EXTRACTOR, root.path(), matched.clone()), [("**/*.go", &files[0])]);
        assert_eq!(sources("go-dependencies", root.path(), matched.clone()), matched);
    }
}

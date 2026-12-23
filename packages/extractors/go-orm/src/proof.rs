//! Which of the calls the reader found are made on an ORM. A `Sync`, `Sync2` or `AutoMigrate` call, or one that sets
//! xorm's mappers, counts only when what it's called on is provably a value of that ORM's package: a name declared with
//! one of its types (`x *xorm.Engine`, a struct field `db *gorm.DB`, a function returning one), a value obtained from
//! one (`gorm.Open(…)`, `x.NewSession()`, a name assigned either), or such a name an imported package of the
//! repository declares (`database.DB`). A `RegisterModel` call counts only when the package it names (its own, or the
//! one it's qualified by) declares that function and imports xorm, as a wrapper that keeps the list of xorm models
//! does. A call on anything else (a plain package function such as `localproxycfg.Sync`, or a value of a type the
//! reader can't tell) declares nothing.

use crate::model::{Module, package_directory};
use crate::read::{Call, File, Orm, REGISTRY, Step};
use std::collections::{BTreeMap, BTreeSet};

/// What one package (a directory) says about an ORM, across its files.
#[derive(Default)]
struct Package {
    /// The names of its values of an ORM's types, and the names assigned from them.
    values: BTreeMap<String, Orm>,
    /// The struct fields and methods of an ORM's types.
    fields: BTreeMap<String, Orm>,
    /// The ORMs its files import.
    orms: BTreeSet<Orm>,
    declares_registry: bool,
}

/// What an expression is, as far as an ORM goes.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    /// Something not provably an ORM's.
    Unknown,
    /// A value of an ORM's types, or obtained from one.
    Orm(Orm),
    /// An ORM's own package.
    OrmPackage(Orm),
    /// Another imported package, by its directory when it's the repository's.
    Package(Option<String>),
}

struct Packages<'a> {
    packages: BTreeMap<&'a str, Package>,
    modules: &'a [Module],
    directories: BTreeSet<&'a str>,
}

/// Keeps, in each file's `registrations`, `unnamed_registries` and `mappers`, what its calls made on an ORM name;
/// `modules` resolve the imports of the repository's packages.
pub fn prove(files: &mut [File], modules: &[Module]) {
    let kept: Vec<Vec<bool>> = {
        let packages = Packages::of(files, modules);
        files
            .iter()
            .map(|file| file.calls.iter().map(|call| packages.made_on_orm(file, call)).collect())
            .collect()
    };
    for (file, kept) in files.iter_mut().zip(kept) {
        file.registrations.clear();
        file.unnamed_registries.clear();
        file.mappers.clear();
        for (call, _) in file.calls.iter().zip(kept).filter(|(_, kept)| *kept) {
            if call.name == REGISTRY && call.models.is_empty() {
                file.unnamed_registries.push(call.line);
            }
            file.registrations.extend(call.models.iter().cloned());
            file.mappers.extend(call.mappers.iter().cloned());
        }
    }
}

impl<'a> Packages<'a> {
    fn of(files: &'a [File], modules: &'a [Module]) -> Self {
        let mut packages: BTreeMap<&str, Package> = BTreeMap::new();
        for file in files {
            let package = packages.entry(file.directory.as_str()).or_default();
            package
                .values
                .extend(file.orm_values.iter().map(|(name, orm)| (name.clone(), *orm)));
            package
                .fields
                .extend(file.orm_fields.iter().map(|(name, orm)| (name.clone(), *orm)));
            package.orms.extend(file.imports.values().filter_map(|path| Orm::of_import(path)));
            package.declares_registry |= file.declares_registry;
        }
        let mut found = Packages {
            packages,
            modules,
            directories: files.iter().map(|file| file.directory.as_str()).collect(),
        };
        // Code that imports no ORM has no value of one to follow.
        if found.packages.values().any(|package| !package.orms.is_empty()) {
            found.assign(files);
        }
        found
    }

    /// Adds the names assigned from an ORM's values to their packages' values, until no more are.
    fn assign(&mut self, files: &'a [File]) {
        loop {
            let mut assigned = Vec::new();
            for file in files {
                let known = &self.packages[file.directory.as_str()].values;
                for (name, steps) in file.assignments.iter().filter(|(name, _)| !known.contains_key(name)) {
                    if let Value::Orm(orm) = self.value(file, steps) {
                        assigned.push((file.directory.as_str(), name.clone(), orm));
                    }
                }
            }
            if assigned.is_empty() {
                return;
            }
            for (directory, name, orm) in assigned {
                self.packages.entry(directory).or_default().values.insert(name, orm);
            }
        }
    }

    fn package(&self, directory: &str) -> Option<&Package> {
        self.packages.get(directory)
    }

    /// Whether `call`, in `file`, is made on the ORM it belongs to.
    fn made_on_orm(&self, file: &File, call: &Call) -> bool {
        let Some(receiver) = &call.receiver else {
            return false;
        };
        if call.name == REGISTRY {
            let directory = match receiver.as_slice() {
                [] => Some(file.directory.clone()),
                [step] if !step.called => match self.first(file, step) {
                    Value::Package(directory) => directory,
                    _ => None,
                },
                _ => None,
            };
            return directory
                .and_then(|directory| self.package(&directory))
                .is_some_and(|package| package.declares_registry && package.orms.contains(&Orm::Xorm));
        }
        !receiver.is_empty() && self.value(file, receiver) == Value::Orm(call.orm)
    }

    /// What the expression `steps` in `file` is.
    fn value(&self, file: &File, steps: &[Step]) -> Value {
        let Some((first, rest)) = steps.split_first() else {
            return Value::Unknown;
        };
        rest.iter()
            .fold(self.first(file, first), |value, step| self.then(file, value, step))
    }

    /// What an expression's first name is: one of the file's own values, else an import, else one of its package's
    /// values.
    fn first(&self, file: &File, step: &Step) -> Value {
        if let Some(orm) = file.orm_values.get(&step.name) {
            return Value::Orm(*orm);
        }
        if let Some(path) = file.imports.get(&step.name) {
            return match Orm::of_import(path) {
                Some(orm) => Value::OrmPackage(orm),
                None => Value::Package(package_directory(path, self.modules, &self.directories)),
            };
        }
        self.package(&file.directory)
            .and_then(|package| package.values.get(&step.name))
            .map_or(Value::Unknown, |orm| Value::Orm(*orm))
    }

    /// What `step` after `value` is: a call of an ORM's package or value gives an ORM's value; a repository package's
    /// name is the value it declares; any other selector is an ORM's when the file's package, or one it imports,
    /// declares a struct field or method by that name of an ORM's type.
    fn then(&self, file: &File, value: Value, step: &Step) -> Value {
        match value {
            Value::OrmPackage(orm) if step.called => Value::Orm(orm),
            Value::OrmPackage(_) | Value::Package(None) => Value::Unknown,
            Value::Package(Some(directory)) => self
                .package(&directory)
                .and_then(|package| package.values.get(&step.name))
                .map_or(Value::Unknown, |orm| Value::Orm(*orm)),
            Value::Orm(orm) if step.called => Value::Orm(orm),
            Value::Orm(_) | Value::Unknown => self.field(file, &step.name),
        }
    }

    /// An ORM's struct field or method `name` declares, in `file`'s package or a repository package it imports.
    fn field(&self, file: &File, name: &str) -> Value {
        let imported = file
            .imports
            .values()
            .filter_map(|path| package_directory(path, self.modules, &self.directories));
        std::iter::once(file.directory.clone())
            .chain(imported)
            .find_map(|directory| self.package(&directory)?.fields.get(name).copied())
            .map_or(Value::Unknown, Value::Orm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;

    fn registered(sources: &[(&str, &str)]) -> Vec<String> {
        let mut files: Vec<File> = sources.iter().map(|(path, source)| read(path, source)).collect();
        prove(&mut files, &[]);
        files
            .iter()
            .flat_map(|file| &file.registrations)
            .map(|registration| registration.name.clone())
            .collect()
    }

    #[test]
    fn a_package_function_named_sync_registers_nothing() {
        // A plain function of another package, called with composite literals, as an ORM's Sync would be.
        let agent = r#"package agent

import (
	"example.com/app/lib"
	localproxycfg "example.com/app/proxycfg/local"
)

func (a *Agent) Start() {
	go localproxycfg.Sync(&lib.StopChannelContext{StopCh: a.shutdownCh}, localproxycfg.SyncConfig{Manager: a.proxyConfig})
}
"#;
        let local = "package local\n\nfunc Sync(ctx context.Context, cfg SyncConfig) {}\n\ntype SyncConfig struct {\n\tManager any\n}\n";
        assert_eq!(
            registered(&[("agent/agent.go", agent), ("proxycfg/local/sync.go", local)]),
            Vec::<String>::new()
        );
        // Nor does a method of a value that isn't the ORM's, in a package that imports it.
        let other = "package main\n\nimport \"xorm.io/xorm\"\n\nvar engine *xorm.Engine\n\nfunc run(c *Cache) { c.Sync(new(User)); Sync(new(User)); engine.Sync(new(Repo)) }\n";
        assert_eq!(registered(&[("main.go", other)]), ["Repo"]);
    }

    #[test]
    fn calls_on_the_orm_s_values_register_their_models() {
        let main = r#"package main

import (
	"example.com/app/database"
	"gorm.io/gorm"
	"xorm.io/xorm"
)

type Store struct {
	db *gorm.DB
}

func (s *Store) Migrate() { s.db.AutoMigrate(&Order{}) }

func main() {
	db, err := gorm.Open(dialector, &gorm.Config{})
	db.WithContext(ctx).AutoMigrate(&User{})
	database.DB.Migrator().AutoMigrate(&Post{})
	x, _ := xorm.NewEngine("sqlite3", "app.db")
	sess := x.NewSession()
	sess.Sync2(new(Repo))
	engine().Sync(new(Star))
	x.AutoMigrate(&Wrong{})
}

func engine() *xorm.Engine { return nil }
"#;
        let database = "package database\n\nimport \"gorm.io/gorm\"\n\nvar DB *gorm.DB\n";
        assert_eq!(
            registered(&[("main.go", main), ("database/database.go", database)]),
            ["Order", "User", "Post", "Repo", "Star"]
        );
    }

    #[test]
    fn register_model_counts_where_its_package_wraps_xorm() {
        let db = "package db\n\nimport \"xorm.io/xorm\"\n\nvar x *xorm.Engine\n\nfunc RegisterModel(bean any) {}\n";
        let user = "package user\n\nimport \"example.com/forge/models/db\"\n\nfunc init() { db.RegisterModel(new(User)) }\n";
        assert_eq!(registered(&[("models/db/engine.go", db), ("models/user/user.go", user)]), ["User"]);
        // A RegisterModel of a package that doesn't import xorm is someone else's.
        let plain = "package db\n\nfunc RegisterModel(bean any) {}\n";
        assert_eq!(
            registered(&[("models/db/engine.go", plain), ("models/user/user.go", user)]),
            Vec::<String>::new()
        );
    }
}

//! Which of the calls the reader found are made on an ORM. A `Sync`, `Sync2` or `AutoMigrate` call, or one that sets
//! xorm's mappers, counts only when what it's called on is provably a value of that ORM's package, followed step by
//! step from the name declared in the nearest block around the call, or its package: a name declared with one of the ORM's types
//! (`x *xorm.Engine`) or assigned from an expression that is one (`gorm.Open(…)`, `x.NewSession()`), a field or method
//! of the struct type a name is declared with (`s.db` for `s *Store`, whose `db` is a `*gorm.DB`), a struct that embeds
//! one of the ORM's types, or a value or function a repository package declares (`database.DB`). A `RegisterModel`
//! call counts only when the package it names (its own, or the one it's qualified by) declares that function and
//! imports xorm, as a wrapper that keeps the list of xorm models does. A call on anything else (a plain function of
//! another package such as `localproxycfg.Sync`, or a value whose type the source read doesn't declare) declares
//! nothing.

use crate::model::{Module, package_directory};
use crate::read::{Bound, Call, File, Orm, REGISTRY, Scope, Step, Type};
use std::collections::{BTreeMap, BTreeSet};

/// What an expression is, as far as an ORM goes.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    /// Something not provably an ORM's, nor a struct the source declares.
    Unknown,
    /// A value of an ORM's types, or obtained from one.
    Orm(Orm),
    /// An ORM's own package.
    OrmPackage(Orm),
    /// Another imported package, by its directory when it's the repository's.
    Package(Option<String>),
    /// A value of a named type: its package's directory and its name.
    Struct(String, String),
}

/// What one package (a directory) declares, across its files.
#[derive(Default)]
struct Package {
    /// Its package-level variables.
    values: BTreeMap<String, Value>,
    /// What its functions return, by name.
    functions: BTreeMap<String, Value>,
    /// What its methods return, by receiver type and name.
    methods: BTreeMap<(String, String), Value>,
    /// Its struct fields, by struct and name.
    fields: BTreeMap<(String, String), Value>,
    /// The ORM type each struct that embeds one embeds.
    embeds: BTreeMap<String, Orm>,
    /// The ORMs its files import.
    orms: BTreeSet<Orm>,
    declares_registry: bool,
}

struct Packages<'a> {
    packages: BTreeMap<&'a str, Package>,
    /// The values of the names bound in each block, by its file's index and its own.
    locals: BTreeMap<(usize, usize), BTreeMap<String, Value>>,
    /// Every name declared in a block, by its file's index and the block's, followed or not: it hides the same name
    /// outside the block.
    declared: BTreeSet<(usize, usize, String)>,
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
            .enumerate()
            .map(|(index, file)| file.calls.iter().map(|call| packages.made_on_orm(index, file, call)).collect())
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
        let mut found = Packages {
            packages: BTreeMap::new(),
            locals: BTreeMap::new(),
            declared: BTreeSet::new(),
            modules,
            directories: files.iter().map(|file| file.directory.as_str()).collect(),
        };
        for file in files {
            let package = found.packages.entry(file.directory.as_str()).or_default();
            package.orms.extend(file.imports.values().filter_map(|path| Orm::of_import(path)));
            package.declares_registry |= file.declares_registry;
        }
        // Code that imports no ORM has no value of one to follow.
        if found.packages.values().all(|package| package.orms.is_empty()) {
            return found;
        }
        for (index, file) in files.iter().enumerate() {
            found.declare(index, file);
        }
        found.assign(files);
        found
    }

    /// Adds what `file` declares with a type: its functions', methods' and struct fields' types, and its names.
    fn declare(&mut self, index: usize, file: &'a File) {
        let functions: Vec<_> = file
            .functions
            .iter()
            .map(|(name, declared)| (name.clone(), self.typed(declared, file)))
            .collect();
        let methods: Vec<_> = file
            .methods
            .iter()
            .map(|(key, declared)| (key.clone(), self.typed(declared, file)))
            .collect();
        let fields: Vec<_> = file
            .fields
            .iter()
            .map(|(key, declared)| (key.clone(), self.typed(declared, file)))
            .collect();
        let names: Vec<_> = file
            .bindings
            .iter()
            .filter_map(|binding| match &binding.bound {
                Bound::Typed(declared) => Some((binding.scope, binding.name.clone(), self.typed(declared, file))),
                Bound::Assigned(_) | Bound::Opaque => None,
            })
            .collect();
        for binding in &file.bindings {
            if let Some(block) = binding.scope {
                self.declared.insert((index, block, binding.name.clone()));
            }
        }
        let package = self.packages.entry(file.directory.as_str()).or_default();
        package.functions.extend(functions);
        package.methods.extend(methods);
        package.fields.extend(fields);
        package.embeds.extend(file.embeds.iter().map(|(name, orm)| (name.clone(), *orm)));
        for (scope, name, value) in names {
            self.bind(index, file, scope, name, value);
        }
    }

    /// What a value of the type `declared`, as `file` writes it, is.
    fn typed(&self, declared: &Type, file: &File) -> Value {
        match declared {
            Type::Orm(orm) => Value::Orm(*orm),
            Type::Named { path: None, name } => Value::Struct(file.directory.clone(), name.clone()),
            Type::Named { path: Some(path), name } => package_directory(path, self.modules, &self.directories)
                .map_or(Value::Unknown, |directory| Value::Struct(directory, name.clone())),
        }
    }

    fn bind(&mut self, index: usize, file: &'a File, scope: Scope, name: String, value: Value) {
        let names = match scope {
            Some(block) => self.locals.entry((index, block)).or_default(),
            None => &mut self.packages.entry(file.directory.as_str()).or_default().values,
        };
        names.entry(name).or_insert(value);
    }

    fn is_bound(&self, index: usize, file: &File, scope: Scope, name: &str) -> bool {
        match scope {
            Some(block) => self.locals.get(&(index, block)).is_some_and(|names| names.contains_key(name)),
            None => self
                .package(&file.directory)
                .is_some_and(|package| package.values.contains_key(name)),
        }
    }

    /// Binds the names assigned from expressions whose values are known, until no more are.
    fn assign(&mut self, files: &'a [File]) {
        loop {
            let mut assigned = Vec::new();
            for (index, file) in files.iter().enumerate() {
                for binding in file
                    .bindings
                    .iter()
                    .filter(|binding| !self.is_bound(index, file, binding.scope, &binding.name))
                {
                    let Bound::Assigned(steps) = &binding.bound else {
                        continue;
                    };
                    let value = self.value(index, file, binding.scope, steps);
                    if value != Value::Unknown {
                        assigned.push((index, file, binding.scope, binding.name.clone(), value));
                    }
                }
            }
            if assigned.is_empty() {
                return;
            }
            for (index, file, scope, name, value) in assigned {
                self.bind(index, file, scope, name, value);
            }
        }
    }

    fn package(&self, directory: &str) -> Option<&Package> {
        self.packages.get(directory)
    }

    /// Whether `call`, in the file `file` at `index`, is made on the ORM it belongs to.
    fn made_on_orm(&self, index: usize, file: &File, call: &Call) -> bool {
        let Some(receiver) = &call.receiver else {
            return false;
        };
        if call.name == REGISTRY {
            let directory = match receiver.as_slice() {
                [] => Some(file.directory.clone()),
                [step] if !step.called => match self.first(index, file, call.scope, step) {
                    Value::Package(directory) => directory,
                    _ => None,
                },
                _ => None,
            };
            return directory
                .and_then(|directory| self.package(&directory))
                .is_some_and(|package| package.declares_registry && package.orms.contains(&Orm::Xorm));
        }
        match self.value(index, file, call.scope, receiver) {
            Value::Orm(orm) => orm == call.orm,
            Value::Struct(directory, name) => self
                .package(&directory)
                .is_some_and(|package| package.embeds.get(&name) == Some(&call.orm)),
            _ => false,
        }
    }

    /// What the expression `steps`, in `scope` of the file `file` at `index`, is.
    fn value(&self, index: usize, file: &File, scope: Scope, steps: &[Step]) -> Value {
        let Some((first, rest)) = steps.split_first() else {
            return Value::Unknown;
        };
        rest.iter()
            .fold(self.first(index, file, scope, first), |value, step| self.then(value, step))
    }

    /// What an expression's first name is: the name declared in the nearest block around it, else an import, else
    /// its package's variable or function.
    fn first(&self, index: usize, file: &File, scope: Scope, step: &Step) -> Value {
        if let Some(local) = self.local(index, file, scope, &step.name) {
            return if step.called { Value::Unknown } else { local };
        }
        if let Some(path) = file.imports.get(&step.name) {
            return match Orm::of_import(path) {
                Some(orm) => Value::OrmPackage(orm),
                None => Value::Package(package_directory(path, self.modules, &self.directories)),
            };
        }
        self.package(&file.directory).map_or(Value::Unknown, |package| package.member(step))
    }

    /// The value of `name` as the nearest block from `scope` that declares it binds it (unknown when it can't be
    /// followed), or `None` when no block declares it.
    fn local(&self, index: usize, file: &File, scope: Scope, name: &str) -> Option<Value> {
        let mut block = scope;
        while let Some(current) = block {
            if let Some(value) = self.locals.get(&(index, current)).and_then(|names| names.get(name)) {
                return Some(value.clone());
            }
            if self.declared.contains(&(index, current, name.to_owned())) {
                return Some(Value::Unknown);
            }
            block = file.blocks.get(current).copied().flatten();
        }
        None
    }

    /// What `step` after `value` is: a call of an ORM's package, or a method of its value, gives an ORM's value; a
    /// repository package's name is the variable or function it declares; a struct's, its field or method (an embedded
    /// ORM type's methods being its own).
    fn then(&self, value: Value, step: &Step) -> Value {
        match value {
            Value::OrmPackage(orm) | Value::Orm(orm) if step.called => Value::Orm(orm),
            Value::Package(Some(directory)) => self.package(&directory).map_or(Value::Unknown, |package| package.member(step)),
            Value::Struct(directory, name) => self
                .package(&directory)
                .map_or(Value::Unknown, |package| package.struct_member(&name, step)),
            _ => Value::Unknown,
        }
    }
}

impl Package {
    /// The package-level variable, or the result of the function, `step` names.
    fn member(&self, step: &Step) -> Value {
        let names = if step.called { &self.functions } else { &self.values };
        names.get(&step.name).cloned().unwrap_or(Value::Unknown)
    }

    /// The field, or the result of the method, `step` names on a value of the struct `name`.
    fn struct_member(&self, name: &str, step: &Step) -> Value {
        let key = (name.to_owned(), step.name.clone());
        if !step.called {
            return self.fields.get(&key).cloned().unwrap_or(Value::Unknown);
        }
        match (self.methods.get(&key), self.embeds.get(name)) {
            (Some(value), _) => value.clone(),
            (None, Some(orm)) => Value::Orm(*orm),
            (None, None) => Value::Unknown,
        }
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
    fn a_receiver_s_own_type_and_function_decide() {
        // A field named as the ORM's field of another struct is the type its own struct declares.
        let worker = r#"package main

import "gorm.io/gorm"

type Store struct {
	db *gorm.DB
}

type Worker struct {
	db *Cache
}

type Cache struct{}

func (w *Worker) Run() { w.db.AutoMigrate(&Config{}) }

func (s *Store) Migrate() { s.db.AutoMigrate(&User{}) }
"#;
        assert_eq!(registered(&[("main.go", worker)]), ["User"]);
        // A parameter is its own function's: another function's of the same name is another value.
        let scoped = r#"package main

import "gorm.io/gorm"

func migrate(db *gorm.DB) { db.AutoMigrate(&User{}) }

func run(db *Cache) { db.AutoMigrate(&Config{}) }
"#;
        assert_eq!(registered(&[("main.go", scoped)]), ["User"]);
    }

    #[test]
    fn a_declaration_hides_the_same_name_outside_its_block() {
        let main = r#"package main

import "xorm.io/xorm"

var engine *xorm.Engine

func run(x *xorm.Engine) {
	{
		x := &Cache{}
		x.Sync(new(Config))
	}
	x.Sync(new(User))
}

func other() {
	engine := new(Cache)
	engine.Sync(new(Setting))
}

func sync() { engine.Sync(new(Repo)) }
"#;
        assert_eq!(registered(&[("main.go", main)]), ["User", "Repo"]);
    }

    #[test]
    fn a_function_literal_s_parameters_are_its_own() {
        let main = r#"package main

import "gorm.io/gorm"

func migrate(db *gorm.DB) error {
	return db.Transaction(func(tx *gorm.DB) error { return tx.AutoMigrate(&User{}) })
}
"#;
        assert_eq!(registered(&[("main.go", main)]), ["User"]);
    }

    #[test]
    fn named_results_literals_and_embedded_orm_types() {
        let main = r#"package main

import "gorm.io/gorm"

type Store struct {
	*gorm.DB
}

func open() (db *gorm.DB, err error) { return nil, nil }

func main() {
	conn, err := open()
	conn.AutoMigrate(&User{})
	store := &Store{DB: conn}
	store.AutoMigrate(&Order{})
	store.DB.AutoMigrate(&Post{})
}
"#;
        assert_eq!(registered(&[("main.go", main)]), ["User", "Order", "Post"]);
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

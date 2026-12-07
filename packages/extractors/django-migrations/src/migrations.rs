//! An app's committed migrations, and the order Django applies them in to a
//! new database: each after its dependencies (and before the migrations its
//! `run_before` names), with a squashed migration in place of those it
//! replaces.

use crate::python::{Call, Expr, Module, parse};
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};

/// A Django app with migrations: its label and the directory its `migrations/` package is in.
#[derive(Clone, Debug)]
pub struct App {
    pub label: String,
    pub directory: String,
}

impl App {
    /// The app's Python package, as its directory names it.
    pub fn package(&self) -> String {
        self.directory.replace('/', ".")
    }
}

/// A migration another names: `(app, name)`, or the app's first or latest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dependency {
    Migration(String, String),
    First(String),
    Latest(String),
}

#[derive(Debug)]
pub struct Migration {
    pub app: String,
    pub name: String,
    pub path: String,
    pub line: usize,
    pub dependencies: Vec<Dependency>,
    pub replaces: Vec<(String, String)>,
    pub run_before: Vec<(String, String)>,
    /// The operations, with every name resolved through the module's imports.
    pub operations: Vec<Expr>,
}

/// Every name in `expr` as the dotted path the module's imports give it, so
/// an expression means the same once it leaves its module.
pub fn resolve(expr: &Expr, module: &Module) -> Expr {
    let all = |items: &[Expr]| items.iter().map(|item| resolve(item, module)).collect();
    match expr {
        Expr::Name(_) | Expr::Attribute(..) => match module.dotted(expr) {
            Some(path) => Expr::Name(path),
            None => match expr {
                Expr::Attribute(base, name) => Expr::Attribute(Box::new(resolve(base, module)), name.clone()),
                _ => expr.clone(),
            },
        },
        Expr::Call(call) => Expr::Call(Call {
            function: Box::new(resolve(&call.function, module)),
            args: all(&call.args),
            kwargs: call
                .kwargs
                .iter()
                .map(|(key, value)| (key.clone(), resolve(value, module)))
                .collect(),
            line: call.line,
        }),
        Expr::List(items) => Expr::List(all(items)),
        Expr::Tuple(items) => Expr::Tuple(all(items)),
        Expr::Set(items) => Expr::Set(all(items)),
        Expr::Dict(pairs) => Expr::Dict(
            pairs
                .iter()
                .map(|(key, value)| (resolve(key, module), resolve(value, module)))
                .collect(),
        ),
        _ => expr.clone(),
    }
}

/// The setting a resolved expression reads (`settings.AUTH_USER_MODEL`), if it reads one.
pub fn setting(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Name(path) => path.strip_prefix("django.conf.settings."),
        _ => None,
    }
}

/// The dotted path of a resolved name.
pub fn path(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Name(path) => Some(path),
        _ => None,
    }
}

/// Reads the migration `name` of `app` from `source`, at `path`. A module
/// without a `Migration` class isn't a migration: `None`.
pub fn read(app: &App, name: &str, path: &str, source: &str, swappable: &dyn Fn(&str) -> Option<String>) -> Result<Option<Migration>> {
    let module = parse(source, path, &format!("{}.migrations", app.package()))?;
    let Some(class) = module.classes.iter().find(|class| class.name == "Migration") else {
        return Ok(None);
    };
    let pairs = |key: &str| -> Result<Vec<(String, String)>> {
        let Some(value) = class.get(key) else {
            return Ok(Vec::new());
        };
        let Some(items) = value.items() else {
            bail!("{path}:{}: {key} must be a list of (app, migration) pairs", class.line);
        };
        items
            .iter()
            .map(|item| match item.items() {
                Some([Expr::Str(app), Expr::Str(name)]) => Ok((app.clone(), name.clone())),
                _ => bail!("{path}:{}: {key} must be a list of (app, migration) pairs", class.line),
            })
            .collect()
    };
    let mut dependencies = Vec::new();
    for item in class.get("dependencies").and_then(Expr::items).unwrap_or_default() {
        let item = resolve(item, &module);
        let dependency = match &item {
            Expr::Tuple(items) | Expr::List(items) => match items.as_slice() {
                [Expr::Str(app), Expr::Str(name)] => match name.as_str() {
                    "__first__" => Dependency::First(app.clone()),
                    "__latest__" => Dependency::Latest(app.clone()),
                    _ => Dependency::Migration(app.clone(), name.clone()),
                },
                _ => bail!("{path}:{}: a dependency must be an (app, migration) pair", class.line),
            },
            // `migrations.swappable_dependency(settings.AUTH_USER_MODEL)`: the first migration of the model's app.
            Expr::Call(call) if path_of(&call.function).is_some_and(|f| f.ends_with("swappable_dependency")) => {
                let model = match call.args.first() {
                    Some(Expr::Str(label)) => Some(label.clone()),
                    Some(other) => setting(other).and_then(swappable),
                    None => None,
                };
                match model.as_deref().and_then(|label| label.split_once('.')) {
                    Some((app, _)) => Dependency::First(app.to_owned()),
                    None => continue,
                }
            }
            _ => bail!("{path}:{}: a dependency must be an (app, migration) pair", class.line),
        };
        dependencies.push(dependency);
    }
    let operations = match class.get("operations") {
        None => Vec::new(),
        Some(value) => match value.items() {
            Some(items) => items.iter().map(|item| resolve(item, &module)).collect(),
            None => bail!("{path}:{}: operations must be a list", class.line),
        },
    };
    Ok(Some(Migration {
        app: app.label.clone(),
        name: name.to_owned(),
        path: path.to_owned(),
        line: class.line,
        dependencies,
        replaces: pairs("replaces")?,
        run_before: pairs("run_before")?,
        operations,
    }))
}

fn path_of(expr: &Expr) -> Option<&str> {
    path(expr)
}

/// The migrations in the order they apply to a new database, and what was
/// passed over (a dependency on a migration the app doesn't have). Each
/// squashed migration stands in for those it replaces. Fails on a cycle.
pub fn order(migrations: Vec<Migration>, notes: &mut Vec<String>) -> Result<Vec<Migration>> {
    let key = |m: &Migration| (m.app.clone(), m.name.clone());
    let mut by_key: BTreeMap<(String, String), Migration> = BTreeMap::new();
    for migration in migrations {
        by_key.insert(key(&migration), migration);
    }
    // A squashed migration replaces its migrations, which may themselves be squashed.
    let mut replaced: BTreeMap<(String, String), (String, String)> = BTreeMap::new();
    for (squash, migration) in &by_key {
        for target in &migration.replaces {
            replaced.insert(target.clone(), squash.clone());
        }
    }
    let replacement = |target: &(String, String)| -> (String, String) {
        let mut current = target.clone();
        let mut seen = BTreeSet::new();
        while let Some(next) = replaced.get(&current) {
            if !seen.insert(current.clone()) {
                break;
            }
            current = next.clone();
        }
        current
    };
    // A new database applies the squashed migration (which is read, as it declares what it replaces), not those.
    by_key.retain(|k, _| !replaced.contains_key(k));
    let apps: BTreeSet<String> = by_key.keys().map(|(app, _)| app.clone()).collect();
    // Edges from each migration to those it depends on, within the apps read.
    let mut depends: BTreeMap<(String, String), BTreeSet<(String, String)>> = by_key.keys().map(|k| (k.clone(), BTreeSet::new())).collect();
    let mut direct: Vec<((String, String), Dependency)> = Vec::new();
    for (k, migration) in &by_key {
        for dependency in &migration.dependencies {
            direct.push((k.clone(), dependency.clone()));
        }
        for target in &migration.run_before {
            let target = replacement(target);
            if by_key.contains_key(&target) && target != *k {
                depends.get_mut(&target).expect("listed").insert(k.clone());
            }
        }
    }
    // An app's first migrations are those with no dependency in the app; its latest, those nothing in it depends on.
    let in_app = |app: &str, depends: &BTreeMap<(String, String), BTreeSet<(String, String)>>| {
        let own: Vec<&(String, String)> = by_key.keys().filter(|(a, _)| a == app).collect();
        let roots: Vec<(String, String)> = own
            .iter()
            .filter(|k| depends[**k].iter().all(|(a, _)| a != app))
            .map(|k| (*k).clone())
            .collect();
        let leaves: Vec<(String, String)> = own
            .iter()
            .filter(|k| !own.iter().any(|other| depends[*other].contains(**k)))
            .map(|k| (*k).clone())
            .collect();
        (roots, leaves)
    };
    // Dependencies on named migrations first, so `__first__` and `__latest__` see the app's own order.
    direct.sort_by_key(|(_, dependency)| !matches!(dependency, Dependency::Migration(..)));
    let mut pending = Vec::new();
    for (k, dependency) in direct {
        match dependency {
            Dependency::Migration(app, name) => {
                let target = replacement(&(app.clone(), name.clone()));
                if by_key.contains_key(&target) {
                    if target != k {
                        depends.get_mut(&k).expect("listed").insert(target);
                    }
                } else if apps.contains(&app) {
                    notes.push(format!("{} depends on {app}.{name}, which the app doesn't have", by_key[&k].path));
                }
            }
            other => pending.push((k, other)),
        }
    }
    for (k, dependency) in pending {
        let (app, first) = match &dependency {
            Dependency::First(app) => (app, true),
            Dependency::Latest(app) => (app, false),
            Dependency::Migration(..) => unreachable!(),
        };
        if !apps.contains(app) || *app == k.0 {
            continue;
        }
        let (roots, leaves) = in_app(app, &depends);
        // As Django's loader, the app's first root or leaf.
        let targets = if first { roots } else { leaves };
        for target in targets.into_iter().take(1) {
            depends.get_mut(&k).expect("listed").insert(target);
        }
    }
    // Kahn's algorithm, taking the first ready migration by app and name.
    let mut remaining = depends;
    let mut ordered = Vec::new();
    while !remaining.is_empty() {
        let Some(next) = remaining.iter().find(|(_, needs)| needs.is_empty()).map(|(k, _)| k.clone()) else {
            let cycle: Vec<String> = remaining.keys().map(|(app, name)| format!("{app}.{name}")).collect();
            bail!("The migrations' dependencies form a cycle among {}", cycle.join(", "));
        };
        remaining.remove(&next);
        for needs in remaining.values_mut() {
            needs.remove(&next);
        }
        ordered.push(by_key.remove(&next).expect("listed"));
    }
    Ok(ordered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migration(app: &str, name: &str, dependencies: &[Dependency], replaces: &[(&str, &str)]) -> Migration {
        Migration {
            app: app.into(),
            name: name.into(),
            path: format!("{app}/migrations/{name}.py"),
            line: 1,
            dependencies: dependencies.to_vec(),
            replaces: replaces.iter().map(|(a, n)| ((*a).into(), (*n).into())).collect(),
            run_before: vec![],
            operations: vec![],
        }
    }

    fn on(app: &str, name: &str) -> Dependency {
        Dependency::Migration(app.into(), name.into())
    }

    fn names(ordered: &[Migration]) -> Vec<String> {
        ordered.iter().map(|m| format!("{}.{}", m.app, m.name)).collect()
    }

    #[test]
    fn follows_dependencies_across_apps_and_first_and_latest() {
        let mut notes = vec![];
        let ordered = order(
            vec![
                migration(
                    "orders",
                    "0001_initial",
                    &[Dependency::First("shop".into()), on("auth", "0012_x")],
                    &[],
                ),
                migration(
                    "orders",
                    "0002_more",
                    &[on("orders", "0001_initial"), Dependency::Latest("shop".into())],
                    &[],
                ),
                migration("shop", "0001_initial", &[], &[]),
                migration("shop", "0002_price", &[on("shop", "0001_initial")], &[]),
                migration("shop", "0003_gone", &[on("shop", "0002_price"), on("shop", "0009_missing")], &[]),
            ],
            &mut notes,
        )
        .unwrap();
        assert_eq!(
            names(&ordered),
            [
                "shop.0001_initial",
                "orders.0001_initial",
                "shop.0002_price",
                "shop.0003_gone",
                "orders.0002_more"
            ]
        );
        assert_eq!(
            notes,
            ["shop/migrations/0003_gone.py depends on shop.0009_missing, which the app doesn't have"]
        );
    }

    #[test]
    fn a_squashed_migration_stands_in_for_those_it_replaces() {
        let ordered = order(
            vec![
                migration("shop", "0001_initial", &[], &[]),
                migration("shop", "0002_price", &[on("shop", "0001_initial")], &[]),
                migration(
                    "shop",
                    "0001_squashed_0002_price",
                    &[],
                    &[("shop", "0001_initial"), ("shop", "0002_price")],
                ),
                migration("shop", "0003_sku", &[on("shop", "0002_price")], &[]),
                migration("orders", "0001_initial", &[on("shop", "0001_initial")], &[]),
            ],
            &mut vec![],
        )
        .unwrap();
        assert_eq!(
            names(&ordered),
            ["shop.0001_squashed_0002_price", "orders.0001_initial", "shop.0003_sku"]
        );
    }

    #[test]
    fn a_cycle_fails_naming_its_migrations() {
        let error = order(
            vec![
                migration("a", "0001", &[on("b", "0001")], &[]),
                migration("b", "0001", &[on("a", "0001")], &[]),
            ],
            &mut vec![],
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "The migrations' dependencies form a cycle among a.0001, b.0001");
    }
}

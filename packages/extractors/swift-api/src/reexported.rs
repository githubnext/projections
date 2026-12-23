//! Re-exported modules from outside the package. A module's symbol graph holds every declaration of the modules it
//! re-exports (`@_exported import`), under its own name: on Linux, `@_exported import FoundationNetworking` makes
//! `URLSession` one of the module's own symbols. The package's own declarations are those of its modules, the graphs'
//! modules, and those the compiler located in the project's files (its extensions of another module's types); a module
//! of the package that another re-exports stays folded in, as its clients see it. Everything else is left out of the
//! graphs, and each module from outside the package it re-exports is a single `re-export` declaration, as other
//! languages' re-exports of another package are.

use projections_extractor_sdk::relationship;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The module a Swift precise identifier (USR) is mangled in: its first context, `FoundationNetworking` in
/// `s:20FoundationNetworking10URLSessionC`. That is the module that declares a type or a top-level declaration, and the
/// module of the type a member belongs to. `None` for a C or Objective-C declaration's identifier, or a Swift standard
/// library one, which no package declares.
pub fn mangled_module(usr: &str) -> Option<&str> {
    let mangled = usr.strip_prefix("s:")?;
    let digits = mangled.bytes().take_while(u8::is_ascii_digit).count();
    // A leading `0` is an identifier with word substitutions or in Punycode, which a module's name never is.
    if digits == 0 || mangled.starts_with('0') {
        return None;
    }
    let length: usize = mangled[..digits].parse().ok()?;
    mangled.get(digits..digits + length)
}

/// Leaves out of each graph the symbols declared outside the package, and returns the modules each graph's module
/// re-exports from outside it, named by their declarations' identifiers ([`mangled_module`]).
///
/// A symbol is the package's when the module its identifier names is one of the graphs' modules, which are the
/// package's (`swift package dump-symbol-graph` writes no graphs for its dependencies), or when `located` accepts its
/// location's URI: it is in the package's own files, as its extensions of another module's types are. The members and
/// conformances the package adds to a type left out move to an extension block of that type, as the compiler writes
/// them when it doesn't re-export the type's module, so they are the same declarations either way. A conformance it
/// adds to a protocol outside the package can't be told from the type's own, so it is left out with the type.
pub fn leave_out_reexported(graphs: &mut [Value], located: impl Fn(&str) -> bool) -> BTreeMap<String, BTreeSet<String>> {
    let package: BTreeSet<String> = graphs
        .iter()
        .filter_map(|graph| graph["module"]["name"].as_str().map(str::to_owned))
        .collect();
    let mut reexported: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for graph in graphs {
        let module = graph["module"]["name"].as_str().unwrap_or_default().to_owned();
        let modules = separate(graph, &package, &located);
        if !modules.is_empty() {
            reexported.entry(module).or_default().extend(modules);
        }
    }
    reexported
}

/// Whether a symbol is the package's: by its identifier's module, else by where the compiler located it.
fn own(symbol: &Value, package: &BTreeSet<String>, located: &impl Fn(&str) -> bool) -> bool {
    let usr = symbol["identifier"]["precise"].as_str().unwrap_or_default();
    mangled_module(usr).is_some_and(|module| package.contains(module)) || symbol["location"]["uri"].as_str().is_some_and(located)
}

/// [`leave_out_reexported`] for one graph: the modules from outside the package it re-exports.
fn separate(graph: &mut Value, package: &BTreeSet<String>, located: &impl Fn(&str) -> bool) -> BTreeSet<String> {
    let symbols = graph["symbols"].as_array().cloned().unwrap_or_default();
    let (owned, foreign): (Vec<Value>, Vec<Value>) = symbols.into_iter().partition(|symbol| own(symbol, package, located));
    if foreign.is_empty() {
        return BTreeSet::new();
    }
    let foreign: BTreeMap<String, Value> = foreign
        .into_iter()
        .filter_map(|symbol| Some((symbol["identifier"]["precise"].as_str()?.to_owned(), symbol)))
        .collect();
    let modules: BTreeSet<String> = foreign
        .iter()
        .filter(|(_, symbol)| top_level(symbol))
        .filter_map(|(usr, _)| mangled_module(usr).map(str::to_owned))
        .collect();
    let owned_by_usr: BTreeMap<&str, &Value> = owned
        .iter()
        .filter_map(|symbol| Some((symbol["identifier"]["precise"].as_str()?, symbol)))
        .collect();
    let in_package = |usr: &str| owned_by_usr.contains_key(usr) || mangled_module(usr).is_some_and(|module| package.contains(module));
    let mut blocks = Blocks::default();
    let mut relationships = Vec::new();
    for relationship in graph["relationships"].as_array().into_iter().flatten() {
        let (Some(source), Some(target)) = (relationship["source"].as_str(), relationship["target"].as_str()) else {
            continue;
        };
        let kind = relationship["kind"].as_str().unwrap_or_default();
        match (foreign.get(source), foreign.get(target)) {
            // A conformance the package adds to a type left out: its extension block's.
            (Some(extended), None) if kind == "conformsTo" && in_package(target) => {
                let Some(block) = blocks.of(extended, None) else {
                    continue;
                };
                let mut moved = relationship.clone();
                moved["source"] = json!(block);
                relationships.push(moved);
            }
            (Some(_), _) => {}
            // A member the package adds to a type left out: a member of its extension block.
            (None, Some(extended)) if kind == "memberOf" => {
                let module = owned_by_usr
                    .get(source)
                    .and_then(|member| member["swiftExtension"]["extendedModule"].as_str());
                let Some(block) = blocks.of(extended, module) else {
                    continue;
                };
                let mut moved = relationship.clone();
                moved["target"] = json!(block);
                relationships.push(moved);
            }
            (None, Some(extended)) => {
                let mut kept = relationship.clone();
                if kept.get("targetFallback").is_none()
                    && let Some(name) = qualified(extended, None)
                {
                    kept["targetFallback"] = json!(name);
                }
                relationships.push(kept);
            }
            (None, None) => relationships.push(relationship.clone()),
        }
    }
    let (symbols, extensions) = blocks.finish();
    relationships.extend(extensions);
    graph["symbols"] = json!(owned.into_iter().chain(symbols).collect::<Vec<_>>());
    graph["relationships"] = json!(relationships);
    modules
}

/// Whether a symbol left out is a declaration of its module's own at the top level, not a member or an extension of
/// another's type, so its identifier names the module that declares it.
fn top_level(symbol: &Value) -> bool {
    symbol["pathComponents"].as_array().is_some_and(|path| path.len() == 1)
        && symbol["kind"]["identifier"] != "swift.extension"
        && symbol.get("swiftExtension").is_none()
}

/// A symbol's module and path, `FoundationNetworking.URLSession`: `module`, else the module its identifier names.
fn qualified(symbol: &Value, module: Option<&str>) -> Option<String> {
    let usr = symbol["identifier"]["precise"].as_str()?;
    let module = module.or_else(|| mangled_module(usr))?;
    let path: Vec<&str> = symbol["pathComponents"].as_array()?.iter().filter_map(Value::as_str).collect();
    Some(format!("{module}.{}", path.join(".")))
}

/// The extension blocks of the types left out that the package extends, one per type, by the type's identifier.
#[derive(Default)]
struct Blocks {
    blocks: BTreeMap<String, (Value, Value)>,
}

impl Blocks {
    /// The identifier of `extended`'s extension block, made the first time: in `module`, else the module its identifier
    /// names. `None` when neither names one.
    fn of(&mut self, extended: &Value, module: Option<&str>) -> Option<String> {
        let usr = extended["identifier"]["precise"].as_str()?;
        if let Some((block, _)) = self.blocks.get(usr) {
            return block["identifier"]["precise"].as_str().map(str::to_owned);
        }
        let name = qualified(extended, module)?;
        let module = name.split_once('.').map(|(module, _)| module.to_owned())?;
        let id = format!("s:e:{usr}");
        let mut block = json!({
            "kind": {"identifier": "swift.extension", "displayName": "Extension"},
            "identifier": {"precise": id, "interfaceLanguage": "swift"},
            "pathComponents": extended["pathComponents"],
            "names": {"title": extended["names"]["title"]},
            "swiftExtension": {"extendedModule": module, "typeKind": extended["kind"]["identifier"]},
            "accessLevel": "public",
        });
        if let Some(generics) = extended.get("swiftGenerics") {
            block["swiftGenerics"] = generics.clone();
        }
        let mut extension = relationship("extensionTo", &id, usr);
        extension["targetFallback"] = json!(name);
        self.blocks.insert(usr.to_owned(), (block, extension));
        Some(id)
    }

    /// The blocks' symbols and their `extensionTo` relationships.
    fn finish(self) -> (Vec<Value>, Vec<Value>) {
        self.blocks.into_values().unzip()
    }
}

//! Re-exported modules from outside the package. A module's symbol graph holds every declaration of the modules it
//! re-exports (`@_exported import`), under its own name: on Linux, `@_exported import FoundationNetworking` makes
//! `URLSession` one of the module's own symbols. The package's own declarations are those its modules declare, which a
//! symbol's precise identifier (USR) names ([`declaring_module`]), and, where the identifier doesn't say, those the
//! compiler located in the project's files or that are members of the package's own; a module of the package that
//! another re-exports stays folded in, as its clients see it. Everything else is left out of the graphs, and each module
//! from outside the package that a module re-exports is a single `re-export` declaration, as other languages'
//! re-exports of another package are.

use projections_extractor_sdk::relationship;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

use crate::mangled::{context, declared_in, declaring_module};

/// The relationships whose source is a member of their target.
const MEMBERSHIP: [&str; 3] = ["memberOf", "requirementOf", "optionalRequirementOf"];

/// Leaves out of each graph the symbols declared outside the `package`'s modules, and returns the modules each graph's
/// module re-exports from outside it, by the identifiers of what it leaves out ([`declaring_module`]).
///
/// A symbol is the package's when the module that declares it is one of the package's; when its identifier doesn't
/// say, when `located` accepts its location's URI (it is in the package's own files); and when it is a member of one
/// of the package's, as a type's implicit initializer is, unless its identifier names another module. The members and conformances the package adds to a type left
/// out move to an extension block of that type, as the compiler writes them when it doesn't re-export the type's
/// module, so they are the same declarations either way; a default implementation of a requirement left out is a
/// declaration of its own. A conformance the package adds to a protocol outside it can't be told from the type's own,
/// so it is left out with the type.
pub fn leave_out_reexported(
    graphs: &mut [Value],
    package: &BTreeSet<String>,
    located: impl Fn(&str) -> bool,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut reexported: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for graph in graphs {
        let module = graph["module"]["name"].as_str().unwrap_or_default().to_owned();
        let modules = separate(graph, package, &located);
        if !modules.is_empty() {
            reexported.entry(module).or_default().extend(modules);
        }
    }
    reexported
}

/// The precise identifiers of a graph's symbols that are the package's ([`leave_out_reexported`]).
fn owned(graph: &Value, package: &BTreeSet<String>, located: &impl Fn(&str) -> bool) -> BTreeSet<String> {
    let symbols = graph["symbols"].as_array().into_iter().flatten();
    let mut owned = BTreeSet::new();
    // Those whose identifiers name a module outside the package: never the package's, whatever they are members of.
    let mut outside = BTreeSet::new();
    for symbol in symbols {
        let Some(usr) = symbol["identifier"]["precise"].as_str() else {
            continue;
        };
        match declaring_module(symbol) {
            Some(module) if package.contains(&module) => {
                owned.insert(usr.to_owned());
            }
            Some(_) => {
                outside.insert(usr);
            }
            None if symbol["location"]["uri"].as_str().is_some_and(located) => {
                owned.insert(usr.to_owned());
            }
            None => {}
        }
    }
    let memberships: Vec<(&str, &str)> = graph["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|relationship| relationship["kind"].as_str().is_some_and(|kind| MEMBERSHIP.contains(&kind)))
        .filter_map(|relationship| Some((relationship["source"].as_str()?, relationship["target"].as_str()?)))
        .collect();
    loop {
        let members: Vec<&str> = memberships
            .iter()
            .filter(|(member, parent)| owned.contains(*parent) && !owned.contains(*member) && !outside.contains(member))
            .map(|(member, _)| *member)
            .collect();
        if members.is_empty() {
            return owned;
        }
        owned.extend(members.into_iter().map(str::to_owned));
    }
}

/// [`leave_out_reexported`] for one graph: the modules from outside the package it re-exports.
fn separate(graph: &mut Value, package: &BTreeSet<String>, located: &impl Fn(&str) -> bool) -> BTreeSet<String> {
    let own = owned(graph, package, located);
    let symbols = graph["symbols"].as_array().cloned().unwrap_or_default();
    let (kept, foreign): (Vec<Value>, Vec<Value>) = symbols
        .into_iter()
        .partition(|symbol| symbol["identifier"]["precise"].as_str().is_some_and(|usr| own.contains(usr)));
    if foreign.is_empty() {
        return BTreeSet::new();
    }
    let foreign: BTreeMap<String, Value> = foreign
        .into_iter()
        .filter_map(|symbol| Some((symbol["identifier"]["precise"].as_str()?.to_owned(), symbol)))
        .collect();
    let modules: BTreeSet<String> = foreign
        .values()
        .filter_map(declaring_module)
        .filter(|module| !package.contains(module))
        .collect();
    let extending: BTreeMap<&str, &str> = kept
        .iter()
        .filter_map(|symbol| {
            Some((
                symbol["identifier"]["precise"].as_str()?,
                symbol["swiftExtension"]["extendedModule"].as_str()?,
            ))
        })
        .collect();
    let in_package = |usr: &str| own.contains(usr) || declared_in(usr, false).is_some_and(|module| package.contains(&module));
    let mut blocks = Blocks::default();
    // The blocks the package's members make first, so a conformance finds its type's block, the module it is in
    // included, whatever order the relationships come in.
    for relationship in graph["relationships"].as_array().into_iter().flatten() {
        if relationship["kind"] == "memberOf"
            && let (Some(source), Some(target)) = (relationship["source"].as_str(), relationship["target"].as_str())
            && !foreign.contains_key(source)
            && let Some(extended) = foreign.get(target)
        {
            blocks.of(extended, extending.get(source).copied());
        }
    }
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
                let Some(block) = blocks.of(extended, extending.get(source).copied()) else {
                    continue;
                };
                let mut moved = relationship.clone();
                moved["target"] = json!(block);
                relationships.push(moved);
            }
            // Its requirement left out, a default implementation is the package's declaration.
            (None, Some(_)) if kind == "defaultImplementationOf" => {}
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
    graph["symbols"] = json!(kept.into_iter().chain(symbols).collect::<Vec<_>>());
    graph["relationships"] = json!(relationships);
    modules
}

/// A symbol's module and path, `FoundationNetworking.URLSession`: `module`, else the module its identifier starts in.
fn qualified(symbol: &Value, module: Option<&str>) -> Option<String> {
    let module = match module {
        Some(module) => module.to_owned(),
        None => context(symbol["identifier"]["precise"].as_str()?.strip_prefix("s:")?, false).module?,
    };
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
    /// starts in. `None` when neither names one.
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

#[cfg(test)]
mod tests {
    use super::leave_out_reexported;
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    fn symbol(usr: &str, path: &[&str], kind: &str) -> Value {
        json!({"identifier": {"precise": usr}, "pathComponents": path, "kind": {"identifier": kind}, "names": {"title": path.last()}})
    }

    #[test]
    fn a_member_another_module_declares_is_never_the_packages_for_its_type() {
        // DepKit extends the package's own Core.Amount: its member stays DepKit's, and Facade re-exports DepKit.
        let mut graph = json!({
            "module": {"name": "Facade"},
            "symbols": [
                symbol("s:4Core6AmountV", &["Amount"], "swift.struct"),
                symbol("s:4Core6AmountV6DepKitE4nameSSvp", &["Amount", "name"], "swift.property"),
            ],
            "relationships": [
                {"kind": "memberOf", "source": "s:4Core6AmountV6DepKitE4nameSSvp", "target": "s:4Core6AmountV"},
            ],
        });
        let package = BTreeSet::from(["Facade".to_owned(), "Core".to_owned()]);
        let reexported = leave_out_reexported(std::slice::from_mut(&mut graph), &package, |_| true);
        let kept: Vec<&str> = graph["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|symbol| symbol["identifier"]["precise"].as_str())
            .collect();
        assert_eq!(kept, ["s:4Core6AmountV"]);
        assert_eq!(reexported["Facade"], BTreeSet::from(["DepKit".to_owned()]));
    }

    #[test]
    fn a_conformance_before_the_members_of_a_c_type_still_moves_to_its_block() {
        // A C type's identifier names no module: its block takes the module from the member the package adds to it.
        let mut member = symbol("s:So6WidgetV6FacadeE4nameSSvp", &["Widget", "name"], "swift.property");
        member["swiftExtension"] = json!({"extendedModule": "CWidgets", "typeKind": "swift.struct"});
        let mut graph = json!({
            "module": {"name": "Facade"},
            "symbols": [
                symbol("c:@S@Widget", &["Widget"], "swift.struct"),
                symbol("s:6Facade5NamedP", &["Named"], "swift.protocol"),
                member,
            ],
            "relationships": [
                {"kind": "conformsTo", "source": "c:@S@Widget", "target": "s:6Facade5NamedP"},
                {"kind": "memberOf", "source": "s:So6WidgetV6FacadeE4nameSSvp", "target": "c:@S@Widget"},
            ],
        });
        let package = BTreeSet::from(["Facade".to_owned()]);
        leave_out_reexported(std::slice::from_mut(&mut graph), &package, |_| false);
        let relationships = graph["relationships"].as_array().unwrap();
        assert!(
            relationships
                .iter()
                .any(|r| r["kind"] == "conformsTo" && r["source"] == "s:e:c:@S@Widget" && r["target"] == "s:6Facade5NamedP"),
            "{relationships:#?}"
        );
        assert!(
            relationships
                .iter()
                .any(|r| r["kind"] == "memberOf" && r["target"] == "s:e:c:@S@Widget"),
            "{relationships:#?}"
        );
    }
}

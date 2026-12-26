//! Handlers a controller inherits: NestJS registers the handlers of the classes a controller extends, under the
//! controller's path, reading each method as the nearest class declares it. A handler that a nearer class (the
//! controller or one between) overrides without a request method decorator is kept, marked as shadowed, so it is
//! listed as unresolved. A base class is found by name among the files read.

use crate::controllers::{Controller, Nest, handler};
use crate::scan::Class;
use crate::{Routing, SourceFile};
use projections_extractor_sdk::Diagnostic;
use std::collections::{BTreeMap, BTreeSet};

impl Routing<'_> {
    /// Adds to each controller the handlers of the classes it extends, the nearest first, those it overrides left out;
    /// a base class that isn't among the files read, or that several share the name of, is a warning. A base class's
    /// decorators are NestJS's when imported from one of `packages` ([`crate::nest_packages`] and a team's own).
    pub fn inherit(&mut self, packages: &[String]) {
        // Every class by name, once, so finding a controller's class and each ancestor never searches every file.
        let mut index: BTreeMap<&str, Vec<(&SourceFile, &Class)>> = BTreeMap::new();
        for file in &self.files {
            for class in &file.scanned.classes {
                index.entry(class.name.as_str()).or_default().push((file, class));
            }
        }
        let mut controllers = std::mem::take(&mut self.controllers);
        for controller in &mut controllers {
            let own = index.get(controller.class.as_str()).into_iter().flatten();
            let Some((_, class)) = own.into_iter().find(|(file, _)| file.path == controller.file) else {
                continue;
            };
            self.extend(controller, class, &index, packages);
        }
        self.controllers = controllers;
    }

    fn extend(&self, controller: &mut Controller, class: &Class, index: &BTreeMap<&str, Vec<(&SourceFile, &Class)>>, packages: &[String]) {
        // Each member name met so far, nearest class first: `None` once a handler decides it, else the undecorated
        // method that overrides whatever an ancestor declares under it, which NestJS reads and finds no route on.
        let mut members: BTreeMap<String, Option<String>> = BTreeMap::new();
        let handlers: BTreeSet<&str> = controller.handlers.iter().map(|handler| handler.name.as_str()).collect();
        for method in class.methods.iter().filter(|method| !method.is_static) {
            let decided = handlers.contains(method.name.as_str());
            let shadow = (!decided).then(|| format!("{}.{}", class.name, method.name));
            members.entry(method.name.clone()).or_insert(shadow);
        }
        let mut seen = vec![class.name.clone()];
        let mut extends = class.extends.clone();
        let mut base = class.base().map(str::to_owned);
        while let Some(text) = extends.take() {
            let warn = |message: String| {
                self.cx
                    .warn(Diagnostic::new(message).at(&controller.file, Some(controller.line as u64)))
            };
            let Some(name) = base.take() else {
                warn(format!("{} extends {text}, whose handlers aren't read", controller.class));
                return;
            };
            let found = index.get(name.as_str()).map(Vec::as_slice).unwrap_or_default();
            let [(file, parent)] = found else {
                let reason = if found.is_empty() {
                    "isn't among the files read"
                } else {
                    "names several classes"
                };
                warn(format!(
                    "{} extends {name}, which {reason}, so its inherited handlers aren't listed",
                    controller.class
                ));
                return;
            };
            if seen.contains(&parent.name) {
                return;
            }
            seen.push(parent.name.clone());
            let nest = Nest::of(&file.scanned.imports, packages);
            for method in parent.methods.iter().filter(|method| !method.is_static) {
                let shadow = match members.get(&method.name) {
                    Some(None) => continue,
                    Some(Some(shadow)) => Some(shadow.clone()),
                    None => None,
                };
                let Some(mut inherited) = handler(method, &nest) else {
                    let own = format!("{}.{}", parent.name, method.name);
                    members.entry(method.name.clone()).or_insert(Some(own));
                    continue;
                };
                inherited.inherited = Some((parent.name.clone(), file.path.clone()));
                inherited.shadowed = shadow;
                controller.handlers.push(inherited);
                members.insert(method.name.clone(), None);
            }
            extends = parent.extends.clone();
            base = parent.base().map(str::to_owned);
        }
    }
}

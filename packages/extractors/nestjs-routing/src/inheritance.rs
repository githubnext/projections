//! Handlers a controller inherits: NestJS registers the handlers of the classes a controller extends, under the
//! controller's path, unless the controller overrides the method. A base class is found by name among the files read.

use crate::controllers::{Controller, Nest, handler};
use crate::scan::Class;
use crate::{Routing, SourceFile};
use projections_extractor_sdk::Diagnostic;

/// The classes named `name` among `files`, with the file each is in.
fn classes<'f>(files: &'f [SourceFile], name: &str) -> Vec<(&'f SourceFile, &'f Class)> {
    files
        .iter()
        .flat_map(|file| file.scanned.classes.iter().map(move |class| (file, class)))
        .filter(|(_, class)| class.name == name)
        .collect()
}

impl Routing<'_> {
    /// Adds to each controller the handlers of the classes it extends, the nearest first, those it overrides left out;
    /// a base class that isn't among the files read, or that several share the name of, is a warning.
    pub fn inherit(&mut self) {
        let mut controllers = std::mem::take(&mut self.controllers);
        for controller in &mut controllers {
            let Some(class) = classes(&self.files, &controller.class)
                .into_iter()
                .find(|(file, _)| file.path == controller.file)
                .map(|(_, class)| class)
            else {
                continue;
            };
            self.extend(controller, class);
        }
        self.controllers = controllers;
    }

    fn extend(&self, controller: &mut Controller, class: &Class) {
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
            let found = classes(&self.files, &name);
            let [(file, parent)] = found.as_slice() else {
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
            let nest = Nest::of(&file.scanned.imports, &self.packages);
            for method in &parent.methods {
                let overridden = controller.handlers.iter().any(|handler| handler.name == method.name);
                let declared = class.methods.iter().any(|own| own.name == method.name);
                if overridden || declared {
                    continue;
                }
                if let Some(mut inherited) = handler(method, &nest) {
                    inherited.inherited = Some((parent.name.clone(), file.path.clone()));
                    controller.handlers.push(inherited);
                }
            }
            extends = parent.extends.clone();
            base = parent.base().map(str::to_owned);
        }
    }
}

//! The applications and routes stages: each application's configuration, read from the calls in its directory, and
//! each controller's routes under it.

use crate::application::{self, Application, GlobalPrefix, Versioning, bootstraps, owner};
use crate::controllers::{Version, Versions};
use crate::modules::{module_paths, registers};
use crate::routes::{Unresolved, routes};
use crate::scan::Call;
use crate::{Routing, SourceFile};
use anyhow::{Result, bail};
use projections_extractor_sdk::Diagnostic;
use serde_json::{Value, json};

/// A call that configures an application, and the file it is in.
type Located<'f> = (&'f SourceFile, &'f Call);

fn unresolved(application: &str, (file, call): Located<'_>, reason: &str) -> Unresolved {
    Unresolved {
        application: application.to_owned(),
        file: file.path.clone(),
        line: call.line,
        text: call.text.clone(),
        reason: reason.to_owned(),
        controller: None,
        handler: None,
        method: None,
    }
}

/// What the calls `read` reads give, when they all agree; each call that can't be read, or that disagrees with another,
/// is unresolved, and then the application has none.
fn agreed<T: PartialEq>(
    application: &str,
    calls: &[Located<'_>],
    read: impl Fn(&Call) -> Result<T, String>,
    unread: &mut Vec<Unresolved>,
) -> Option<T> {
    let mut values: Vec<T> = Vec::new();
    let mut failed = false;
    for located in calls {
        match read(located.1) {
            Ok(value) if !values.contains(&value) => values.push(value),
            Ok(_) => {}
            Err(reason) => {
                unread.push(unresolved(application, *located, &reason));
                failed = true;
            }
        }
    }
    if values.len() > 1 {
        for located in calls {
            unread.push(unresolved(application, *located, "the application's calls set different values"));
        }
        return None;
    }
    if failed { None } else { values.pop() }
}

/// The global prefix `inputs.globalPrefix` sets in place of the code's, when it is set: `Some(None)` for `""`.
fn prefix_input(inputs: &Value) -> Result<Option<Option<String>>> {
    match inputs.get("globalPrefix") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(prefix)) if prefix.trim_matches('/').is_empty() => Ok(Some(None)),
        Some(Value::String(prefix)) => Ok(Some(Some(prefix.clone()))),
        Some(_) => bail!("inputs.globalPrefix must be a string"),
    }
}

/// The applications `files` bootstrap, one at the project's root when none does.
fn bootstrapped(files: &[SourceFile]) -> Vec<Application> {
    let mut applications: Vec<Application> = Vec::new();
    for file in files.iter().filter(|file| file.scanned.calls.iter().any(bootstraps)) {
        let root = application::root(&file.path);
        match applications.iter_mut().find(|application| application.root == root) {
            Some(application) => application.bootstraps.push(file.path.clone()),
            None => {
                let mut application = Application::new(&root);
                application.bootstraps.push(file.path.clone());
                applications.push(application);
            }
        }
    }
    if applications.is_empty() {
        applications.push(Application::new(""));
    }
    applications
}

/// Configures `application` from `prefixes` and `versionings`, its `setGlobalPrefix` and `enableVersioning` calls, or
/// with `inputs.globalPrefix` (`overridden`) in place of the prefix they set; what can't be read goes to `unread`.
fn configure(
    application: &mut Application,
    prefixes: &[Located<'_>],
    versionings: &[Located<'_>],
    overridden: &Option<Option<String>>,
    unread: &mut Vec<Unresolved>,
) {
    let root = application.root.clone();
    application.versioning = agreed(&root, versionings, application::versioning, unread);
    application.prefix = match overridden {
        Some(Some(prefix)) => Some(GlobalPrefix {
            prefix: prefix.clone(),
            exclude: prefixes
                .iter()
                .filter_map(|(_, call)| application::global_prefix(call).ok())
                .flat_map(|prefix| prefix.exclude)
                .collect(),
            unread: Vec::new(),
        }),
        Some(None) => None,
        None => agreed(&root, prefixes, application::global_prefix, unread),
    };
    let (Some(prefix), Some(located)) = (&application.prefix, prefixes.first()) else {
        return;
    };
    for exclusion in &prefix.unread {
        let mut item = unresolved(&root, *located, "an exclusion from the global prefix is computed");
        item.text = exclusion.clone();
        unread.push(item);
    }
}

impl Routing<'_> {
    /// The applications stage: each application the files bootstrap (one at the project's root when none does), the
    /// global prefix and versioning the calls in its directory set, and the paths `RouterModule.register` gives modules.
    pub fn configure(&mut self) -> Result<()> {
        let overridden = prefix_input(&self.cx.definition()["inputs"])?;
        let mut applications = bootstrapped(&self.files);
        let calls: Vec<Located<'_>> = self
            .files
            .iter()
            .flat_map(|file| file.scanned.calls.iter().map(move |call| (file, call)))
            .collect();
        let owners: Vec<Option<usize>> = calls.iter().map(|(file, _)| owner(&applications, &file.path)).collect();
        let mut unread = Vec::new();
        for (index, application) in applications.iter_mut().enumerate() {
            let mine = |method: &str| -> Vec<Located<'_>> {
                calls
                    .iter()
                    .zip(&owners)
                    .filter(|((_, call), owner)| call.method() == method && **owner == Some(index))
                    .map(|(located, _)| *located)
                    .collect()
            };
            configure(
                application,
                &mine("setGlobalPrefix"),
                &mine("enableVersioning"),
                &overridden,
                &mut unread,
            );
        }
        for (located, owner) in calls.iter().zip(&owners) {
            let configures = matches!(located.1.method(), "setGlobalPrefix" | "enableVersioning");
            if configures && owner.is_none() {
                unread.push(unresolved("", *located, "it is outside every application's directory"));
            }
            if !registers(located.1) {
                continue;
            }
            match module_paths(&located.0.path, located.1) {
                Ok(paths) => self.module_paths.extend(paths),
                Err(reason) => {
                    let root = owner.map(|index| applications[index].root.clone()).unwrap_or_default();
                    unread.push(unresolved(&root, *located, &reason));
                }
            }
        }
        self.unresolved.extend(unread);
        self.applications = applications;
        Ok(())
    }

    /// The paths of the modules that declare the controller `class`: each its `RouterModule` path, the last one given
    /// it, as NestJS keeps; the empty path when no module with one declares it.
    pub fn module_paths_of(&self, class: &str) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        for module in self
            .modules
            .iter()
            .filter(|module| module.controllers.iter().any(|name| name == class))
        {
            let path = self.module_paths.iter().rev().find(|path| path.module == module.class);
            let path = path.map(|path| path.path.clone()).unwrap_or_default();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        if paths.is_empty() {
            paths.push(String::new());
        }
        paths
    }

    /// The routes stage: each controller's routes in the application whose directory holds it, under its modules'
    /// paths, and the handlers whose paths can't be told; a module with a path whose controllers can't be read is
    /// unresolved.
    pub fn resolve(&mut self) -> Result<()> {
        for controller in &self.controllers {
            let application = owner(&self.applications, &controller.file).map(|index| &self.applications[index]);
            let (routes, unresolved) = routes(controller, application, &self.module_paths_of(&controller.class));
            self.routes.extend(routes);
            self.unresolved.extend(unresolved);
            for handler in controller.handlers.iter().filter(|handler| !handler.overridden.is_empty()) {
                let message = format!(
                    "{}.{}: NestJS applies only its first request method decorator, so {} is left out",
                    controller.class,
                    handler.name,
                    handler.overridden.join(", ")
                );
                self.cx
                    .warn(Diagnostic::new(message).at(&controller.file, Some(handler.line as u64)));
            }
        }
        for module in &self.modules {
            let routed = self.module_paths.iter().any(|path| path.module == module.class);
            if !routed {
                continue;
            }
            let root = owner(&self.applications, &module.file).map(|index| self.applications[index].root.clone());
            for text in &module.unread {
                self.unresolved.push(Unresolved {
                    application: root.clone().unwrap_or_default(),
                    file: module.file.clone(),
                    line: module.line,
                    text: text.clone(),
                    reason: format!(
                        "a controller of {}, which RouterModule gives a path, isn't a class name",
                        module.class
                    ),
                    controller: None,
                    handler: None,
                    method: None,
                });
            }
        }
        Ok(())
    }
}

/// An application as metadata describes it.
pub(crate) fn describe(application: &Application) -> Value {
    let versions = |versions: &Versions| match versions {
        Versions::Listed(versions) => json!(versions.iter().map(Version::name).collect::<Vec<_>>()),
        Versions::Computed(text) => json!(text),
    };
    let versioning = application.versioning.as_ref().map(|versioning: &Versioning| {
        json!({
            "type": versioning.kind, "prefix": versioning.prefix,
            "defaultVersion": versioning.default.as_ref().map(versions), "carrier": versioning.carrier,
        })
    });
    let prefix = application.prefix.as_ref().map(|prefix| {
        let exclude: Vec<Value> = prefix
            .exclude
            .iter()
            .map(|exclusion| json!({"path": exclusion.path, "method": exclusion.method}))
            .collect();
        json!({"prefix": prefix.prefix, "exclude": exclude})
    });
    json!({
        "root": application.root, "bootstraps": application.bootstraps, "globalPrefix": prefix, "versioning": versioning,
    })
}

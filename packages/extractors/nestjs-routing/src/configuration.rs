//! The applications stage: each application, and its global prefix, versioning and module paths, read from the calls
//! in its directory. `setGlobalPrefix` and `enableVersioning` count on an application `NestFactory` created (or a
//! helper's parameter it's passed to) and are ignored where they are proven not to be on one (an implementation
//! forwarding the method, a testing module's application). A setting the source doesn't show (a computed argument,
//! calls that disagree, a call on what may be an application, a call outside every application's directory that may
//! configure any of them) is unknown, never absent: every route that depends on it is unresolved rather than given the
//! default.

use crate::application::{self, Application, GlobalPrefix, Receiver, Setting, Unread, bootstraps, owner};
use crate::constants::CONFIGURES;
use crate::controllers::{NEST_CORE, Nest};
use crate::modules::{module_paths, registers};
use crate::routes::Unresolved;
use crate::scan::{Call, Scanned};
use crate::{Routing, SourceFile};
use anyhow::Result;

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

/// What the calls `read` reads give (`what`, in the plural, names it): absent without calls, and unknown when one
/// can't be read or they disagree, each such call listed as unresolved.
fn agreed<T: PartialEq>(
    application: &str,
    calls: &[Located<'_>],
    read: impl Fn(&Call) -> Result<T, String>,
    what: &str,
    unread: &mut Vec<Unresolved>,
) -> Setting<T> {
    let (mut values, mut failure): (Vec<T>, Option<Unread>) = (Vec::new(), None);
    for located in calls {
        match read(located.1) {
            Ok(value) if !values.contains(&value) => values.push(value),
            Ok(_) => {}
            Err(reason) => {
                unread.push(unresolved(application, *located, &reason));
                failure.get_or_insert(Unread {
                    reason,
                    text: located.1.text.clone(),
                });
            }
        }
    }
    if values.len() > 1 {
        let reason = format!("the application's calls set different {what}");
        for located in calls {
            unread.push(unresolved(application, *located, &reason));
        }
        let text = calls.iter().map(|(_, call)| call.text.as_str()).collect::<Vec<_>>().join("; ");
        return Setting::Unknown(Unread { reason, text });
    }
    match (failure, values.pop()) {
        (Some(failure), _) => Setting::Unknown(failure),
        (None, Some(value)) => Setting::Known(value),
        (None, None) => Setting::Absent,
    }
}

/// The applications `files` bootstrap (the files that call `NestFactory.create`, through the names `core` gives each
/// file's imports), one at the project's root when none does.
fn bootstrapped(files: &[SourceFile], core: &[Nest]) -> Vec<Application> {
    let mut applications: Vec<Application> = Vec::new();
    for (file, core) in files.iter().zip(core) {
        if !file.scanned.calls.iter().any(|call| bootstraps(call, core)) {
            continue;
        }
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

/// The global prefix `prefixes`, an application's `setGlobalPrefix` calls, set, or `inputs.globalPrefix` (`overridden`)
/// with the exclusions the calls read; unknown while an exclusion can't be read, since it may leave out any route.
fn prefix(
    root: &str,
    prefixes: &[Located<'_>],
    overridden: &Option<Option<String>>,
    unread: &mut Vec<Unresolved>,
) -> Setting<GlobalPrefix> {
    let setting = match overridden {
        Some(None) => return Setting::Absent,
        // The input says the prefix; each call's exclusions still apply, read whether or not its prefix is computed.
        Some(Some(prefix)) => {
            let (mut exclude, mut unknown) = (Vec::new(), Vec::new());
            for (_, call) in prefixes {
                let (read, unread) = application::exclusions(call);
                exclude.extend(read);
                unknown.extend(unread);
            }
            Setting::Known(GlobalPrefix {
                prefix: prefix.clone(),
                exclude,
                unread: unknown,
            })
        }
        None => agreed(root, prefixes, application::global_prefix, "global prefixes", unread),
    };
    let (Setting::Known(global), Some(located)) = (&setting, prefixes.first()) else {
        return setting;
    };
    let reason = "an exclusion from the global prefix is computed";
    for exclusion in &global.unread {
        let mut item = unresolved(root, *located, reason);
        item.text = exclusion.clone();
        unread.push(item);
    }
    match global.unread.first() {
        Some(text) => Setting::Unknown(Unread {
            reason: reason.to_owned(),
            text: text.clone(),
        }),
        None => setting,
    }
}

/// Why a configuring call that may be on any application, or on what may be one, can't be read, and why what it sets
/// can't be told.
fn unknown_call(call: &Call, outside: bool) -> (&'static str, Unread) {
    let (call_reason, reason) = if outside {
        (
            "it is outside every application's directory",
            format!("a call to {} outside every application's directory may set it", call.method()),
        )
    } else {
        (
            "what it is called on may be the application, which the source doesn't show",
            format!("a call to {} on what may be the application may set it", call.method()),
        )
    };
    let unread = Unread {
        reason,
        text: call.text.clone(),
    };
    (call_reason, unread)
}

impl Routing<'_> {
    /// The applications stage: each application the files bootstrap (one at the project's root when none does), the
    /// global prefix and versioning the calls in its directory set (the prefix `global_prefix` sets in place of the
    /// code's, as [`crate::global_prefix`] reads it), and the paths `RouterModule.register` gives modules, NestJS's
    /// calls read from `packages` ([`crate::nest_packages`] and a team's own) and [`NEST_CORE`].
    pub fn configure(&mut self, global_prefix: Option<&str>, packages: &[String]) -> Result<()> {
        let overridden = crate::options::global_prefix(global_prefix);
        let mut packages = packages.to_vec();
        packages.push(NEST_CORE.to_owned());
        let core: Vec<Nest> = self.files.iter().map(|file| Nest::of(&file.scanned.imports, &packages)).collect();
        let mut applications = bootstrapped(&self.files, &core);
        let scanned: Vec<&Scanned> = self.files.iter().map(|file| &file.scanned).collect();
        let receivers = application::receivers(&scanned, &core);
        // A call proven not to be on an application (NestJS's own `this.config.setGlobalPrefix(prefix)`, a testing
        // module's application) configures none; one that may be on an application makes what it sets unknown.
        let calls: Vec<(Located<'_>, &Nest, Receiver)> = self
            .files
            .iter()
            .zip(&core)
            .zip(&receivers)
            .flat_map(|((file, core), receivers)| {
                file.scanned
                    .calls
                    .iter()
                    .zip(receivers)
                    .filter(|(call, receiver)| **receiver != Receiver::Other || !CONFIGURES.contains(&call.method()))
                    .map(move |(call, receiver)| ((file, call), core, *receiver))
            })
            .collect();
        let owners: Vec<Option<usize>> = calls.iter().map(|((file, _), _, _)| owner(&applications, &file.path)).collect();
        let mut unread = Vec::new();
        for (index, application) in applications.iter_mut().enumerate() {
            let mine = |method: &str| -> Vec<Located<'_>> {
                calls
                    .iter()
                    .zip(&owners)
                    .filter(|((located, _, receiver), owner)| {
                        located.1.method() == method && **owner == Some(index) && *receiver == Receiver::Application
                    })
                    .map(|((located, _, _), _)| *located)
                    .collect()
            };
            let root = application.root.clone();
            application.prefix = prefix(&root, &mine("setGlobalPrefix"), &overridden, &mut unread);
            application.versioning = agreed(
                &root,
                &mine("enableVersioning"),
                application::versioning,
                "versionings",
                &mut unread,
            );
        }
        for ((located, core, receiver), owner) in calls.iter().zip(&owners) {
            let (file, call) = *located;
            // A call outside every application's directory (a shared helper's) may configure any of them.
            let affected: Vec<usize> = match owner {
                Some(index) => vec![*index],
                None => (0..applications.len()).collect(),
            };
            let (call_reason, unknown) = unknown_call(call, owner.is_none());
            match call.method() {
                "setGlobalPrefix" | "enableVersioning" if owner.is_none() || *receiver == Receiver::Unknown => {
                    let root = owner.map(|index| applications[index].root.clone()).unwrap_or_default();
                    unread.push(unresolved(&root, *located, call_reason));
                    for index in affected {
                        let application = &mut applications[index];
                        match call.method() {
                            "setGlobalPrefix" if overridden.is_none() => application.prefix = Setting::Unknown(unknown.clone()),
                            "enableVersioning" => application.versioning = Setting::Unknown(unknown.clone()),
                            _ => {}
                        }
                    }
                }
                _ if registers(call, core) => match module_paths(&file.path, call) {
                    Ok(paths) => self.module_paths.extend(paths),
                    Err(reason) => {
                        let root = owner.map(|index| applications[index].root.clone()).unwrap_or_default();
                        unread.push(unresolved(&root, *located, &reason));
                        for index in affected {
                            let unknown = Unread {
                                reason: format!("a RouterModule.register call can't be read: {reason}"),
                                text: call.text.clone(),
                            };
                            applications[index].modules.get_or_insert(unknown);
                        }
                    }
                },
                _ => {}
            }
        }
        self.unresolved.extend(unread);
        self.applications = applications;
        Ok(())
    }
}

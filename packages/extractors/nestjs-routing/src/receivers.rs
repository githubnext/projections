//! What each call that configures an application is on: an application `NestFactory` created (or a helper's parameter
//! it's passed to), something proven not to be one, or anything else, which may be one.

use crate::application::bootstraps;
use crate::constants::TESTING_APPLICATION;
use crate::controllers::Nest;
use crate::scan::{Call, Scanned};
use std::collections::HashSet;
use std::ops::Range;

/// What a call that configures an application is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    /// An application `NestFactory` created, or a helper's parameter it is passed to: the call configures it.
    Application,
    /// Something that is no application `NestFactory` created: the call is inside an implementation of the method it
    /// calls, forwarding it (NestJS's own `setGlobalPrefix(prefix) { this.config.setGlobalPrefix(prefix) }`), or on an
    /// application a testing module's `createNestApplication()` created in its file. The call configures none.
    Other,
    /// Anything else (an application a factory function returns, a callback's parameter), which may be an
    /// application: the call may configure one, so what it sets is unknown.
    Unknown,
}

/// A name that holds an application in a file: everywhere in it, or in a function's body (a parameter's).
type Holder = (String, Option<Range<usize>>);

fn holds(holders: &[Holder], name: &str, at: usize) -> bool {
    holders
        .iter()
        .any(|(holder, scope)| holder == name && scope.as_ref().is_none_or(|scope| scope.contains(&at)))
}

/// What each of each file's calls is on (`files` are what each file declares, `core` each file's names for
/// `@nestjs/core`'s exports). An application `NestFactory` created is the name a bootstrapping `create` call's result
/// is assigned to, anywhere in its file, or, in a function's body, its parameter that an application is passed to,
/// through any number of helpers. A function is matched by its name, in any file: `configure(app)` passes the
/// application to every function named `configure`.
pub fn receivers(files: &[&Scanned], core: &[Nest]) -> Vec<Vec<Receiver>> {
    let mut holders: Vec<Vec<Holder>> = files
        .iter()
        .zip(core)
        .map(|(file, core)| {
            let created = file.calls.iter().filter(|call| bootstraps(call, core));
            created.filter_map(|call| call.assigned.clone()).map(|name| (name, None)).collect()
        })
        .collect();
    // Each function, by name, and the index of each parameter an application is passed to.
    let mut passed: HashSet<(String, usize)> = HashSet::new();
    loop {
        let mut changed = false;
        for (file, holders) in files.iter().zip(&holders) {
            for invocation in &file.invocations {
                for (index, argument) in invocation.arguments.iter().enumerate() {
                    if argument.as_deref().is_some_and(|argument| holds(holders, argument, invocation.at)) {
                        changed |= passed.insert((invocation.name.clone(), index));
                    }
                }
            }
        }
        for (file, holders) in files.iter().zip(&mut holders) {
            for function in &file.functions {
                for (index, parameter) in function.parameters.iter().enumerate() {
                    let Some(parameter) = parameter else {
                        continue;
                    };
                    let holder = (parameter.clone(), Some(function.body.clone()));
                    if passed.contains(&(function.name.clone(), index)) && !holders.contains(&holder) {
                        holders.push(holder);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    files
        .iter()
        .zip(&holders)
        .map(|(file, holders)| receivers_in(file, holders))
        .collect()
}

/// What each of `file`'s calls is on, `holders` holding its applications.
fn receivers_in(file: &Scanned, holders: &[Holder]) -> Vec<Receiver> {
    let testing: Vec<&str> = file
        .calls
        .iter()
        .filter(|call| call.method() == TESTING_APPLICATION)
        .filter_map(|call| call.assigned.as_deref())
        .collect();
    let receiver = |call: &Call| {
        if holds(holders, call.receiver(), call.at) {
            return Receiver::Application;
        }
        let forwards = file
            .functions
            .iter()
            .any(|function| function.name == call.method() && function.body.contains(&call.at));
        if forwards || testing.contains(&call.receiver()) {
            Receiver::Other
        } else {
            Receiver::Unknown
        }
    };
    file.calls.iter().map(receiver).collect()
}

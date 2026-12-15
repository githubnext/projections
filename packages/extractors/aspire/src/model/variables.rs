//! Variables: where each is bound (a helper's frame, a closure's enclosing one, or the AppHost file's), and what it
//! holds.

use super::{Evaluator, Value, merge};
use std::collections::HashMap;

impl Evaluator<'_, '_> {
    /// The variables of the helper being followed, else of the AppHost's file.
    pub(super) fn locals(&mut self) -> &mut HashMap<String, Value> {
        match self.frames.last_mut() {
            Some(frame) => &mut frame.locals,
            None => &mut self.globals,
        }
    }

    /// Binds `name`; under a condition, to what it held or this, since either path may run.
    pub(super) fn bind(&mut self, name: &str, value: Value) {
        // The scope that holds it: the innermost frame that does through closures (a lambda assigning a captured
        // variable), else the file's when every frame is a closure over it; else, declared here, the current one.
        let mut scope = self.frames.len().checked_sub(1);
        for (index, frame) in self.frames.iter().enumerate().rev() {
            if frame.locals.contains_key(name) {
                scope = Some(index);
                break;
            }
            if !frame.closure {
                break;
            }
            if index == 0 && self.file == self.main_file && self.globals.contains_key(name) {
                scope = None;
            }
        }
        // Only a runtime condition makes an assignment one alternative: a conditional compilation branch's is exact.
        let (entry, compiled) = scope.map_or((0, 0), |index| (self.frames[index].entry, self.frames[index].compiled));
        let conditional = self.conditional - self.compiled > entry - compiled;
        let locals = match scope {
            Some(index) => &mut self.frames[index].locals,
            None => &mut self.globals,
        };
        let value = match locals.get(name) {
            Some(existing) if conditional && *existing != value => merge(vec![existing.clone(), value]),
            _ => value,
        };
        locals.insert(name.to_owned(), value);
    }

    /// A name's value: a helper's local (or, in a local function, its declaring method's), else the file's; `None`
    /// when no statement read binds it.
    pub(super) fn find(&self, name: &str) -> Option<Value> {
        for frame in self.frames.iter().rev() {
            if let Some(value) = frame.locals.get(name) {
                return Some(value.clone());
            }
            if !frame.closure {
                break;
            }
        }
        // The AppHost file's own variables, which a helper in another file doesn't see.
        if self.file != self.main_file {
            return None;
        }
        self.globals.get(name).cloned()
    }
}

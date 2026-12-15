//! Operations on a model's fields.

use super::{Op, State, field_of, text};
use crate::python::Expr;

impl State {
    pub fn add_field(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let Some(name) = text(call.arg(1, "name")) else { return };
        let Some(mut new) = field_of(call.arg(2, "field"), &origin) else {
            return;
        };
        // A default that isn't preserved only filled existing rows.
        if call.kwarg("preserve_default").and_then(Expr::as_bool) == Some(false) {
            new.call.kwargs.retain(|(key, _)| key != "default");
        }
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            match model.fields.iter_mut().find(|(n, _)| *n == name) {
                Some((_, existing)) => *existing = new,
                None => model.fields.push((name, new)),
            }
        }
    }

    pub fn remove_field(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let Some(name) = text(call.arg(1, "name")) else { return };
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            model.fields.retain(|(n, _)| *n != name);
        }
    }

    pub fn rename_field(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let (Some(old), Some(new)) = (text(call.arg(1, "old_name")), text(call.arg(2, "new_name"))) else {
            return;
        };
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            for (name, _) in &mut model.fields {
                if *name == old {
                    name.clone_from(&new);
                }
            }
            let rename = |names: &mut Vec<String>| {
                for name in names {
                    if *name == old {
                        name.clone_from(&new);
                    } else if name.strip_prefix('-') == Some(&old) {
                        *name = format!("-{new}");
                    }
                }
            };
            for (group, _) in model.unique_together.iter_mut().chain(model.index_together.iter_mut()) {
                rename(group);
            }
            for item in model.indexes.iter_mut().chain(model.constraints.iter_mut()) {
                let mut fields = item.fields();
                if fields.is_empty() {
                    continue;
                }
                rename(&mut fields);
                let fields = Expr::List(fields.into_iter().map(Expr::Str).collect());
                for (key, value) in &mut item.call.kwargs {
                    if key == "fields" {
                        *value = fields.clone();
                    }
                }
            }
            if model.order_with_respect_to.as_deref() == Some(old.as_str()) {
                model.order_with_respect_to = Some(new.clone());
            }
        }
    }
}

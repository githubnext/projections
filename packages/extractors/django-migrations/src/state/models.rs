//! Operations on models: creating, deleting and renaming them, and altering their options.

use super::{Item, Model, Op, Origin, State, calls, field_of, reference, text, together};
use crate::python::Expr;
use crate::swappable::swappable_setting;

impl State {
    pub fn create_model(&mut self, op: &Op) {
        let Op { app, call, origin, .. } = op.clone();
        let Some(name) = text(call.arg(0, "name")) else { return };
        let options = call.arg(2, "options");
        let option = |key: &str| match options {
            Some(Expr::Dict(pairs)) => pairs.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v),
            _ => None,
        };
        let fields = call
            .arg(1, "fields")
            .and_then(Expr::items)
            .unwrap_or_default()
            .iter()
            .filter_map(|pair| match pair.items() {
                Some([Expr::Str(name), value]) => Some((name.clone(), field_of(Some(value), &origin)?)),
                _ => None,
            })
            .collect();
        let model = Model {
            app: app.to_owned(),
            name: name.clone(),
            fields,
            db_table: text(option("db_table")),
            comment: option("db_table_comment").cloned(),
            tablespace: text(option("db_tablespace")),
            managed: option("managed").and_then(Expr::as_bool).unwrap_or(true),
            proxy: option("proxy").and_then(Expr::as_bool).unwrap_or(false),
            swappable: option("swappable").and_then(|value| text(Some(value)).or_else(|| swappable_setting(value))),
            order_with_respect_to: text(option("order_with_respect_to")),
            unique_together: together(option("unique_together"))
                .into_iter()
                .map(|group| (group, origin.clone()))
                .collect(),
            index_together: together(option("index_together"))
                .into_iter()
                .map(|group| (group, origin.clone()))
                .collect(),
            indexes: calls(option("indexes"))
                .into_iter()
                .map(|call| Item {
                    origin: Origin {
                        path: origin.path.clone(),
                        line: call.line,
                    },
                    call,
                })
                .collect(),
            constraints: calls(option("constraints"))
                .into_iter()
                .map(|call| Item {
                    origin: Origin {
                        path: origin.path.clone(),
                        line: call.line,
                    },
                    call,
                })
                .collect(),
            origin: origin.clone(),
        };
        self.models.insert((app.to_owned(), name.to_lowercase()), model);
    }

    pub fn delete_model(&mut self, op: &Op) {
        let Op { app, call, .. } = op.clone();
        if let Some(name) = text(call.arg(0, "name")) {
            self.models.remove(&(app.to_owned(), name.to_lowercase()));
        }
    }

    pub fn rename_model(&mut self, op: &Op) {
        let Op {
            app,
            call,
            origin,
            swappable,
            ..
        } = op.clone();
        let (Some(old), Some(new)) = (text(call.arg(0, "old_name")), text(call.arg(1, "new_name"))) else {
            return;
        };
        let Some(mut model) = self.models.remove(&(app.to_owned(), old.to_lowercase())) else {
            self.notes.push(format!(
                "{}:{}: RenameModel names {app}.{}, which no earlier migration creates",
                origin.path,
                origin.line,
                old.to_lowercase()
            ));
            return;
        };
        model.name = new.clone();
        self.models.insert((app.to_owned(), new.to_lowercase()), model);
        // Relations to the model now name it by its new name.
        let (from, to) = ((app.to_owned(), old.to_lowercase()), format!("{app}.{}", new.to_lowercase()));
        for model in self.models.values_mut() {
            let (model_app, model_name) = (model.app.clone(), model.name.clone());
            for (_, field) in &mut model.fields {
                for (key, value) in &mut field.call.kwargs {
                    if matches!(key.as_str(), "to" | "through")
                        && reference(value, &model_app, &model_name, swappable).as_ref() == Some(&from)
                    {
                        *value = Expr::Str(to.clone());
                    }
                }
                if let Some(first) = field.call.args.first_mut()
                    && reference(first, &model_app, &model_name, swappable).as_ref() == Some(&from)
                {
                    *first = Expr::Str(to.clone());
                }
            }
        }
    }

    pub fn alter_table(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let table = text(call.arg(1, "table"));
        if let Some(model) = self.model(app, call.arg(0, "name"), &origin, kind) {
            model.db_table = table;
        }
    }

    pub fn alter_table_comment(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let comment = call.arg(1, "table_comment").cloned();
        if let Some(model) = self.model(app, call.arg(0, "name"), &origin, kind) {
            model.comment = comment.filter(|c| !c.is_none());
        }
    }

    pub fn alter_options(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let managed = match call.arg(1, "options") {
            Some(Expr::Dict(pairs)) => pairs
                .iter()
                .find(|(k, _)| k.as_str() == Some("managed"))
                .and_then(|(_, v)| v.as_bool()),
            _ => None,
        };
        if let Some(model) = self.model(app, call.arg(0, "name"), &origin, kind) {
            model.managed = managed.unwrap_or(true);
        }
    }

    pub fn alter_together(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let key = if kind == "AlterUniqueTogether" {
            "unique_together"
        } else {
            "index_together"
        };
        let groups: Vec<(Vec<String>, Origin)> = together(call.arg(1, key))
            .into_iter()
            .map(|group| (group, origin.clone()))
            .collect();
        if let Some(model) = self.model(app, call.arg(0, "name"), &origin, kind) {
            if kind == "AlterUniqueTogether" {
                model.unique_together = groups;
            } else {
                model.index_together = groups;
            }
        }
    }

    pub fn alter_order(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let field = text(call.arg(1, "order_with_respect_to"));
        if let Some(model) = self.model(app, call.arg(0, "name"), &origin, kind) {
            model.order_with_respect_to = field;
        }
    }
}

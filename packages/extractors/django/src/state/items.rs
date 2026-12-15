//! Operations on a model's indexes and constraints, and the database's extensions.

use super::{Item, Op, Origin, State, strings, text};
use crate::python::{Call, Expr};

impl State {
    pub fn add_item(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let position = if kind == "AlterConstraint" { 2 } else { 1 };
        let key = if kind.contains("Index") { "index" } else { "constraint" };
        let Some(Expr::Call(item)) = call.arg(position, key) else { return };
        let item = Item {
            origin: Origin {
                path: origin.path.clone(),
                line: item.line,
            },
            call: item.clone(),
        };
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            let list = if key == "index" {
                &mut model.indexes
            } else {
                &mut model.constraints
            };
            if kind == "AlterConstraint" {
                list.retain(|existing| existing.name() != item.name());
            }
            list.push(item);
        }
    }

    pub fn remove_item(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let name = text(call.arg(1, "name"));
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            let list = if kind.contains("Index") {
                &mut model.indexes
            } else {
                &mut model.constraints
            };
            list.retain(|item| item.name() != name.as_deref());
        }
    }

    pub fn rename_index(&mut self, op: &Op) {
        let Op {
            app, kind, call, origin, ..
        } = op.clone();
        let new = text(call.arg(1, "new_name"));
        let old = text(call.arg(2, "old_name"));
        let old_fields = call.kwarg("old_fields").map(|value| strings(Some(value)));
        if let Some(model) = self.model(app, call.arg(0, "model_name"), &origin, kind) {
            if let Some(old) = old {
                for item in &mut model.indexes {
                    if item.name() == Some(old.as_str()) {
                        for (key, value) in &mut item.call.kwargs {
                            if key == "name" {
                                *value = Expr::Str(new.clone().unwrap_or_default());
                            }
                        }
                    }
                }
            } else if let Some(fields) = old_fields {
                // An unnamed index_together group becomes a named index.
                model.index_together.retain(|(group, _)| *group != fields);
                model.indexes.push(Item {
                    call: Call {
                        function: Box::new(Expr::Name("django.db.models.Index".into())),
                        args: vec![],
                        kwargs: vec![
                            ("fields".into(), Expr::List(fields.into_iter().map(Expr::Str).collect())),
                            ("name".into(), Expr::Str(new.unwrap_or_default())),
                        ],
                        line: origin.line,
                    },
                    origin: origin.clone(),
                });
            }
        }
    }

    pub fn create_extension(&mut self, op: &Op) {
        let Op { call, origin, .. } = op.clone();
        if let Some(name) = text(call.arg(0, "name")) {
            self.extensions.push((name, origin));
        }
    }

    pub fn named_extension(&mut self, op: &Op) {
        let Op { kind, origin, .. } = op.clone();
        let name = match kind {
            "BloomExtension" => "bloom",
            "BtreeGinExtension" => "btree_gin",
            "BtreeGistExtension" => "btree_gist",
            "CITextExtension" => "citext",
            "CryptoExtension" => "pgcrypto",
            "HStoreExtension" => "hstore",
            "TrigramExtension" => "pg_trgm",
            _ => "unaccent",
        };
        self.extensions.push((name.to_owned(), origin));
    }
}

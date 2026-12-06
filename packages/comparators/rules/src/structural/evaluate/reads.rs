//! What a rule reads, for its coverage.

use super::Subject;
use super::completeness::{CollectionReads, Reads};
use crate::structural::model::*;

impl Subject<'_> {
    pub(super) fn entity_reads(&self, selector: &Ref<EntitySelector>, reads: &mut CollectionReads) {
        let selector = match selector {
            Ref::Named(name) => self.file.entity_selector(name).expect("resolved"),
            Ref::Inline(selector) => selector,
        };
        self.entity_selector_reads(selector, reads, true);
    }

    pub(super) fn entity_selector_reads(&self, selector: &EntitySelector, reads: &mut CollectionReads, kinds: bool) {
        if kinds {
            match (&selector.kind, &selector.within) {
                (Some(kind), _) => reads.kinds(Some(kind)),
                (None, Some(within)) => {
                    let inner = self.file.entity_selector(within).expect("resolved");
                    self.entity_selector_reads(inner, reads, true);
                }
                (None, None) => reads.kinds(None),
            }
        }
        if selector.name.is_some() {
            reads.fields.insert("data.name".into());
        }
        if selector.path.is_some() {
            reads.fields.insert("data.path".into());
        }
        for (field, _) in &selector.data {
            reads.fields.insert(format!("data.{field}"));
        }
        reads.any_field |= selector.predicate.is_some();
        if let Some(within) = &selector.within {
            self.entity_selector_reads(self.file.entity_selector(within).expect("resolved"), reads, false);
        }
        match &selector.not {
            Some(Ref::Named(name)) => self.entity_selector_reads(self.file.entity_selector(name).expect("resolved"), reads, false),
            Some(Ref::Inline(inner)) => self.entity_selector_reads(inner, reads, false),
            None => {}
        }
    }

    pub(super) fn relationship_reads(&self, selector: Option<&Ref<RelationshipSelector>>, reads: &mut CollectionReads) {
        let Some(selector) = selector else {
            reads.kinds(None);
            return;
        };
        let selector = match selector {
            Ref::Named(name) => self.file.relationship_selector(name).expect("resolved"),
            Ref::Inline(selector) => selector,
        };
        self.relationship_selector_reads(selector, reads, true);
    }

    pub(super) fn relationship_selector_reads(&self, selector: &RelationshipSelector, reads: &mut CollectionReads, kinds: bool) {
        if kinds {
            match (&selector.kind, &selector.within) {
                (Some(kind), _) => reads.kinds(Some(kind)),
                (None, Some(within)) => {
                    let inner = self.file.relationship_selector(within).expect("resolved");
                    self.relationship_selector_reads(inner, reads, true);
                }
                (None, None) => reads.kinds(None),
            }
        }
        for (field, _) in &selector.data {
            reads.fields.insert(format!("data.{field}"));
        }
        reads.any_field |= selector.predicate.is_some();
        if let Some(within) = &selector.within {
            self.relationship_selector_reads(self.file.relationship_selector(within).expect("resolved"), reads, false);
        }
        match &selector.not {
            Some(Ref::Named(name)) => {
                self.relationship_selector_reads(self.file.relationship_selector(name).expect("resolved"), reads, false)
            }
            Some(Ref::Inline(inner)) => self.relationship_selector_reads(inner, reads, false),
            None => {}
        }
    }

    pub(super) fn selection_reads(&self, selection: &Selection, reads: &mut Reads) {
        for end in [&selection.from, &selection.to] {
            match end {
                Some(selector) => self.entity_reads(selector, &mut reads.entities),
                None => reads.entities.kinds(None),
            }
        }
        self.relationship_reads(selection.via.as_ref(), &mut reads.relationships);
    }

    /// Every CEL expression a rule runs: its selectors' (through `in` and
    /// `not`), its body's and its message.
    fn expressions<'r>(&'r self, rule: &'r Rule) -> Vec<&'r Expression> {
        fn entity<'r>(file: &'r RulesFile, selector: &'r EntitySelector, out: &mut Vec<&'r Expression>) {
            out.extend(selector.predicate.as_ref());
            if let Some(within) = &selector.within {
                entity(file, file.entity_selector(within).expect("resolved"), out);
            }
            match &selector.not {
                Some(Ref::Named(name)) => entity(file, file.entity_selector(name).expect("resolved"), out),
                Some(Ref::Inline(inner)) => entity(file, inner, out),
                None => {}
            }
        }
        fn relationship<'r>(file: &'r RulesFile, selector: &'r RelationshipSelector, out: &mut Vec<&'r Expression>) {
            out.extend(selector.predicate.as_ref());
            if let Some(within) = &selector.within {
                relationship(file, file.relationship_selector(within).expect("resolved"), out);
            }
            match &selector.not {
                Some(Ref::Named(name)) => relationship(file, file.relationship_selector(name).expect("resolved"), out),
                Some(Ref::Inline(inner)) => relationship(file, inner, out),
                None => {}
            }
        }
        let file = self.file;
        let mut out: Vec<&Expression> = rule.message.iter().collect();
        let entity_ref = |selector: &'r Ref<EntitySelector>, out: &mut Vec<&'r Expression>| match selector {
            Ref::Named(name) => entity(file, file.entity_selector(name).expect("resolved"), out),
            Ref::Inline(inner) => entity(file, inner, out),
        };
        let relationship_ref = |selector: &'r Ref<RelationshipSelector>, out: &mut Vec<&'r Expression>| match selector {
            Ref::Named(name) => relationship(file, file.relationship_selector(name).expect("resolved"), out),
            Ref::Inline(inner) => relationship(file, inner, out),
        };
        let selection = |selection: &'r Selection, out: &mut Vec<&'r Expression>| {
            for end in [&selection.from, &selection.to].into_iter().flatten() {
                entity_ref(end, out);
            }
            if let Some(via) = &selection.via {
                relationship_ref(via, out);
            }
        };
        match &rule.body {
            Body::Never { select, .. } | Body::NoCycles { select } => selection(select, &mut out),
            Body::Only { scope, allow } => {
                selection(scope, &mut out);
                for entry in allow {
                    if let Some(Target::Entities(selector)) = &entry.to {
                        entity(
                            file,
                            match selector {
                                Ref::Named(name) => file.entity_selector(name).expect("resolved"),
                                Ref::Inline(inner) => inner,
                            },
                            &mut out,
                        );
                    }
                    if let Some(via) = &entry.via {
                        relationship_ref(via, &mut out);
                    }
                }
            }
            Body::Values { select, .. } | Body::SameValue { select, .. } => match select {
                Ref::Named(name) => entity(file, file.entity_selector(name).expect("resolved"), &mut out),
                Ref::Inline(inner) => entity(file, inner, &mut out),
            },
            Body::Must { select, expression } => {
                out.push(expression);
                match select {
                    MustSelect::Entities(Ref::Named(name)) => entity(file, file.entity_selector(name).expect("resolved"), &mut out),
                    MustSelect::Entities(Ref::Inline(inner)) => entity(file, inner, &mut out),
                    MustSelect::Relationships(selected) => selection(selected, &mut out),
                }
            }
        }
        out
    }

    pub(super) fn reads(&self, rule: &Rule) -> Reads {
        let mut reads = Reads::default();
        match &rule.body {
            Body::Never { select, .. } | Body::NoCycles { select } => self.selection_reads(select, &mut reads),
            Body::Only { scope, allow } => {
                self.selection_reads(scope, &mut reads);
                for entry in allow {
                    match &entry.to {
                        Some(Target::Entities(selector)) => self.entity_reads(selector, &mut reads.entities),
                        Some(Target::Lookup(lookup)) => {
                            let table = self.file.table(&lookup.table).expect("resolved");
                            reads.entities.fields.extend(table.key.data_field());
                        }
                        None => {}
                    }
                    if let Some(via) = &entry.via {
                        self.relationship_reads(Some(via), &mut reads.relationships);
                    }
                }
            }
            Body::Values { select, field, .. } | Body::SameValue { select, field } => {
                self.entity_reads(select, &mut reads.entities);
                reads.entities.fields.extend(field.data_field());
            }
            Body::Must { select, .. } => match select {
                MustSelect::Entities(selector) => {
                    self.entity_reads(selector, &mut reads.entities);
                    reads.entities.any_field = true;
                }
                MustSelect::Relationships(selection) => {
                    self.selection_reads(selection, &mut reads);
                    reads.entities.any_field = true;
                    reads.relationships.any_field = true;
                }
            },
        }
        // An expression that looks up entities, or reads a relationship's ends, may read any entity.
        if self.expressions(rule).iter().any(|expression| expression.reads_entities) {
            reads.entities.kinds(None);
            reads.entities.any_field = true;
        }
        reads
    }
}

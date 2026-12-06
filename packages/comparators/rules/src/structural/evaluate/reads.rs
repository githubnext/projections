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
        reads
    }
}

//! Reading selectors, references to them and relationship selections.

use super::*;

impl Reader<'_> {
    /// Rejects selectors that include or exclude themselves, through `in` and `not`.
    pub(super) fn cycles(&mut self, file: &RulesFile) {
        fn entity_names(selector: &EntitySelector, out: &mut Vec<String>) {
            out.extend(selector.within.clone());
            match &selector.not {
                Some(Ref::Named(name)) => out.push(name.clone()),
                Some(Ref::Inline(inner)) => entity_names(inner, out),
                None => {}
            }
        }
        fn relationship_names(selector: &RelationshipSelector, out: &mut Vec<String>) {
            out.extend(selector.within.clone());
            match &selector.not {
                Some(Ref::Named(name)) => out.push(name.clone()),
                Some(Ref::Inline(inner)) => relationship_names(inner, out),
                None => {}
            }
        }
        let mut graphs: [BTreeMap<String, Vec<String>>; 2] = Default::default();
        for named in &file.entity_selectors {
            let mut out = Vec::new();
            entity_names(&named.selector, &mut out);
            graphs[0].insert(named.name.clone(), out);
        }
        for named in &file.relationship_selectors {
            let mut out = Vec::new();
            relationship_names(&named.selector, &mut out);
            graphs[1].insert(named.name.clone(), out);
        }
        for (graph, group) in graphs.iter().zip(["entities", "relationships"]) {
            for start in graph.keys() {
                let mut stack = vec![start.clone()];
                let mut seen = BTreeSet::new();
                while let Some(name) = stack.pop() {
                    for next in graph.get(&name).into_iter().flatten() {
                        if next == start {
                            self.error(
                                &pointer(&format!("/selectors/{group}"), start),
                                &format!("Selector `{start}` refers to itself through `in` or `not`"),
                            );
                            stack.clear();
                            break;
                        }
                        if seen.insert(next.clone()) {
                            stack.push(next.clone());
                        }
                    }
                }
            }
        }
    }

    pub(super) fn entity_ref(&mut self, value: &Value, path: &str) -> Option<Ref<EntitySelector>> {
        match value {
            Value::String(name) => {
                if self.entity_names.contains(name) {
                    Some(Ref::Named(name.clone()))
                } else {
                    let known = list(&self.entity_names);
                    self.error(path, &format!("Unknown entity selector `{name}`; the file declares {known}"));
                    None
                }
            }
            _ => self
                .entity_selector(value, path, &ENTITY_KEYS)
                .map(|selector| Ref::Inline(Box::new(selector))),
        }
    }

    pub(super) fn relationship_ref(&mut self, value: &Value, path: &str) -> Option<Ref<RelationshipSelector>> {
        match value {
            Value::String(name) => {
                if self.relationship_names.contains(name) {
                    Some(Ref::Named(name.clone()))
                } else {
                    let known = list(&self.relationship_names);
                    self.error(path, &format!("Unknown relationship selector `{name}`; the file declares {known}"));
                    None
                }
            }
            _ => self
                .relationship_selector(value, path, &RELATIONSHIP_KEYS)
                .map(|selector| Ref::Inline(Box::new(selector))),
        }
    }

    pub(super) fn entity_selector(&mut self, value: &Value, path: &str, keys: &[&str]) -> Option<EntitySelector> {
        let fields = self.mapping(value, keys, path)?.clone();
        let mut selector = EntitySelector::default();
        for (key, value) in &fields {
            let at = pointer(path, key);
            match key.as_str() {
                "kind" => selector.kind = self.kinds(value, &at),
                "name" => selector.name = self.globs(value, &at),
                "path" => selector.path = self.globs(value, &at),
                "id" => selector.id = self.globs(value, &at),
                "data" => selector.data = self.data(value, &at),
                "in" => match value.as_str() {
                    Some(name) if self.entity_names.contains(name) => selector.within = Some(name.to_owned()),
                    Some(name) => {
                        let known = list(&self.entity_names);
                        self.error(&at, &format!("Unknown entity selector `{name}`; the file declares {known}"));
                    }
                    None => self.error(&at, "Expected a selector's name"),
                },
                "not" => {
                    selector.not = self.entity_ref(value, &at).map(|not| match not {
                        Ref::Inline(inner) => Ref::Inline(inner),
                        named => named,
                    })
                }
                "where" => selector.predicate = self.expression(value, &at, ITEM),
                _ => {}
            }
        }
        Some(selector)
    }

    pub(super) fn relationship_selector(&mut self, value: &Value, path: &str, keys: &[&str]) -> Option<RelationshipSelector> {
        let fields = self.mapping(value, keys, path)?.clone();
        let mut selector = RelationshipSelector::default();
        for (key, value) in &fields {
            let at = pointer(path, key);
            match key.as_str() {
                "kind" => selector.kind = self.kinds(value, &at),
                "data" => selector.data = self.data(value, &at),
                "in" => match value.as_str() {
                    Some(name) if self.relationship_names.contains(name) => selector.within = Some(name.to_owned()),
                    Some(name) => {
                        let known = list(&self.relationship_names);
                        self.error(&at, &format!("Unknown relationship selector `{name}`; the file declares {known}"));
                    }
                    None => self.error(&at, "Expected a selector's name"),
                },
                "not" => selector.not = self.relationship_ref(value, &at),
                "where" => selector.predicate = self.expression(value, &at, RELATIONSHIP),
                _ => {}
            }
        }
        Some(selector)
    }

    pub(super) fn selection(&mut self, value: &Value, path: &str) -> Option<Selection> {
        let fields = self.mapping(value, &SELECTION_KEYS, path)?.clone();
        let mut selection = Selection::default();
        for (key, value) in &fields {
            let at = pointer(path, key);
            match key.as_str() {
                "from" => selection.from = self.entity_ref(value, &at),
                "to" => selection.to = self.entity_ref(value, &at),
                "via" => selection.via = self.relationship_ref(value, &at),
                _ => {}
            }
        }
        Some(selection)
    }
}

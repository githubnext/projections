//! Writing the typed model as JSON: each type lists its entries, which
//! serialize to exactly the JSON the protocol defines, so `to_json` and the
//! bytes written agree.

use crate::facts::{FactPath, PathStep, Unrecorded};
use crate::model::{
    Change, Comparison, Context, Datum, Entity, Evidence, Extraction, Fields, Group, ItemRef, LabelPart, Location, Number, Producer,
    Relationship, Reverse, Step,
};
use crate::volatility::{Declaration, Presentation, Tolerance, Variation, Varied};
use serde::ser::{Serialize, Serializer};
use serde_json::{Value, json};

/// A model value as JSON.
pub(crate) fn to_value(value: &impl Serialize) -> Value {
    serde_json::to_value(value).expect("the model encodes as JSON")
}

/// One entry's value.
enum Field<'a> {
    Text(&'a str),
    Bool(bool),
    Number(Number),
    Count(usize),
    Integer(u64),
    Fields(&'a Fields),
    Texts(&'a [String]),
    Names(&'a [&'static str]),
    Evidence(&'a [Evidence]),
    LabelParts(&'a [LabelPart]),
    Location(&'a Location),
    Declarations(&'a [Declaration]),
    Presentations(&'a [Presentation]),
    Tolerance(&'a Tolerance),
    Entities(&'a [Entity]),
    Relationships(&'a [Relationship]),
    Varied(&'a [Varied]),
    Context(&'a Context),
    Changes(&'a [Change]),
    Steps(&'a [Step]),
    Groups(&'a [Group]),
    Correspondence(&'a [(String, Vec<String>)]),
    Fluency(&'a [(&'static str, u32)]),
    FactPaths(&'a [FactPath]),
    Unrecorded(&'a [Unrecorded]),
    Path(&'a [PathStep]),
    Datum(&'a Datum),
    Object(Vec<Entry<'a>>),
}

/// A key and, when the entry is written, its value.
type Entry<'a> = (&'static str, Option<Field<'a>>);

impl Serialize for Field<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Field::Text(text) => serializer.serialize_str(text),
            Field::Bool(value) => serializer.serialize_bool(*value),
            Field::Number(number) => number.serialize(serializer),
            Field::Count(count) => serializer.serialize_u64(*count as u64),
            Field::Integer(integer) => serializer.serialize_u64(*integer),
            Field::Fields(fields) => serializer.collect_map(*fields),
            Field::Texts(texts) => serializer.collect_seq(*texts),
            Field::Names(names) => serializer.collect_seq(*names),
            Field::Evidence(evidence) => serializer.collect_seq(*evidence),
            Field::LabelParts(parts) => serializer.collect_seq(*parts),
            Field::Location(location) => location.serialize(serializer),
            Field::Declarations(declarations) => serializer.collect_seq(*declarations),
            Field::Presentations(declarations) => serializer.collect_seq(*declarations),
            Field::Tolerance(tolerance) => tolerance.serialize(serializer),
            Field::Entities(entities) => serializer.collect_seq(*entities),
            Field::Relationships(relationships) => serializer.collect_seq(*relationships),
            Field::Varied(varied) => serializer.collect_seq(*varied),
            Field::Context(context) => context.serialize(serializer),
            Field::Changes(changes) => serializer.collect_seq(*changes),
            Field::Steps(steps) => serializer.collect_seq(*steps),
            Field::Groups(groups) => serializer.collect_seq(*groups),
            Field::Correspondence(claims) => serializer.collect_map(claims.iter().map(|(id, claims)| (id, claims))),
            Field::Fluency(levels) => serializer.collect_map(levels.iter().map(|(name, level)| (name, level))),
            Field::FactPaths(paths) => serializer.collect_seq(*paths),
            Field::Unrecorded(unrecorded) => serializer.collect_seq(*unrecorded),
            Field::Path(steps) => serializer.collect_seq(*steps),
            Field::Datum(value) => value.serialize(serializer),
            Field::Object(entries) => object(serializer, entries),
        }
    }
}

/// The entries that are written, as an object.
fn object<'a, S: Serializer>(serializer: S, entries: &'a [Entry<'a>]) -> Result<S::Ok, S::Error> {
    serializer.collect_map(entries.iter().filter_map(|(key, value)| value.as_ref().map(|value| (*key, value))))
}

/// A list, written only when it has members.
fn nonempty<T>(list: &[T]) -> Option<&[T]> {
    (!list.is_empty()).then_some(list)
}

/// Implements `Serialize` as an object of the type's entries.
macro_rules! entries {
    ($type:ty, |$this:ident| $entries:expr) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let $this = self;
                object(serializer, &$entries)
            }
        }
    };
}

entries!(Location, |this| [
    ("line", Some(Field::Number(this.line))),
    ("column", this.column.map(Field::Number)),
]);

entries!(Evidence, |this| [
    ("kind", Some(Field::Text(&this.kind))),
    ("source", Some(Field::Text(&this.source))),
    ("location", this.location.as_ref().map(Field::Location)),
]);

entries!(LabelPart, |this| [
    ("text", Some(Field::Text(&this.text))),
    ("format", Some(Field::Text(this.format.name()))),
]);

entries!(ItemRef<'_>, |this| [
    ("id", Some(Field::Text(this.id))),
    ("kind", Some(Field::Text(this.kind))),
    ("label", this.label.map(Field::Text)),
    ("from", this.endpoints.map(|[from, _]| Field::Text(from))),
    ("to", this.endpoints.map(|[_, to]| Field::Text(to))),
    ("labelFormat", this.label_format.map(|format| Field::Text(format.name()))),
    ("labelParts", this.label_parts.map(Field::LabelParts)),
    ("data", Some(Field::Fields(this.data))),
    ("previousIds", this.previous_ids.map(Field::Texts)),
    ("evidence", this.evidence.map(Field::Evidence)),
    ("confidence", this.confidence.map(|confidence| Field::Text(confidence.name()))),
    ("unrecorded", nonempty(this.unrecorded).map(Field::FactPaths)),
]);

impl Serialize for PathStep {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            PathStep::Key(key) => serializer.serialize_str(key),
            PathStep::Index(index) => serializer.serialize_u64(*index as u64),
        }
    }
}

entries!(Unrecorded, |this| [
    ("path", Some(Field::Path(&this.path))),
    ("side", Some(Field::Text(this.side.name()))),
    ("value", Some(Field::Datum(&this.value))),
]);

impl ItemRef<'_> {
    /// The item as JSON, as its normalized extraction lists it.
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

impl Serialize for Entity {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.view().serialize(serializer)
    }
}

impl Serialize for Relationship {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.view().serialize(serializer)
    }
}

entries!(Tolerance, |this| [
    ("absolute", this.absolute.map(Field::Number)),
    ("relative", this.relative.map(Field::Number)),
    ("spread", this.spread.as_ref().map(|spread| Field::Text(spread.as_str()))),
    ("factor", this.factor.map(Field::Number)),
]);

entries!(Declaration, |this| [
    ("collection", Some(Field::Text(this.collection.name()))),
    ("kinds", this.kinds.as_deref().map(Field::Texts)),
    ("path", Some(Field::Text(this.path.as_str()))),
    ("generated", this.basis.as_ref().map(|_| Field::Bool(true))),
    ("basis", this.basis.as_ref().map(|basis| Field::Text(basis.as_str()))),
    ("tolerance", this.tolerance.as_ref().map(Field::Tolerance)),
]);

entries!(Presentation, |this| [
    ("collection", Some(Field::Text(this.collection.name()))),
    ("kinds", this.kinds.as_deref().map(Field::Texts)),
    ("field", Some(Field::Text(&this.field))),
]);

/// An extraction's `producer`, as an object.
fn producer(producer: &Producer) -> Field<'_> {
    Field::Object(vec![
        ("name", Some(Field::Text(&producer.name))),
        ("version", Some(Field::Text(&producer.version))),
    ])
}

/// An extraction's entries other than its items.
fn extraction_fields(this: &Extraction) -> [Entry<'_>; 13] {
    [
        ("protocolVersion", Some(Field::Number(this.protocol_version))),
        ("epoch", (this.epoch != 1).then_some(Field::Integer(this.epoch))),
        ("producer", this.producer.as_ref().map(producer)),
        ("schema", Some(Field::Text(this.schema))),
        ("vocabularies", nonempty(&this.vocabularies).map(Field::Names)),
        ("fluency", this.fluency.as_deref().map(Field::Fluency)),
        ("unrecorded", nonempty(&this.unrecorded).map(Field::FactPaths)),
        ("missingInputs", nonempty(&this.missing_inputs).map(Field::Texts)),
        ("presence", this.presence.map(|presence| Field::Text(presence.name()))),
        ("metadata", this.metadata.as_ref().map(Field::Fields)),
        ("volatile", nonempty(&this.volatile).map(Field::Declarations)),
        ("presentation", nonempty(&this.presentation).map(Field::Presentations)),
        ("correspondence", nonempty(&this.correspondence).map(Field::Correspondence)),
    ]
}

entries!(Extraction, |this| {
    let [
        protocol_version,
        epoch,
        producer,
        schema,
        vocabularies,
        fluency,
        unrecorded,
        missing_inputs,
        presence,
        metadata,
        volatile,
        presentation,
        correspondence,
    ] = extraction_fields(this);
    [
        protocol_version,
        epoch,
        producer,
        schema,
        vocabularies,
        fluency,
        unrecorded,
        missing_inputs,
        presence,
        metadata,
        volatile,
        presentation,
        correspondence,
        ("entities", Some(Field::Entities(&this.entities))),
        ("relationships", Some(Field::Relationships(&this.relationships))),
    ]
});

/// An extraction without its items.
struct ExtractionFields<'a>(&'a Extraction);

entries!(ExtractionFields<'_>, |this| extraction_fields(this.0));

impl Extraction {
    /// The normalized extraction as JSON.
    pub fn to_json(&self) -> Value {
        to_value(self)
    }

    /// The normalized extraction's fields other than `entities` and
    /// `relationships`, as JSON: what [`Extraction::to_json`] writes without
    /// building every item's JSON.
    pub fn fields_to_json(&self) -> Value {
        to_value(&ExtractionFields(self))
    }
}

entries!(Varied, |this| [
    ("path", Some(Field::Text(&this.path))),
    ("within", Some(Field::Bool(this.within))),
    ("reason", this.reason.as_deref().map(Field::Text)),
    ("generated", this.generated.then_some(Field::Bool(true))),
    ("because", nonempty(&this.because).map(Field::Texts)),
]);

impl Varied {
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

entries!(Change, |this| [
    ("id", Some(Field::Text(&this.id))),
    ("collection", Some(Field::Text(this.collection.name()))),
    ("before", Some(Field::Texts(&this.before))),
    ("after", Some(Field::Texts(&this.after))),
    ("status", Some(Field::Text(this.status.name()))),
    ("correspondence", Some(Field::Text(this.correspondence.name()))),
    ("varied", nonempty(&this.varied).map(Field::Varied)),
    ("unrecorded", nonempty(&this.unrecorded).map(Field::Unrecorded)),
    ("unrecordedOnly", this.unrecorded_only.then_some(Field::Bool(true))),
    ("summary", this.summary.as_deref().map(Field::Text)),
    ("context", this.context.as_ref().map(Field::Context)),
]);

entries!(Context, |this| [
    ("before", Some(Field::Texts(&this.before))),
    ("after", Some(Field::Texts(&this.after))),
    ("rules", nonempty(&this.rules).map(Field::Texts)),
]);

impl Change {
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

entries!(Step, |this| [
    ("changes", Some(Field::Texts(&this.changes))),
    ("kind", this.kind.map(|kind| Field::Text(kind.name()))),
    ("summary", this.summary.as_deref().map(Field::Text)),
]);

impl Step {
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

entries!(Group, |this| [
    ("id", Some(Field::Text(&this.id))),
    ("changes", Some(Field::Texts(&this.changes))),
    ("summary", this.summary.as_deref().map(Field::Text)),
]);

impl Group {
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

entries!(Comparison, |this| [
    ("protocolVersion", Some(Field::Count(0))),
    ("changes", Some(Field::Changes(&this.changes))),
    ("steps", Some(Field::Steps(&this.steps))),
    (
        "order",
        this.order.map(|reverse| Field::Object(vec![(
            "reverse",
            Some(Field::Text(match reverse {
                Reverse::Mirror => "mirror",
                Reverse::Explicit => "explicit",
            }))
        )]))
    ),
    ("reverseSteps", this.reverse_steps.as_deref().map(Field::Steps)),
    (
        "variation",
        this.variation.map(|counts| Field::Object(vec![
            ("within", Some(Field::Count(counts.within))),
            ("beyond", Some(Field::Count(counts.beyond))),
        ]))
    ),
    ("groups", this.groups.as_deref().map(Field::Groups)),
    ("metadata", this.metadata.as_ref().map(Field::Fields)),
]);

impl Comparison {
    pub fn to_json(&self) -> Value {
        to_value(self)
    }
}

impl Variation {
    pub fn to_json(&self) -> Value {
        json!({
            "equal": self.equal,
            "within": self.within.iter().map(|within| {
                let mut value = json!({
                    "collection": within.collection, "id": within.id, "path": within.path,
                });
                if within.generated {
                    value["generated"] = json!(true);
                }
                value
            }).collect::<Vec<_>>(),
            "beyond": self.beyond.iter().map(|beyond| {
                let mut value = json!({"path": beyond.path, "reason": beyond.reason});
                if beyond.generated {
                    value["generated"] = json!(true);
                }
                if !beyond.because.is_empty() {
                    value["because"] = json!(beyond.because);
                }
                if let Some(collection) = &beyond.collection {
                    value["collection"] = json!(collection);
                }
                if let Some(id) = &beyond.id {
                    value["id"] = json!(id);
                }
                value
            }).collect::<Vec<_>>(),
        })
    }
}

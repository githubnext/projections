//! The fact tree's helpers, over records of their own: the rules hold too few kinds of fact to reach every shape.

use super::{has_facts, highest};
use crate::data_rules::{Fact, FactDefault, Field, FieldType, Record};
use crate::model::Datum;

const fn plain(name: &'static str, field_type: FieldType) -> Field {
    Field {
        name,
        field_type,
        required: false,
        presentation: false,
        fact: None,
    }
}

const MEMBER: Record = Record {
    name: "member",
    fields: &[plain("name", FieldType::String), plain("sealed", FieldType::Boolean).since(5)],
};

const LISTED: Record = Record {
    name: "listed",
    fields: &[plain("members", FieldType::Array(&FieldType::Record(&MEMBER)))],
};

#[test]
fn the_highest_level_reaches_facts_in_lists_of_records() {
    let fields = [
        plain("listed", FieldType::Record(&LISTED)),
        plain("kind", FieldType::String).since(2),
    ];
    assert_eq!(highest(&fields), 5);
    assert_eq!(highest(&[plain("kind", FieldType::String)]), 0);
}

#[test]
fn only_records_and_lists_of_them_hold_facts() {
    assert!(has_facts(FieldType::Record(&LISTED)));
    assert!(has_facts(FieldType::Array(&FieldType::Record(&MEMBER))));
    assert!(!has_facts(FieldType::Boolean));
    assert!(!has_facts(FieldType::Array(&FieldType::String)));
    const NONE: Record = Record {
        name: "none",
        fields: &[plain("name", FieldType::String)],
    };
    assert!(!has_facts(FieldType::Record(&NONE)));
}

#[test]
fn a_field_becomes_a_fact_with_or_without_a_default() {
    let fact = plain("sealed", FieldType::Boolean).since(4);
    assert_eq!(fact.fact, Some(Fact { since: 4, default: None }));
    let defaulted = fact.or(FactDefault::Bool(false));
    assert_eq!(
        defaulted.fact,
        Some(Fact {
            since: 4,
            default: Some(FactDefault::Bool(false))
        })
    );
}

#[test]
#[should_panic(expected = "only a fact has a default")]
fn only_a_fact_has_a_default() {
    let _ = plain("sealed", FieldType::Boolean).or(FactDefault::Bool(false));
}

#[test]
fn a_default_is_its_value_and_nothing_else() {
    let cases = [
        (FactDefault::None, Datum::Null, Datum::Bool(false)),
        (FactDefault::Bool(false), Datum::Bool(false), Datum::Bool(true)),
        (
            FactDefault::Text("value"),
            Datum::String("value".to_owned()),
            Datum::String("ref".to_owned()),
        ),
        (FactDefault::EmptyList, Datum::Array(Vec::new()), Datum::Array(vec![Datum::Null])),
        (
            FactDefault::EmptyObject,
            Datum::Object(Default::default()),
            Datum::Object([("a".to_owned(), Datum::Null)].into_iter().collect()),
        ),
    ];
    for (default, is, isnt) in cases {
        assert_eq!(default.to_datum(), is);
        assert!(default.is(&is));
        assert!(!default.is(&isnt));
    }
    for default in [
        FactDefault::Bool(false),
        FactDefault::Text("value"),
        FactDefault::EmptyList,
        FactDefault::EmptyObject,
    ] {
        assert!(!default.is(&Datum::Null));
    }
}

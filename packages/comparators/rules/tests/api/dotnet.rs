//! .NET: binary and source compatibility of assemblies.

use crate::testing::{api, classify_pair, entity, kinds, member, verdict};
use serde_json::{Value, json};

const ASM: &str = "api:Lib";

fn assembly() -> Value {
    let mut assembly = entity(ASM, "assembly", "assembly Lib", json!({}));
    assembly["data"].as_object_mut().unwrap().remove("contract");
    assembly
}

/// `facts` with `overrides`.
fn with(mut facts: Value, overrides: Value) -> Value {
    facts.as_object_mut().unwrap().extend(overrides.as_object().unwrap().clone());
    facts
}

fn class(id: &str, contract: Value) -> Value {
    let facts = with(json!({"declaration": "class", "term": "class"}), contract);
    member(id, ASM, "type", &format!("public class {id}"), facts)
}

/// A method's one signature.
fn signature(returns: &str, parameters: Value) -> Value {
    json!([{"parameters": parameters, "returns": {"text": returns}}])
}

fn method(id: &str, parent: &str, contract: Value) -> Value {
    let facts = with(
        json!({"declaration": "method", "term": "method", "signatures": signature("void", json!([]))}),
        contract,
    );
    let signature = format!("{} {id}", facts["signatures"][0]["returns"]["text"].as_str().unwrap());
    member(id, parent, "method", &signature, facts)
}

/// A parameter of type `int`.
fn int(name: &str, optional: bool) -> Value {
    json!({"name": name, "type": {"text": "int"}, "optional": optional, "variadic": false})
}

fn pair(before: Vec<Value>, after: Vec<Value>) -> Value {
    let with = |mut entities: Vec<Value>| {
        entities.insert(0, assembly());
        api("dotnet", entities)
    };
    classify_pair(&with(before), &with(after), json!({}))
}

fn field_in_struct(signature: &str, native: Value) -> Vec<Value> {
    vec![
        member(
            "T:A",
            ASM,
            "type",
            "public struct A",
            json!({"declaration": "struct", "term": "struct"}),
        ),
        member(
            "F:A.F",
            "T:A",
            "field",
            signature,
            json!({"declaration": "field", "term": "field", "type": {"text": "int"}, "native": native}),
        ),
    ]
}

#[test]
fn class_static_and_constant_fields_have_known_value_storage() {
    let value = field_in_struct("public int F", json!({"fieldRefKind": "value"}));
    let byref = field_in_struct("public ref int F", json!({"fieldRefKind": "ref"}));
    let mut class_field = field_in_struct("public int F", json!({}));
    class_field[0] = class("T:A", json!({}));
    // Neither side records a reference kind, but the old signature records the reference.
    let legacy = field_in_struct("public ref int F", json!({}));
    for (a, b) in [(legacy.clone(), class_field.clone()), (class_field.clone(), legacy.clone())] {
        assert_eq!(verdict(&pair(a, b), "F:A.F").1, ["CP0002"]);
    }
    for (a, b) in [(class_field.clone(), value.clone()), (value.clone(), class_field.clone())] {
        assert_eq!(verdict(&pair(a, b), "F:A.F").0, "compatible");
    }
    for (a, b) in [(class_field.clone(), byref.clone()), (byref.clone(), class_field)] {
        assert_eq!(verdict(&pair(a, b), "F:A.F").1, ["CP0002"]);
    }

    let mut static_field = field_in_struct("public static int F", json!({}));
    static_field[1]["data"]["contract"]["static"] = json!(true);
    let mut constant = field_in_struct("public const int F = 1", json!({}));
    constant[1]["data"]["contract"] = with(
        constant[1]["data"]["contract"].clone(),
        json!({"declaration": "constant", "term": "const", "static": true, "value": "1"}),
    );
    for field in [static_field, constant] {
        for (a, b) in [(field.clone(), legacy.clone()), (legacy.clone(), field.clone())] {
            let comparison = pair(a, b);
            let findings = comparison["metadata"]["compatibility"]["changes"]["F:A.F"]["findings"]
                .as_array()
                .unwrap();
            assert_eq!(findings.len(), 2);
            for rule in ["static", "CP0002"] {
                assert!(findings.iter().any(|f| f["rule"] == rule && f["level"] == "breaking"));
            }
        }
        for (target, count) in [(value.clone(), 1), (byref.clone(), 2)] {
            for (a, b) in [(field.clone(), target.clone()), (target, field.clone())] {
                // The static break can hide an extra unknown in the overall verdict.
                let comparison = pair(a, b);
                let findings = comparison["metadata"]["compatibility"]["changes"]["F:A.F"]["findings"]
                    .as_array()
                    .unwrap();
                assert_eq!(findings.len(), count, "{findings:?}");
                assert!(findings.iter().all(|f| f["level"] == "breaking"));
                assert!(findings.iter().any(|f| f["rule"] == "static"));
                assert_eq!(findings.iter().any(|f| f["rule"] == "CP0002"), count == 2);
            }
        }
    }
}

#[test]
fn field_ref_kind_from_older_signatures() {
    for (signature, storage) in [
        ("public System.Int32 A.F", "value"),
        ("public delegate*<ref int, void> A.F", "value"),
        ("public ref int A.F", "ref"),
        ("public ref readonly int A.F", "ref readonly"),
        ("public readonly ref int A.F", "ref"),
        ("public readonly ref readonly int A.F", "ref readonly"),
    ] {
        let old = field_in_struct(signature, json!({}));
        let new = field_in_struct(signature, json!({"fieldRefKind": storage}));
        assert_eq!(verdict(&pair(old.clone(), new.clone()), "F:A.F").0, "compatible");
        assert_eq!(verdict(&pair(new, old), "F:A.F").0, "compatible");
    }
    let previous = field_in_struct("public ref int F", json!({}));
    let enriched = field_in_struct("public ref int F", json!({"fieldRefKind":"ref", "placed":{"type":"int"}}));
    assert_eq!(verdict(&pair(previous.clone(), enriched.clone()), "F:A.F").0, "compatible");
    assert_eq!(verdict(&pair(enriched, previous), "F:A.F").0, "compatible");
    let missing = field_in_struct("", json!({}));
    let known = field_in_struct("public ref int F", json!({"fieldRefKind": "ref"}));
    assert_eq!(verdict(&pair(missing.clone(), known.clone()), "F:A.F").0, "unknown");
    assert_eq!(verdict(&pair(known, missing), "F:A.F").0, "unknown");
    let legacy = field_in_struct("public ref int F", json!({}));
    let legacy_ro = field_in_struct("public ref readonly int F", json!({}));
    assert_eq!(kinds(&pair(legacy, legacy_ro), "F:A.F"), ["source"]);
}

#[test]
fn field_ref_kind_requires_two_known_sides() {
    let old = field_in_struct("public int F", json!({}));
    let new = field_in_struct("public ref int F", json!({"fieldRefKind": "ref"}));
    for (a, b) in [(old.clone(), new.clone()), (new.clone(), old)] {
        assert_eq!(kinds(&pair(a, b), "F:A.F"), ["binary", "source"]);
    }
    let value = field_in_struct("public int F", json!({"fieldRefKind": "value"}));
    assert_eq!(kinds(&pair(value.clone(), new.clone()), "F:A.F"), ["binary", "source"]);
    assert_eq!(kinds(&pair(new.clone(), value), "F:A.F"), ["binary", "source"]);
    let restricted = field_in_struct("public ref readonly int F", json!({"fieldRefKind": "ref readonly"}));
    assert_eq!(kinds(&pair(new.clone(), restricted.clone()), "F:A.F"), ["source"]);
    assert_eq!(kinds(&pair(restricted.clone(), new.clone()), "F:A.F"), ["source"]);

    // The two fields of the original Refs probe differ only in whether they can be rebound.
    let fixed = |mut entities: Vec<Value>| {
        entities[1]["data"]["contract"]["readonly"] = json!(true);
        entities
    };
    assert_eq!(verdict(&pair(restricted.clone(), fixed(new.clone())), "F:A.F").1, ["readonly"]);
    assert_eq!(verdict(&pair(fixed(restricted.clone()), new.clone()), "F:A.F").0, "compatible");
    assert_eq!(
        verdict(&pair(fixed(restricted.clone()), fixed(new.clone())), "F:A.F").0,
        "compatible"
    );
    assert_eq!(kinds(&pair(fixed(new.clone()), fixed(restricted)), "F:A.F"), ["source"]);
    assert_eq!(verdict(&pair(new.clone(), fixed(new)), "F:A.F").1, ["readonly"]);
}

#[test]
fn removals_break_binaries_and_sources() {
    let comparison = pair(
        vec![
            class("T:A", json!({})),
            method("M:A.Run", "T:A", json!({})),
            class("T:B", json!({})),
        ],
        vec![class("T:B", json!({}))],
    );
    assert_eq!(verdict(&comparison, "T:A").0, "breaking");
    assert_eq!(kinds(&comparison, "T:A"), ["binary", "source"]);
    assert_eq!(verdict(&comparison, "M:A.Run").2, "`Run` was removed with `A`");
}

#[test]
fn abstract_members_break_inheritable_types_only() {
    let before = vec![
        class("T:Open", json!({"abstract": true})),
        class("T:Closed", json!({"sealed": true, "native": {"sealed": true}})),
    ];
    let after = vec![
        class("T:Open", json!({"abstract": true})),
        method("M:Open.Run", "T:Open", json!({"abstract": true})),
        class("T:Closed", json!({"sealed": true, "native": {"sealed": true}})),
        method("M:Closed.Run", "T:Closed", json!({})),
    ];
    let comparison = pair(before, after);
    assert_eq!(verdict(&comparison, "M:Open.Run").1, ["CP0005"]);
    assert_eq!(verdict(&comparison, "M:Closed.Run").0, "additive");
}

#[test]
fn interface_members_without_default_implementations_break() {
    let interface = |id| class(id, json!({"declaration": "interface", "term": "interface", "abstract": true}));
    let comparison = pair(
        vec![interface("T:IStore")],
        vec![
            interface("T:IStore"),
            method("M:IStore.Get", "T:IStore", json!({"abstract": true})),
            method("M:IStore.Describe", "T:IStore", json!({"native": {"virtual": true}})),
        ],
    );
    let (level, rules, reason) = verdict(&comparison, "M:IStore.Get");
    assert_eq!((level.as_str(), rules), ("breaking", vec!["CP0006".to_owned()]));
    assert_eq!(reason, "`Get` was added to interface `IStore` without a default implementation");
    assert_eq!(verdict(&comparison, "M:IStore.Describe").0, "additive");
}

/// Base types (`extends`) and interfaces (`implements`).
fn supertypes(bases: &[&str], interfaces: &[&str]) -> Value {
    let of = |relation: &str, types: &[&str]| -> Vec<Value> { types.iter().map(|t| json!({"relation": relation, "type": t})).collect() };
    json!([of("extends", bases), of("implements", interfaces)].concat())
}

/// An enum's facts, with its underlying type.
fn enumeration(underlying: &str) -> Value {
    json!({"declaration": "enum", "term": "enum", "underlying": underlying, "sealed": true, "native": {"sealed": true}})
}

#[test]
fn type_rules_cover_sealing_hierarchy_and_enums() {
    let comparison = pair(
        vec![
            class(
                "T:A",
                json!({"supertypes": supertypes(&["Base", "Root"], &["IDisposable", "IOld"])}),
            ),
            class("T:E", enumeration("int")),
        ],
        vec![
            class(
                "T:A",
                json!({"sealed": true, "native": {"sealed": true},
                    "supertypes": supertypes(&["Root"], &["IDisposable", "INew"])}),
            ),
            class("T:E", enumeration("long")),
        ],
    );
    let (level, rules, reason) = verdict(&comparison, "T:A");
    assert_eq!(level, "breaking");
    assert_eq!(rules, ["CP0009", "CP0007", "CP0008"]);
    assert_eq!(
        reason,
        "Became `sealed`; it can no longer be inherited; No longer derives from `Base`; No longer implements `IOld`"
    );
    assert_eq!(verdict(&comparison, "T:E").1, ["CP0010"]);
}

#[test]
fn member_rules_cover_types_names_virtuality_and_values() {
    let field = |id: &str, value: i64, parent: &str| {
        let (declaration, term) = if parent == "T:E" {
            ("variant", "enum member")
        } else {
            ("constant", "const")
        };
        member(
            id,
            parent,
            "field",
            "",
            json!({"declaration": declaration, "term": term, "type": {"text": "int"}, "value": value.to_string()}),
        )
    };
    let comparison = pair(
        vec![
            class("T:A", json!({})),
            method("M:A.Get", "T:A", json!({"signatures": signature("string", json!([]))})),
            method(
                "M:A.Run(System.Int32)",
                "T:A",
                json!({"native": {"virtual": true}, "signatures": signature("void", json!([int("count", false)]))}),
            ),
            method("M:A.Hidden", "T:A", json!({})),
            class("T:E", json!({"declaration": "enum", "term": "enum", "sealed": true})),
            field("F:E.One", 1, "T:E"),
            field("F:A.Limit", 10, "T:A"),
        ],
        vec![
            class("T:A", json!({})),
            method(
                "M:A.Get",
                "T:A",
                json!({"signatures": signature("System.Threading.Tasks.Task<string>", json!([]))}),
            ),
            method(
                "M:A.Run(System.Int32)",
                "T:A",
                json!({"signatures": signature("void", json!([with(int("times", true), json!({"default": "1"}))]))}),
            ),
            method("M:A.Hidden", "T:A", json!({"visibility": "protected"})),
            class("T:E", json!({"declaration": "enum", "term": "enum", "sealed": true})),
            field("F:E.One", 2, "T:E"),
            field("F:A.Limit", 20, "T:A"),
        ],
    );
    assert_eq!(
        verdict(&comparison, "M:A.Get"),
        (
            "breaking".into(),
            vec!["CP0002".into()],
            "Return type changed from `string` to `System.Threading.Tasks.Task<string>`".into()
        )
    );
    let (_, rules, _) = verdict(&comparison, "M:A.Run(System.Int32)");
    assert_eq!(rules, ["CP0017", "CP0012"]);
    assert_eq!(kinds(&comparison, "M:A.Run(System.Int32)"), ["binary", "source"]);
    assert_eq!(verdict(&comparison, "M:A.Hidden").1, ["CP0019"]);
    assert_eq!(verdict(&comparison, "F:E.One").1, ["CP0011"]);
    assert_eq!(kinds(&comparison, "F:E.One"), ["binary"]);
    assert_eq!(verdict(&comparison, "F:A.Limit").1, ["constant-value"]);
}

#[test]
fn strict_mode_only_changes_and_annotations_are_compatible() {
    let comparison = pair(
        vec![
            class("T:A", json!({})),
            method("M:A.Run", "T:A", json!({"visibility": "protected"})),
            method("M:A.Name", "T:A", json!({"signatures": signature("string", json!([]))})),
        ],
        vec![
            class("T:A", json!({})),
            method("M:A.Run", "T:A", json!({"native": {"virtual": true}})),
            {
                let mut annotated = method("M:A.Name", "T:A", json!({"signatures": signature("string", json!([]))}));
                annotated["data"]["signature"] = json!("string? M:A.Name");
                annotated
            },
        ],
    );
    assert_eq!(verdict(&comparison, "M:A.Run").1, ["CP0020", "CP0013"]);
    assert_eq!(verdict(&comparison, "M:A.Run").0, "compatible");
    assert_eq!(
        verdict(&comparison, "M:A.Name"),
        (
            "compatible".into(),
            vec!["annotations".into()],
            "Only nullable annotations or formatting changed".into()
        )
    );
}

#[test]
fn attributes_accessors_and_constraints() {
    let property = |access: Value, attributes: Value| {
        member(
            "P:A.Name",
            "T:A",
            "property",
            "string Name",
            json!({"declaration": "property", "term": "property", "type": {"text": "string"},
                "access": access, "attributes": attributes}),
        )
    };
    let generic = |constraints: Value| {
        method(
            "M:A.Make``1",
            "T:A",
            json!({"signatures": [{"parameters": [], "returns": {"text": "void"},
                "typeParameters": [{"name": "T", "constraints": constraints}]}]}),
        )
    };
    let comparison = pair(
        vec![
            class("T:A", json!({})),
            property(
                json!({"read": "public", "write": "public"}),
                json!(["System.ObsoleteAttribute(\"old\")", "Lib.TagAttribute"]),
            ),
            generic(json!(["class"])),
        ],
        vec![
            class("T:A", json!({})),
            property(
                json!({"read": "public", "init": "public"}),
                json!(["System.ObsoleteAttribute(\"new\")"]),
            ),
            generic(json!(["class", "new()"])),
        ],
    );
    let (level, rules, _) = verdict(&comparison, "P:A.Name");
    assert_eq!(level, "breaking");
    assert_eq!(rules, ["accessor", "CP0015", "CP0014"]);
    let (_, rules, reason) = verdict(&comparison, "M:A.Make``1");
    assert_eq!(rules, ["CP0021"]);
    assert_eq!(reason, "Type parameter `T` gained the constraint `new()`");
}

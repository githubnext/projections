use super::FactDefault::{EmptyList, EmptyObject, None as NONE};
use super::FieldType::*;
use super::{FactDefault, FieldType, Record, field};

/// Absent means false.
const FALSE: FactDefault = FactDefault::Bool(false);

// `api/v0`'s fluency levels, each named for the release whose built-ins first recorded its facts (`apiFluency` in
// packages/schemas/src/constants.ts): what every release recorded; a TypeScript constant's `value`; top-level
// `typeParameters`, a union constituent's `array` and `printed`.
pub(super) const INITIAL: u32 = 1;
const RELEASE_0_5: u32 = 2;
const RELEASE_0_11: u32 = 3;

const VISIBILITY: FieldType = Enum(&["public", "protected"]);

const CONSTITUENT: Record = Record {
    name: "constituent",
    fields: &[
        field("text", String, true),
        field("primitive", String, false),
        field("array", Enum(&["mutable", "readonly"]), false).since(RELEASE_0_11).or(NONE),
    ],
};

const TYPE_REF: Record = Record {
    name: "typeRef",
    fields: &[field("text", String, true), field("union", Array(&Record(&CONSTITUENT)), false)],
};

const TYPE_PARAMETER: Record = Record {
    name: "typeParameter",
    fields: &[
        field("name", String, true),
        field("constraints", Strings, true),
        field("default", String, false),
        field("type", String, false),
    ],
};

const ACCESS: Record = Record {
    name: "access",
    fields: &[
        field("read", VISIBILITY, false),
        field("write", VISIBILITY, false),
        field("init", VISIBILITY, false),
    ],
};

const PARAMETER: Record = Record {
    name: "parameter",
    fields: &[
        field("name", String, true),
        field("type", Record(&TYPE_REF), true),
        field("optional", Boolean, true),
        field("variadic", Boolean, true),
        field("default", String, false),
        field("passing", Enum(&["value", "ref", "out", "in", "ref readonly"]), true),
        field("attributes", Strings, false),
    ],
};

const SIGNATURE: Record = Record {
    name: "signature",
    fields: &[
        field("parameters", Array(&Record(&PARAMETER)), true),
        field("returns", Record(&TYPE_REF), true),
        field("returnAttributes", Strings, false),
        field("typeParameters", Array(&Record(&TYPE_PARAMETER)), false),
    ],
};

const SUPERTYPE: Record = Record {
    name: "supertype",
    fields: &[
        field("relation", Enum(&["extends", "implements"]), true),
        field("type", String, true),
    ],
};

/// The kinds of declaration (`apiDeclarations`).
pub const DECLARATIONS: &[&str] = &[
    "package",
    "module",
    "class",
    "struct",
    "union",
    "enum",
    "interface",
    "alias",
    "type",
    "function",
    "method",
    "constructor",
    "property",
    "field",
    "variant",
    "constant",
    "variable",
    "event",
    "index",
    "call",
    "construct",
    "associated-type",
    "implementation",
    "re-export",
    "macro",
];

pub const CONTRACT: Record = Record {
    name: "contract",
    fields: &[
        field("declaration", Enum(DECLARATIONS), true).since(INITIAL),
        field("term", Text, true).since(INITIAL),
        field("visibility", VISIBILITY, true).since(INITIAL),
        field("static", Boolean, false).since(INITIAL).or(FALSE),
        field("abstract", Boolean, false).since(INITIAL).or(FALSE),
        field("sealed", Boolean, false).since(INITIAL).or(FALSE),
        field("readonly", Boolean, false).since(INITIAL).or(FALSE),
        field("required", Boolean, false).since(INITIAL).or(FALSE),
        field("optional", Boolean, false).since(INITIAL).or(FALSE),
        field("nonExhaustive", Boolean, false).since(INITIAL).or(FALSE),
        field("hiddenMembers", Boolean, false).since(INITIAL).or(FALSE),
        field("type", Record(&TYPE_REF), false).since(INITIAL).or(NONE),
        field("value", String, false).since(RELEASE_0_5).or(NONE),
        field("underlying", String, false).since(INITIAL).or(NONE),
        field("source", String, false).since(INITIAL).or(NONE),
        field("access", Record(&ACCESS), false).since(INITIAL).or(EmptyObject),
        field("attributes", Strings, false).since(INITIAL).or(EmptyList),
        field("signatures", Array(&Record(&SIGNATURE)), false).since(INITIAL).or(EmptyList),
        field("typeParameters", Array(&Record(&TYPE_PARAMETER)), false)
            .since(RELEASE_0_11)
            .or(EmptyList),
        field("supertypes", Array(&Record(&SUPERTYPE)), false).since(INITIAL).or(EmptyList),
        field("constraints", Strings, false).since(INITIAL).or(EmptyList),
        field("printed", String, false).since(RELEASE_0_11),
        field("native", Object, false).since(INITIAL).or(EmptyObject),
    ],
};

/// What a fragment of a declaration's written form is (`writtenKinds`).
pub const WRITTEN_KINDS: &[&str] = &[
    "keyword",
    "name",
    "parameter",
    "label",
    "receiver",
    "type",
    "literal",
    "operator",
    "separator",
];

/// One fragment of a declaration as its language writes it (`apiWritten`).
pub const WRITTEN_FRAGMENT: Record = Record {
    name: "writtenFragment",
    fields: &[
        field("text", String, true),
        field("of", String, false),
        field("kind", Enum(WRITTEN_KINDS), false),
    ],
};

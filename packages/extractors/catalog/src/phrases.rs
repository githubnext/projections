//! The phrases built-in extractors' relationship fields read in on a diff card ([`FIELD_PHRASES`]).

/// A requirement: the range or constraint a dependency declares for what it depends on, which the relationship's
/// `version` holds (`^5.1.0`, `>=24`, `~> 1.0`, `v1.2.3` in a `go.mod` `require`).
const REQUIRES: &str = "requires";

/// One relationship kind's field and the phrase it reads in, `(kind, field, phrase)`.
pub type FieldPhrase = (&'static str, &'static str, &'static str);

/// The phrases a built-in extractor's relationships read in, `(kind, field, phrase)` per extractor: the default
/// `presentation.kinds.<kind>.fields.<field>.phrase` of a definition that names the extractor and declares none, so a
/// diff card reads a changed field as the card it comes from, the phrase and the change: `@acme/web requires ^5.1.0 →
/// ^5.2.0`. Each phrase says what the field holds in that ecosystem: a declared requirement is `requires`, and a
/// version a lockfile resolved (`resolved`) has none. Extractors not listed, and kinds and fields not named, have
/// none: Cargo's, NuGet's, Swift's and Xcode's dependencies carry no requirement, and a card names their fields as
/// written.
pub const FIELD_PHRASES: &[(&str, &[FieldPhrase])] = &[
    // npm, pnpm, Yarn and Bun: the range a manifest declares in each dependency field.
    (
        "workspace-dependencies",
        &[
            ("dependencies", "version", REQUIRES),
            ("devDependencies", "version", REQUIRES),
            ("peerDependencies", "version", REQUIRES),
            ("optionalDependencies", "version", REQUIRES),
        ],
    ),
    // A PEP 508 requirement's specifier, from a project's dependencies, groups and extras or a requirements file.
    (
        "python-dependencies",
        &[
            ("dependencies", "version", REQUIRES),
            ("devDependencies", "version", REQUIRES),
            ("optionalDependencies", "version", REQUIRES),
        ],
    ),
    // `require` and `require-dev` constraints; a project `replace`s another at a constraint of its own.
    (
        "composer-dependencies",
        &[
            ("depends-on", "version", REQUIRES),
            ("devDependencies", "version", REQUIRES),
            ("replaces", "version", "replaces"),
        ],
    ),
    // A `go.mod` `require` directive's minimum version.
    ("go-dependencies", &[("depends-on", "version", REQUIRES)]),
    // A Gemfile's, gemspec's or lockfile's requirement (`= 7.1.4`, `~> 1.2`).
    (
        "bundler-dependencies",
        &[("depends-on", "version", REQUIRES), ("devDependencies", "version", REQUIRES)],
    ),
    // A `mix.exs` or `mix.lock` requirement (`~> 1.0`).
    ("mix-dependencies", &[("depends-on", "version", REQUIRES)]),
];

/// The default field phrases of the built-in extractor `id`, `(kind, field, phrase)` ([`FIELD_PHRASES`]); empty when it
/// has none.
pub fn field_phrases(id: &str) -> &'static [FieldPhrase] {
    FIELD_PHRASES
        .iter()
        .find(|(extractor, _)| *extractor == id)
        .map_or(&[], |(_, phrases)| phrases)
}

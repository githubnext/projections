//! The built-ins that read a copy of the revision with no links in it, on the operating systems whose runtime can't
//! refuse a link itself.

use serde_json::Value;

/// The built-ins whose runtime can't read the revision's files on disk without following a link on these operating
/// systems (`linux`, `macos`, `windows`, as `extractor.linkFree` names them): on those, wherever the revision is on disk,
/// the runner gives each a copy with no links in it, as it does for a definition's `extractor.linkFree`
/// (`.decisions/0218-declared-paths-stay-in-the-repository.md`). A built-in in PHP reads one on macOS and Windows,
/// where PHP can't tell a file it opened from one a link led to (`packages/extractors/sdk-php/README.md`); one in Swift
/// on Windows, where Foundation has no open that refuses a link
/// (`packages/extractors/sdk-swift/README.md#why-it-is-built-this-way`). One in TypeScript reads one on Windows, where
/// Node can't open a file relative to its folder, so a junction swapped in during a read couldn't otherwise be ruled
/// out. A built-in in Elixir reads one on every operating system, since Erlang can't open a file without following a
/// link at some component of its path (`packages/extractors/sdk-elixir/README.md`). One in Java reads one on macOS and
/// Windows, where the Java SDK reads without following links only from Java 22, and the machine's Java may be 17 to 21.
/// Each entry also says, given the definition's inputs, whether its runtime reads the revision at all: `jpa-schema` and
/// `prisma-schema` read a snapshot in Rust, with no copy.
pub(crate) const LINK_FREE: &[(&str, &[&str], ReadsWithRuntime)] = &[
    ("nestjs-routes", &["windows"], always),
    (
        projections_extractor_prisma_schema::ID,
        &["windows"],
        projections_extractor_prisma_schema::reads_with_node,
    ),
    (projections_extractor_drizzle_schema::ID, &["windows"], always),
    (projections_extractor_ecto_schema::ID, &["linux", "macos", "windows"], always),
    (projections_extractor_phoenix_routes::ID, &["linux", "macos", "windows"], always),
    ("php-public-api", &["macos", "windows"], always),
    ("laravel-schema", &["macos", "windows"], always),
    ("laravel-routes", &["macos", "windows"], always),
    (
        projections_extractor_jpa_schema::ID,
        &["macos", "windows"],
        projections_extractor_jpa_schema::runs_program,
    ),
    (
        "swift-public-api",
        &["windows"],
        projections_extractor_swift_public_api::reads_revision,
    ),
];

/// For a built-in whose runtime reads the revision whatever its inputs.
fn always(_inputs: &Value) -> bool {
    true
}

/// Whether a built-in's runtime reads the revision's files, given its inputs.
type ReadsWithRuntime = fn(&Value) -> bool;

/// The operating systems on which the built-in extractor `id`, with `inputs`, reads the revision's files from a copy
/// with no links in it ([`LINK_FREE`]'s entry, when its runtime reads them with these inputs); none for any other.
pub fn link_free(id: &str, inputs: &Value) -> &'static [&'static str] {
    LINK_FREE
        .iter()
        .find(|(listed, _, reads)| *listed == id && reads(inputs))
        .map_or(&[], |(_, systems, _)| systems)
}

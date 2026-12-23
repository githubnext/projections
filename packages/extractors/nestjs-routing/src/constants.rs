//! The library's limits, and the words it reads.

/// How many characters of an unresolved declaration's first line its label shows: enough to tell which call it is,
/// while a long object literal written on one line doesn't fill the row.
pub const MAX_LABEL_CHARS: usize = 80;

/// How deep brackets and template literal substitutions may nest in a file. Reading them recurses, so deeper nesting
/// (generated or hostile source, never a controller) makes the file unread, with a warning, rather than overflow the
/// stack.
pub const MAX_NESTING: usize = 256;

/// How many tokens type arguments (`create<NestExpressApplication>(…)`) may span before a `<` is taken for a
/// comparison: a `<` that nothing closes is then never searched past this many tokens.
pub const MAX_TYPE_ARGUMENT_TOKENS: usize = 256;

/// The methods of an application that configure its routes: a call to one counts unless it is proven to be on none.
pub const CONFIGURES: [&str; 2] = ["setGlobalPrefix", "enableVersioning"];

/// Words before `(` that begin a statement or expression rather than name a function or method.
pub const HEADS: [&str; 15] = [
    "if", "for", "while", "switch", "catch", "with", "function", "return", "await", "typeof", "new", "yield", "void", "in", "of",
];

/// How many references a path is followed through to the strings it is built from: each import, re-export and
/// substitution, and each `const` or enum member whose value names another. A path deeper than this stays computed.
pub const MAX_REFERENCES: usize = 16;

/// How many `extends` a tsconfig's `compilerOptions.paths` and `baseUrl` are inherited through.
pub const MAX_TSCONFIG_EXTENDS: usize = 8;

/// What a module specifier without an extension may name, after its path, in the order tried: TypeScript source, then
/// a folder's index.
pub const MODULE_FILES: [&str; 6] = [".ts", ".mts", ".cts", "/index.ts", "/index.mts", "/index.cts"];

/// The JavaScript extensions an ECMAScript module's specifier names its TypeScript source by (`./paths.js`), and that
/// source's.
pub const SCRIPT_EXTENSIONS: [(&str, &str); 3] = [(".js", ".ts"), (".mjs", ".mts"), (".cjs", ".cts")];

/// The tsconfig whose `compilerOptions.paths` and `baseUrl` resolve a file's module specifiers: the nearest one in its
/// directory or a directory above it.
pub const TSCONFIG: &str = "tsconfig.json";

/// How many characters a value built from static values may have: far more than any route's path, so a template that
/// repeats another (`${A}${A}…`, nested) stays computed rather than grows without bound.
pub const MAX_VALUE_CHARS: usize = 2048;

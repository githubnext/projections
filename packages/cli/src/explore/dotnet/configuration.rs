//! The configuration an application requires just to build its host, read from its sources, and the placeholder
//! values `dotnet-di` proposes for it (`inputs.appConfiguration`): eShop's WebApp throws unless `IdentityUrl` and
//! `CallBackUrl` are configured, which its Aspire AppHost supplies at run time, so without them it fails on every
//! revision. The host is never started, so placeholders only have to get past the application's own checks.
//!
//! Reads are matched in the code with its comments and literals blanked ([`super::super::efcore::code`]), so a
//! commented-out read or one inside a string is never one, and a read may span lines; each key is the literal at the
//! blanked place in the source.

use std::collections::BTreeMap;
use std::path::Path;

mod declarations;
mod evidence;
mod sections;
mod uses;

use sections::{RECEIVER_DEPTH, Receiver, SECTION_SEPARATOR, receiver};

/// A call that reads a configuration key and throws when it is missing, whatever follows it: `GetRequiredValue("Key")`
/// (an extension many applications declare, eShop's included).
const REQUIRED_CALL: &str = "GetRequiredValue";

/// Reads of a configuration key that a `?? throw` right after them makes required: `GetValue<T>("Key")` and
/// `GetConnectionString("Name")`, whose key is under `ConnectionStrings`; an indexer (`configuration["Key"]`) too, when
/// its receiver is shown to be the configuration (`evidence::configured`).
const OPTIONAL_CALLS: [(&str, Option<&str>); 2] = [("GetValue", None), ("GetConnectionString", Some(CONNECTION_SECTION))];
/// The section `GetConnectionString` reads its key under.
const CONNECTION_SECTION: &str = "ConnectionStrings";

/// What makes an optional read required: a null-coalescing `throw`.
const COALESCE: &str = "??";
const THROW: &str = "throw";

/// Where a C# statement starts, at the latest.
const STATEMENT_BOUNDARIES: [char; 3] = [';', '{', '}'];

/// Directories of build output, never source.
const BUILD_OUTPUT: [&str; 2] = ["bin", "obj"];

/// The placeholder for a value read as a `Uri` (`GetValue<Uri>`, or passed to `new Uri(…)`, see `uses`): what
/// `new Uri(…)` accepts.
const ADDRESS_PLACEHOLDER: &str = "http://localhost";
/// The placeholder for a connection string: what database providers parse without connecting.
const CONNECTION_PLACEHOLDER: &str = "Host=localhost";
/// The placeholder for any other text.
const TEXT_PLACEHOLDER: &str = "placeholder";

/// The placeholder `GetValue<T>` converts to each type it can read, by its C# alias or CLR name (nullable or not): text
/// `ConfigurationBinder` parses as that type.
const TYPED_PLACEHOLDERS: [(&[&str], &str); 19] = [
    (&["int", "Int32"], "0"),
    (&["sbyte", "SByte"], "0"),
    (&["char", "Char"], "0"),
    (&["long", "Int64"], "0"),
    (&["short", "Int16"], "0"),
    (&["byte", "Byte"], "0"),
    (&["uint", "UInt32"], "0"),
    (&["ulong", "UInt64"], "0"),
    (&["ushort", "UInt16"], "0"),
    (&["double", "Double"], "0"),
    (&["float", "Single"], "0"),
    (&["decimal", "Decimal"], "0"),
    (&["bool", "Boolean"], "false"),
    (&["TimeSpan"], "00:00:01"),
    (&["Guid"], "00000000-0000-0000-0000-000000000000"),
    (&["Uri"], ADDRESS_PLACEHOLDER),
    (&["DateTime"], "2000-01-01"),
    (&["DateTimeOffset"], "2000-01-01T00:00:00Z"),
    (&["string", "String"], ""),
];

/// A required key, and the type a `GetValue<T>` reads it as.
#[derive(Debug, PartialEq)]
struct Read {
    key: String,
    r#type: Option<String>,
    /// Whether the section it is read from is known (`Receiver`): a key read through a section with a computed name
    /// can't be given a placeholder, and becomes a configuration need instead.
    resolved: bool,
    /// Whether it is read as a connection string (`GetConnectionString`), under whatever section it is read through.
    connection: bool,
}

/// The configuration an application requires to build its host (`required`).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Required {
    /// Each key with its placeholder, in key order.
    pub keys: BTreeMap<String, String>,
    /// The keys read through a section whose path can't be read from the code, each with the file that reads it.
    pub unresolved: Vec<String>,
}

/// The configuration keys the C# sources of `project` (its own: those `project_above` gives it, not a nested
/// project's) require to build the host, each with its placeholder, in key order. Host settings, which
/// `inputs.appConfiguration` refuses, are left out: the extractor supplies those itself. A key read as a type keeps
/// that type's placeholder whatever else reads it and in whichever order, since text the type can't parse would still
/// throw. Keys read through a section whose path is computed are `Required::unresolved`.
pub(super) fn required(root: &Path, project: &str, files: &[String]) -> Required {
    let mut found = Required::default();
    // Configuration keys are case-insensitive: each is written as it was first read, and typed by any read of it.
    let mut spelled = BTreeMap::<String, String>::new();
    let mut typed = std::collections::BTreeSet::new();
    for file in files.iter().filter(|file| file.ends_with(".cs")) {
        let segments = file.split('/');
        if segments.into_iter().any(|segment| BUILD_OUTPUT.contains(&segment))
            || super::project_above(file, files).map(String::as_str) != Some(project)
        {
            continue;
        }
        let Some(text) = super::read(&crate::project::directory(root).join(file)) else {
            continue;
        };
        for read in reads(&text) {
            if !read.resolved {
                found.unresolved.push(format!("{file}: {}", read.key));
                continue;
            }
            if projections_extractor_catalog::dotnet_di_host_setting(&read.key) {
                continue;
            }
            let placeholder = placeholder(&read);
            let is_typed = typed_placeholder(&read).is_some();
            let folded = read.key.to_lowercase();
            if typed.contains(&folded) && !is_typed {
                continue;
            }
            if is_typed {
                typed.insert(folded.clone());
            }
            let key = spelled.entry(folded).or_insert(read.key).clone();
            found.keys.insert(key, placeholder);
        }
    }
    found
}

/// The keys C# `text` requires: each `GetRequiredValue("Key")`, and each optional read a `?? throw` directly follows.
fn reads(text: &str) -> Vec<Read> {
    let code = super::super::efcore::code(text);
    let mut found = Vec::new();
    for (at, _) in code.match_indices(REQUIRED_CALL) {
        if let Some((key, _)) = call_argument(text, &code, at + REQUIRED_CALL.len()) {
            found.push(under(
                text,
                &code,
                at,
                Read {
                    key,
                    r#type: None,
                    resolved: true,
                    connection: false,
                },
            ));
        }
    }
    for (at, _) in code.match_indices(COALESCE) {
        if !code[at + COALESCE.len()..].trim_start().starts_with(THROW) {
            continue;
        }
        let start = code[..at].rfind(STATEMENT_BOUNDARIES).map_or(0, |boundary| boundary + 1);
        if let Some(read) = guarded(text, &code, start, at) {
            found.push(read);
        }
    }
    found
}

/// The read whose closing parenthesis or bracket is the last thing before the `??` at `end`, within the statement
/// starting at `start`.
fn guarded(text: &str, code: &str, start: usize, end: usize) -> Option<Read> {
    let before = code[start..end].trim_end();
    let close = start + before.len();
    let mut candidates = Vec::new();
    for (call, section) in OPTIONAL_CALLS {
        for (at, _) in code[start..close].match_indices(call) {
            let after = start + at + call.len();
            let (r#type, open) = type_argument(code, after);
            if let Some((key, end)) = call_argument(text, code, open)
                && end == close
            {
                let key = section.map_or(key.clone(), |section| format!("{section}{SECTION_SEPARATOR}{key}"));
                candidates.push((
                    start + at,
                    Read {
                        key,
                        r#type,
                        resolved: true,
                        connection: section.is_some(),
                    },
                ));
            }
        }
    }
    for (at, _) in code[start..close].match_indices('[') {
        if let Some((key, end)) = literal_argument(text, code, start + at + 1, ']')
            && end == close
            && evidence::configured(code, start + at, RECEIVER_DEPTH)
        {
            candidates.push((
                start + at,
                Read {
                    key,
                    r#type: None,
                    resolved: true,
                    connection: false,
                },
            ));
        }
    }
    candidates
        .into_iter()
        .max_by_key(|(at, _)| *at)
        .map(|(at, read)| under(text, code, at, read))
}

/// A read whose call or indexer starts at `at`, with its key under the section its receiver is (`receiver`), read as
/// a `Uri` when it is passed to `new Uri(…)` (`uses::passed_to_uri`).
fn under(text: &str, code: &str, at: usize, read: Read) -> Read {
    // Read as text (untyped, or as a string) and passed to `new Uri(…)`: read as a `Uri`.
    let read = if typed_placeholder(&read).is_none() && !read.connection && uses::passed_to_uri(code, at) {
        Read {
            r#type: Some(uses::URI_TYPE.to_owned()),
            ..read
        }
    } else {
        read
    };
    // A call's receiver ends at the `.` before its name; an indexer's at its `[`.
    let before = code[..at].trim_end();
    let end = before.strip_suffix('.').map_or(before.len(), |receiver| receiver.trim_end().len());
    match receiver(text, code, end, RECEIVER_DEPTH) {
        Receiver::Root => read,
        Receiver::Section(path) => Read {
            key: format!("{path}{SECTION_SEPARATOR}{}", read.key),
            ..read
        },
        Receiver::Unresolved => Read { resolved: false, ..read },
    }
}

/// A generic call's type argument from `at` (`<int?>`), and the index after it; none when there is none.
fn type_argument(code: &str, at: usize) -> (Option<String>, usize) {
    let rest = &code[at..];
    let trimmed = rest.trim_start();
    let Some(inner) = trimmed.strip_prefix('<') else {
        return (None, at);
    };
    let Some(close) = inner.find('>') else {
        return (None, at);
    };
    let offset = rest.len() - trimmed.len();
    (Some(inner[..close].trim().to_owned()), at + offset + 1 + close + 1)
}

/// A call's only argument from `at` (just after its name): `( "Key" )`, the key and the index after its `)`.
fn call_argument(text: &str, code: &str, at: usize) -> Option<(String, usize)> {
    let rest = &code[at..];
    let open = at + rest.len() - rest.trim_start().len();
    if !code[open..].starts_with('(') {
        return None;
    }
    literal_argument(text, code, open + 1, ')')
}

/// The string literal that is the whole argument from `at` to `close` (`"Key"` then `)` or `]`): its text and the
/// index after `close`. A computed argument (`"Auth:" + name`, `$"{x}Url"`) is none.
fn literal_argument(text: &str, code: &str, at: usize, close: char) -> Option<(String, usize)> {
    // A literal is blanked in the code, so its quote is found in the source, past the same whitespace.
    let rest = &text[at..];
    let quote = at + rest.len() - rest.trim_start().len();
    if !text[quote..].starts_with('"') {
        return None;
    }
    let length = text[quote + 1..].find('"')?;
    let value = &text[quote + 1..quote + 1 + length];
    let after = quote + 1 + length + 1;
    let tail = &code[after..];
    let end = after + tail.len() - tail.trim_start().len();
    let plain = !value.is_empty() && !value.contains(['\\', '{', '\n']);
    (plain && code[end..].starts_with(close)).then(|| (value.to_owned(), end + close.len_utf8()))
}

/// The placeholder a read's `GetValue<T>` type parses, when it names one this knows.
fn typed_placeholder(read: &Read) -> Option<&'static str> {
    let typed = read
        .r#type
        .as_deref()
        .map(|name| name.trim_end_matches('?').trim_end())
        .map(|name| name.rsplit('.').next().unwrap_or(name))?;
    let (_, value) = TYPED_PLACEHOLDERS.iter().find(|(type_names, _)| type_names.contains(&typed))?;
    (!value.is_empty()).then_some(*value)
}

/// Whether a key is a connection string's: directly under a `ConnectionStrings` section, which `GetConnectionString`
/// reads, at any depth and in any case, as configuration keys are matched.
fn connection_key(key: &str) -> bool {
    let mut sections = key.rsplit(SECTION_SEPARATOR).skip(1);
    sections
        .next()
        .is_some_and(|section| section.eq_ignore_ascii_case(CONNECTION_SECTION))
}

/// The placeholder for a read: one the type it is read as parses (`GetValue<T>`, or a `Uri` it is passed to), else a
/// connection string's (one `GetConnectionString` reads), else text. A key's name says nothing of its value: an
/// untyped key gets text, and a host that still fails on it is reported as a configuration need.
fn placeholder(read: &Read) -> String {
    if let Some(value) = typed_placeholder(read) {
        return value.to_owned();
    }
    if read.connection || connection_key(&read.key) {
        CONNECTION_PLACEHOLDER.to_owned()
    } else {
        TEXT_PLACEHOLDER.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Vec<(String, String)> {
        reads(text).iter().map(|read| (read.key.clone(), placeholder(read))).collect()
    }

    #[test]
    fn required_reads_are_found_and_optional_ones_left_alone() {
        let found = keys(
            r#"var identityUrl = configuration.GetRequiredValue("IdentityUrl");
var callBackUrl = configuration.GetRequiredValue(
    "CallBackUrl"); // and more
var catalog = builder.Configuration.GetConnectionString("Catalog") ?? throw new InvalidOperationException();
var region = builder.Configuration["Azure:Region"]
    ?? throw new InvalidOperationException("Region");
var retries = config.GetValue<int?>("Retries") ?? throw new InvalidOperationException();
var timeout = config.GetValue<TimeSpan>("Timeout") ?? throw new InvalidOperationException();
var optional = builder.Configuration["Feature"];
var fallback = builder.Configuration["Theme"] ?? "light";
var wrapped = Parse(builder.Configuration["Wrapped"]) ?? throw new InvalidOperationException();
// var commented = configuration.GetRequiredValue("Commented");
/* configuration.GetRequiredValue("urls"); */
var text = "configuration.GetRequiredValue(\"InString\")";
var computed = configuration.GetRequiredValue($"{prefix}Url");
var joined = configuration.GetRequiredValue("Auth:" + "IdentityUrl");
"#,
        );
        assert_eq!(
            found,
            [
                ("IdentityUrl".into(), "placeholder".into()),
                ("CallBackUrl".into(), "placeholder".into()),
                ("ConnectionStrings:Catalog".into(), "Host=localhost".into()),
                ("Azure:Region".into(), "placeholder".into()),
                ("Retries".into(), "0".into()),
                ("Timeout".into(), "00:00:01".into()),
            ]
        );
    }

    #[test]
    fn reads_through_a_section_are_of_keys_under_it_and_a_computed_section_is_unresolved() {
        let text = r#"var authority = builder.Configuration.GetSection("Authentication")["Authority"] ?? throw new X();
var nested = configuration.GetSection("Services").GetRequiredSection("Catalog").GetValue<int?>("Port") ?? throw new X();
var auth = configuration.GetSection("Auth");
var client = auth["ClientId"] ?? throw new X();
var computed = configuration.GetSection(name)["Secret"] ?? throw new X();
"#;
        // A local assigned in two places (two methods' `var twice = …`) can't be told apart: unresolved.
        let twice = r#"void A() { var twice = configuration.GetSection("One"); }
void B() { var twice = configuration.GetSection("Two"); var key = twice["Key"] ?? throw new X(); }
"#;
        let ambiguous: Vec<_> = reads(twice).into_iter().map(|read| (read.key, read.resolved)).collect();
        assert_eq!(ambiguous, [("Key".to_owned(), false)]);
        // Characters wider than a byte round a receiver or in a key: no panic, and the key as written.
        let wide = "IConfiguration config; var a =\u{a0}config[\"Clé\"] ?? throw new X(); var b = «auth»[\"No\"] ?? throw new X(); var c = ü.Configuration[\"Key\"] ?? throw new X();";
        let read: Vec<_> = reads(wide).into_iter().map(|read| read.key).collect();
        assert_eq!(read, ["Clé", "Key"]);
        let found: Vec<_> = reads(text).into_iter().map(|read| (read.key, read.resolved)).collect();
        assert_eq!(
            found,
            [
                ("Authentication:Authority".to_owned(), true),
                ("Services:Catalog:Port".to_owned(), true),
                ("Auth:ClientId".to_owned(), true),
                ("Secret".to_owned(), false),
            ]
        );
    }

    #[test]
    fn a_typed_read_keeps_its_placeholder_whichever_order_the_reads_come_in() {
        let root = tempfile::tempdir().unwrap();
        let typed = r#"var retries = config.GetValue<int?>("retries") ?? throw new X();"#;
        let untyped = r#"var retries = builder.Configuration["Retries"] ?? throw new X();"#;
        // Whichever comes first, and in whichever case: one key, which the integer read gives its placeholder.
        for (first, second) in [(typed, untyped), (untyped, typed)] {
            std::fs::create_dir_all(root.path().join("App")).unwrap();
            std::fs::write(root.path().join("App/App.csproj"), "<Project/>").unwrap();
            std::fs::write(root.path().join("App/A.cs"), first).unwrap();
            std::fs::write(root.path().join("App/B.cs"), second).unwrap();
            let files = ["App/App.csproj", "App/A.cs", "App/B.cs"].map(String::from);
            let found = required(root.path(), "App/App.csproj", &files);
            assert_eq!(found.keys.len(), 1, "{:?}", found.keys);
            assert_eq!(found.keys.values().next().unwrap(), "0");
        }
        assert_eq!(
            keys(r#"var grade = config.GetValue<char?>("Grade") ?? throw new X();"#),
            [("Grade".into(), "0".into())]
        );
        assert_eq!(
            keys(r#"var small = config.GetValue<System.SByte?>("Small") ?? throw new X();"#),
            [("Small".into(), "0".into())]
        );
    }

    #[test]
    fn a_value_passed_to_new_uri_gets_an_address_and_a_name_alone_gets_text() {
        let found = keys(
            r#"var identity = builder.Configuration["Identity"] ?? throw new X();
builder.Services.AddSingleton(new IdentityEndpoint(new Uri(identity)));
var direct = new System.Uri(configuration.GetRequiredValue("Direct"));
var typed = config.GetValue<Uri?>("Typed") ?? throw new X();
var named = configuration.GetRequiredValue("CallBackUrl");
var other = new MyUri(configuration.GetRequiredValue("Lookalike"));
"#,
        );
        assert_eq!(
            found,
            [
                ("Direct".into(), "http://localhost".into()),
                ("CallBackUrl".into(), "placeholder".into()),
                ("Lookalike".into(), "placeholder".into()),
                ("Identity".into(), "http://localhost".into()),
                ("Typed".into(), "http://localhost".into()),
            ]
        );
    }

    #[test]
    fn a_string_passed_to_new_uri_and_a_connection_string_in_a_section_get_their_placeholders() {
        let found = keys(
            r#"var endpoint = config.GetValue<string>("Endpoint") ?? throw new X();
var uri = new Uri(endpoint);
var direct = new Uri(config.GetValue<System.String>("Direct") ?? throw new X());
var catalog = config.GetSection("Services").GetConnectionString("Catalog") ?? throw new X();
var lower = builder.Configuration["Services:connectionstrings:Orders"] ?? throw new X();
"#,
        );
        assert_eq!(
            found,
            [
                ("Endpoint".into(), "http://localhost".into()),
                ("Direct".into(), "http://localhost".into()),
                ("Services:ConnectionStrings:Catalog".into(), "Host=localhost".into()),
                ("Services:connectionstrings:Orders".into(), "Host=localhost".into()),
            ]
        );
        // A name declared twice (two methods' own `value`) is no evidence for either.
        let twice = keys(
            r#"void A() { var value = builder.Configuration["First"] ?? throw new X(); }
void B() { var value = Other(); var u = new Uri(value); }
"#,
        );
        assert_eq!(twice, [("First".into(), "placeholder".into())]);
    }

    #[test]
    fn a_dictionary_read_is_not_configuration() {
        let found = keys(
            r#"void Configure(IDictionary<string, string> values, IConfiguration configuration)
{
    var mode = values["Mode"] ?? throw new InvalidOperationException();
    var region = configuration["Region"] ?? throw new InvalidOperationException();
}
"#,
        );
        assert_eq!(found, [("Region".into(), "placeholder".into())]);
    }

    #[test]
    fn placeholders_say_what_the_key_is() {
        let text = |key: &str| {
            placeholder(&Read {
                key: key.into(),
                r#type: None,
                resolved: true,
                connection: false,
            })
        };
        // A name is no evidence: an untyped key that names an address gets text.
        assert_eq!(text("Services:Catalog:Endpoint"), "placeholder");
        assert_eq!(text("ConnectionStrings:Catalog"), "Host=localhost");
        assert_eq!(text("Azure:Region"), "placeholder");
        assert_eq!(
            placeholder(&Read {
                key: "Enabled".into(),
                r#type: Some("bool".into()),
                resolved: true,
                connection: false,
            }),
            "false"
        );
        assert_eq!(
            placeholder(&Read {
                key: "Name".into(),
                r#type: Some("string".into()),
                resolved: true,
                connection: false,
            }),
            "placeholder"
        );
    }
}

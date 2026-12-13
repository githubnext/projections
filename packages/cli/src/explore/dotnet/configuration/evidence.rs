//! Whether an indexer's receiver is the configuration (`configured`): `values["Mode"] ?? throw …` reads a dictionary,
//! and a placeholder for it would be a setting the application never reads, which could change what it registers.

use super::sections::{SECTION_CALLS, assignments, opening};

/// The configuration types of `Microsoft.Extensions.Configuration` a variable, field, property or parameter can be
/// declared as (`IConfiguration configuration`).
const CONFIGURATION_TYPES: [&str; 5] = [
    "IConfiguration",
    "IConfigurationRoot",
    "IConfigurationSection",
    "IConfigurationManager",
    "ConfigurationManager",
];
/// The property hosts give their configuration as (`builder.Configuration`, `context.Configuration`).
const CONFIGURATION_PROPERTY: &str = "Configuration";
/// The receiver of a member of the instance itself (`this.configuration`).
const THIS: &str = "this";
/// What may follow a declared type before its name: the nullable mark (`IConfiguration? configuration`).
const NULLABLE: char = '?';

/// Whether the receiver ending at `end` is the configuration or a section of it: a section call
/// (`….GetSection("Auth")`), the hosts' `Configuration` property, a name declared as a configuration type, or a local
/// the file assigns only those, followed back at most `depth` times.
pub(super) fn configured(code: &str, end: usize, depth: usize) -> bool {
    let before = code[..end].trim_end();
    if depth == 0 {
        return false;
    }
    if before.ends_with(')') {
        let Some(open) = opening(before) else {
            return false;
        };
        let name_end = code[..open].trim_end();
        return SECTION_CALLS.iter().any(|call| ends_with_name(name_end, call));
    }
    let name_start = start_of_name(before);
    let name = &before[name_start..];
    if name.is_empty() {
        return false;
    }
    if let Some(owner) = code[..name_start].trim_end().strip_suffix('.') {
        if name == CONFIGURATION_PROPERTY {
            return true;
        }
        if !ends_with_name(owner.trim_end(), THIS) {
            return false;
        }
    }
    if declared(code, name) {
        return true;
    }
    // Assigned in more than one place (two methods' `var auth = …`): the configuration if every value is.
    let values = assignments(code, name);
    !values.is_empty() && values.into_iter().all(|value_end| configured(code, value_end, depth - 1))
}

/// Where the name `text` ends with starts: past the last character that can't be in one, whatever its width in bytes.
fn start_of_name(text: &str) -> usize {
    text.char_indices()
        .rev()
        .find(|(_, character)| !is_name_character(*character))
        .map_or(0, |(index, character)| index + character.len_utf8())
}

fn is_name_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Whether `text` ends with the whole name `name` (not the end of a longer one).
fn ends_with_name(text: &str, name: &str) -> bool {
    text.strip_suffix(name)
        .is_some_and(|rest| !rest.chars().next_back().is_some_and(is_name_character))
}

/// Whether the file declares `name` as one of the configuration types (`IConfiguration configuration`,
/// `Microsoft.Extensions.Configuration.IConfiguration? configuration`).
fn declared(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let whole = !code[at + name.len()..].chars().next().is_some_and(is_name_character)
            && !code[..at].chars().next_back().is_some_and(is_name_character);
        let r#type = code[..at].trim_end();
        let r#type = r#type.strip_suffix(NULLABLE).unwrap_or(r#type).trim_end();
        whole && r#type.len() < code[..at].len() && CONFIGURATION_TYPES.iter().any(|candidate| ends_with_name(r#type, candidate))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receiver_of(code: &str) -> bool {
        let end = code.rfind('[').unwrap();
        configured(code, end, super::super::RECEIVER_DEPTH)
    }

    #[test]
    fn only_a_receiver_shown_to_be_the_configuration_is_one() {
        assert!(receiver_of(r#"builder.Configuration["A"]"#));
        assert!(receiver_of(r#"configuration.GetSection("Auth")["A"]"#));
        assert!(receiver_of(r#"void M(IConfiguration configuration) { configuration["A"] }"#));
        assert!(receiver_of(
            r#"class C(Microsoft.Extensions.Configuration.IConfigurationRoot? root) { root["A"] }"#
        ));
        assert!(receiver_of(
            r#"private readonly IConfiguration _config; void M() { this._config["A"] }"#
        ));
        assert!(receiver_of(r#"var config = builder.Configuration; config["A"]"#));
        assert!(receiver_of(
            r#"void A() { var s = c.GetSection("One"); } void B() { var s = c.GetSection("Two"); s["A"] }"#
        ));
        assert!(!receiver_of(
            r#"void A() { var s = c.GetSection("One"); } void B() { var s = Lookup(); s["A"] }"#
        ));
        assert!(receiver_of(
            r#"public IConfiguration Configuration { get; } void M() { Configuration["A"] }"#
        ));
        // A dictionary, or a name nothing shows is the configuration, isn't one.
        assert!(!receiver_of(r#"var values = new Dictionary<string, string>(); values["A"]"#));
        assert!(!receiver_of(r#"void M(IDictionary<string, string> values) { values["A"] }"#));
        assert!(!receiver_of(r#"config["A"]"#));
        assert!(!receiver_of(r#"void M(MyIConfiguration config) { config["A"] }"#));
        assert!(!receiver_of(r#"settings.Values["A"]"#));
        assert!(!receiver_of(r#"Lookup()["A"]"#));
        assert!(!receiver_of(r#"«x»["A"]"#));
    }
}

//! The module that declares a Swift symbol, read from its precise identifier (USR), a mangled name, as Swift's
//! demangler reads it.

use serde_json::Value;

/// The most words a mangled name's word substitutions refer to, as Swift's demangler keeps them.
const MAX_WORDS: usize = 26;

/// The kinds of nominal type a mangled context names, each after the type's identifier: class, struct, enum, protocol.
const NOMINAL_KINDS: &[u8] = b"CVOP";

/// Reads identifiers from a Swift mangled name as Swift's demangler does, with the words their substitutions refer to.
struct Mangled<'a> {
    text: &'a [u8],
    at: usize,
    words: Vec<String>,
}

impl<'a> Mangled<'a> {
    fn new(text: &'a str) -> Self {
        Mangled {
            text: text.as_bytes(),
            at: 0,
            words: Vec::new(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn natural(&mut self) -> Option<usize> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// The identifier at the cursor: a run-length string, or, after `0`, word substitutions and strings. `None` for
    /// anything else, a Punycode identifier included.
    fn identifier(&mut self) -> Option<String> {
        if !self.peek()?.is_ascii_digit() {
            return None;
        }
        let mut substitutions = self.peek() == Some(b'0');
        if substitutions {
            self.at += 1;
            if self.peek() == Some(b'0') {
                return None;
            }
        }
        let mut identifier = String::new();
        loop {
            while substitutions && self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
                let letter = self.peek()?;
                self.at += 1;
                let index = if letter.is_ascii_lowercase() {
                    usize::from(letter - b'a')
                } else {
                    substitutions = false;
                    usize::from(letter - b'A')
                };
                identifier.push_str(self.words.get(index)?);
            }
            if self.peek() == Some(b'0') {
                self.at += 1;
                break;
            }
            let length = self.natural().filter(|length| *length > 0)?;
            let literal = std::str::from_utf8(self.text.get(self.at..self.at + length)?).ok()?;
            self.at += length;
            identifier.push_str(literal);
            self.remember(literal);
            if !substitutions {
                break;
            }
        }
        (!identifier.is_empty()).then_some(identifier)
    }

    /// Adds the words of a literal string to those substitutions refer to: runs of two characters or more, split at
    /// underscores and where an uppercase letter follows one that isn't.
    fn remember(&mut self, literal: &str) {
        let bytes = literal.as_bytes();
        let mut start: Option<usize> = None;
        for index in 0..=bytes.len() {
            let byte = bytes.get(index).copied();
            if let Some(from) = start
                && ends_word(byte, bytes[index - 1])
            {
                if index - from >= 2 && self.words.len() < MAX_WORDS {
                    self.words.push(literal[from..index].to_owned());
                }
                start = None;
            }
            if start.is_none() && byte.is_some_and(|byte| !byte.is_ascii_digit() && byte != b'_') {
                start = Some(index);
            }
        }
    }
}

/// Whether `byte` (`None` at the end) ends a word after `previous`.
fn ends_word(byte: Option<u8>, previous: u8) -> bool {
    match byte {
        None | Some(b'_') => true,
        Some(byte) => !previous.is_ascii_uppercase() && byte.is_ascii_uppercase(),
    }
}

/// What a mangled name's context says: the module it starts in, and the module of the extension it is declared in,
/// when it names one.
pub(crate) struct Context {
    pub(crate) module: Option<String>,
    pub(crate) extension: Option<String>,
}

/// The context at the start of `mangled`: its module (`Swift` for the standard library's types, none for C and
/// Objective-C), then the nominal types in it, then, when one follows, the module of an extension of the last (its
/// identifier followed by `E`).
pub(crate) fn context(mangled: &str) -> Context {
    let mut name = Mangled::new(mangled);
    let module = match name.peek() {
        Some(b's') => {
            name.at += 1;
            Some("Swift".to_owned())
        }
        Some(b'S') => {
            // `So` and `SC` are C and Objective-C; any other `S` is a standard library type, `Sc` two letters on.
            let clang = matches!(name.text.get(1), Some(b'o' | b'C'));
            name.at += if name.text.get(1) == Some(&b'c') { 3 } else { 2 };
            (!clang).then(|| "Swift".to_owned())
        }
        _ => name.identifier(),
    };
    let mut extension = None;
    while let Some(identifier) = name.identifier() {
        match name.peek() {
            Some(kind) if NOMINAL_KINDS.contains(&kind) => name.at += 1,
            Some(b'E') => {
                extension = Some(identifier);
                break;
            }
            _ => break,
        }
    }
    Context { module, extension }
}

/// The module a Swift symbol is declared in, from its precise identifier (USR): the module of the extension it is in,
/// `Facade` in `s:20FoundationNetworking10URLSessionC6FacadeE10facadeNameSSvp`, else the module its identifier starts
/// in, `FoundationNetworking` in `s:20FoundationNetworking10URLSessionC`. `None` when the identifier doesn't say: a C
/// or Objective-C declaration's, a constrained extension's member, whose extension's module comes after its generic
/// signature, or an extension block of conformances alone.
pub fn declaring_module(symbol: &Value) -> Option<String> {
    let constrained = symbol["swiftExtension"]["constraints"]
        .as_array()
        .is_some_and(|constraints| !constraints.is_empty());
    declared_in(symbol["identifier"]["precise"].as_str()?, constrained)
}

/// [`declaring_module`] of the symbol `usr` identifies, `constrained` when its extension has constraints.
pub(crate) fn declared_in(usr: &str, constrained: bool) -> Option<String> {
    // An extension block is always of another module's type: one of conformances alone is identified by the type's
    // identifier and the protocol's (`s:e:s:20FoundationEssentials11JSONDecoderCs:9Alamofire11DataDecoderP`).
    let block = usr.starts_with("s:e:");
    let mangled = usr.strip_prefix("s:e:").unwrap_or(usr).strip_prefix("s:")?;
    let context = context(mangled);
    if context.extension.is_some() {
        context.extension
    } else if constrained || block {
        None
    } else {
        context.module
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn declared(usr: &str, constraints: Value) -> Option<String> {
        declaring_module(&json!({"identifier": {"precise": usr}, "swiftExtension": {"constraints": constraints}}))
    }

    #[test]
    fn reads_the_declaring_module_from_a_usr_as_swift_demangles_it() {
        for (usr, module) in [
            ("s:20FoundationNetworking10URLSessionC", Some("FoundationNetworking")),
            ("s:20FoundationNetworking10URLSessionC6sharedACvpZ", Some("FoundationNetworking")),
            // An extension's member, and members of a type declared in an extension.
            ("s:20FoundationNetworking10URLSessionC6FacadeE10facadeNameSSvp", Some("Facade")),
            (
                "s:20FoundationNetworking10URLSessionC6FacadeE4ModeO8rawValueAFSgSS_tcfc",
                Some("Facade"),
            ),
            ("s:e:s:6DepKit10DescribingP6FacadeE7summarySSvp", Some("Facade")),
            // Word substitutions: `FoundationNetworking` and `DateExtras` from words already mangled.
            (
                "s:10Foundation14NSNotificationC4NameV0A10NetworkingE29NSURLCredentialStorageChangedAEvpZ",
                Some("FoundationNetworking"),
            ),
            ("s:20FoundationEssentials4DateV0C6ExtrasE13isDistantPastSbvp", Some("DateExtras")),
            ("s:6Ledger0A0C10_debugDumpyyF", Some("Ledger")),
            ("s:So8NSObjectC6FacadeE4nameSSvp", Some("Facade")),
            ("s:Si6FacadeE7doubledSivp", Some("Facade")),
            ("s:SY", Some("Swift")),
            ("s:e:s:20FoundationEssentials11JSONDecoderCs:9Alamofire11DataDecoderP", None),
            ("c:objc(cs)NSObject", None),
            ("s:So8NSObjectC", None),
        ] {
            assert_eq!(declared(usr, json!([])).as_deref(), module, "{usr}");
        }
        // A constrained extension's module comes after its generic signature.
        let constrained = json!([{"kind": "sameType", "lhs": "Element", "rhs": "Int"}]);
        assert_eq!(declared("s:Sa5ReproSiRszlE5totalSivp", constrained), None);
    }
}

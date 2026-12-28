//! The module that declares a Swift symbol, read from its precise identifier (USR), a mangled name, as Swift's
//! demangler reads it.

use serde_json::Value;

mod reader;

use reader::Mangled;

/// The kinds of nominal type a mangled context names, each after the type's identifier: class, struct, enum, protocol.
pub(crate) const NOMINAL_KINDS: &[u8] = b"CVOP";

/// What a mangled name's context says: the module it starts in, the module of the innermost extension it names, and
/// whether it was read whole (an identifier that can't be read leaves it unknown).
pub(crate) struct Context {
    pub(crate) module: Option<String>,
    pub(crate) extension: Option<String>,
    pub(crate) whole: bool,
}

/// The context at the start of `mangled`: its module (`Swift` for the standard library's types, none for C and
/// Objective-C), then the nominal types in it and the extensions of them, however they nest: each extension's module
/// followed by `E`, or by a generic signature then `E` for a constrained one. That one is told by what follows its
/// signature: more of the context, or, for a member of a `constrained` extension, the member's name.
pub(crate) fn context(mangled: &str, constrained: bool) -> Context {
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
    loop {
        let identifier = if name.peek() == Some(b'A') {
            // A substitution: an identifier read before (`6LedgerAAC`, the type `Ledger.Ledger`), or a nominal type the
            // context goes on after. One that can't be read leaves the rest of the context unknown.
            match name.substitution() {
                Some(Some(identifier)) => identifier,
                Some(None) => continue,
                None => {
                    return Context {
                        module,
                        extension,
                        whole: false,
                    };
                }
            }
        } else {
            let digit = name.peek().is_some_and(|byte| byte.is_ascii_digit());
            let Some(identifier) = name.identifier() else {
                // An identifier there that can't be read (`digit`) leaves the rest of the context unknown.
                return Context {
                    module,
                    extension,
                    whole: !digit,
                };
            };
            identifier
        };
        match name.peek() {
            Some(kind) if NOMINAL_KINDS.contains(&kind) => {
                name.at += 1;
                name.nominal();
            }
            Some(b'E') => {
                name.at += 1;
                extension = Some(identifier);
            }
            _ => match name.after_signature() {
                Some((after, true)) => {
                    extension = Some(identifier);
                    name = after;
                }
                Some((_, false)) if constrained => {
                    return Context {
                        module,
                        extension: Some(identifier),
                        whole: true,
                    };
                }
                _ => {
                    return Context {
                        module,
                        extension,
                        whole: true,
                    };
                }
            },
        }
    }
}

/// The module a Swift symbol is declared in, from its precise identifier (USR): the module of the innermost extension
/// it is in, `Facade` in `s:20FoundationNetworking10URLSessionC6FacadeE10facadeNameSSvp`, a constrained extension's
/// included (`Repro` in `s:Sa5ReproSiRszlE5totalSivp`, before its generic signature), else the module its identifier
/// starts in, `FoundationNetworking` in `s:20FoundationNetworking10URLSessionC`. `None` when the identifier doesn't
/// say: a C or Objective-C declaration's, an extension block of conformances alone, or one with an identifier Swift's
/// demangler wouldn't read.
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
    let context = context(mangled, constrained);
    if !context.whole {
        None
    } else if context.extension.is_some() {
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
        // A constrained extension's module comes before its generic signature, however its context nests.
        let constrained = json!([{"kind": "sameType", "lhs": "Element", "rhs": "Int"}]);
        assert_eq!(
            declared("s:Sa5ReproSiRszlE5totalSivp", constrained.clone()).as_deref(),
            Some("Repro")
        );
        assert_eq!(
            declared(
                "s:20FoundationNetworking10URLSessionC6DepKitE4ModeO5ReproSiRszlE4nameSSvp",
                constrained
            )
            .as_deref(),
            Some("Repro")
        );
        // A type declared in another module's extension: its members are the innermost extension's module's.
        assert_eq!(
            declared("s:20FoundationNetworking10URLSessionC6DepKitE4ModeO6FacadeE4nameSSvp", json!([])).as_deref(),
            Some("Facade")
        );
        // A Punycode identifier (`Café`) is read as Swift's demangler reads it, and one it can't read says nothing.
        assert_eq!(
            declared("s:6DepKit007Caf_dmaV6FacadeE4nameSSvp", json!([])).as_deref(),
            Some("Facade")
        );
        assert_eq!(declared("s:6DepKit007Caf_d!aV6FacadeE4nameSSvp", json!([])), None);
        // A substitution names an identifier read before: `Ledger.Ledger`, extended in Facade.
        assert_eq!(declared("s:6LedgerAAC6FacadeE4nameSSvp", json!([])).as_deref(), Some("Facade"));
        // And past a constrained extension's generic signature, to an extension nested in it.
        for constraints in [json!([]), json!([{"kind": "sameType", "lhs": "Element", "rhs": "Int"}])] {
            assert_eq!(
                declared("s:Sa6DepKitSiRszlE4ModeO6FacadeE4nameSSvp", constraints).as_deref(),
                Some("Facade")
            );
        }
    }
}

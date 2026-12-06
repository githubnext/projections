//! Module attributes that configure schemas, `__using__` macros that set them, and `alias` directives.

use super::{Aliases, Defaults, PrimaryKey, options, positional};
use projections_extractor_elixir_support::{Arg, Expr, Kind, keyword};
use std::collections::BTreeMap;

/// A module's name with aliases expanded: `Order` to `Shop.Orders.Order`, `__MODULE__` to the module itself.
pub(super) fn resolve(name: &str, module: &str, aliases: &Aliases) -> String {
    let (head, rest) = name.split_once('.').map_or((name, None), |(h, r)| (h, Some(r)));
    let expanded = if head == "__MODULE__" {
        module.to_owned()
    } else {
        aliases.get(head).cloned().unwrap_or_else(|| head.to_owned())
    };
    match rest {
        Some(rest) => format!("{expanded}.{rest}"),
        None => expanded,
    }
}

/// The aliases an `alias` directive adds: `alias A.B`, `alias A.B, as: C`, `alias A.{B, C}`.
pub(super) fn alias_directive(args: &[Arg], aliases: &mut Aliases, module: &str) {
    let Some(Arg::Positional(target)) = args.first() else {
        return;
    };
    if let Some(name) = target.alias() {
        let full = resolve(name, module, aliases);
        let short = keyword(&args[1..], "as")
            .and_then(Expr::alias)
            .map(str::to_owned)
            .unwrap_or_else(|| full.rsplit('.').next().unwrap_or(&full).to_owned());
        aliases.insert(short, full);
    } else if let Some((prefix, names)) = target.text.split_once(".{") {
        let prefix = resolve(prefix.trim(), module, aliases);
        for name in names.trim_end_matches('}').split(',') {
            let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
            if !name.is_empty() {
                let short = name.rsplit('.').next().unwrap_or(&name).to_owned();
                aliases.insert(short, format!("{prefix}.{name}"));
            }
        }
    }
}

/// `Shop.Accounts.Customer` to `customer`, as `Ecto.Association.association_key` prefixes keys.
pub fn underscore(module: &str) -> String {
    let last = module.rsplit('.').next().unwrap_or(module);
    let chars: Vec<char> = last.chars().collect();
    let mut out = String::new();
    for (index, c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let previous = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1);
            if previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (previous.is_some_and(char::is_uppercase) && next.is_some_and(|n| n.is_lowercase()))
            {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

/// The attributes that configure schemas, set by `@name value`.
pub(super) fn attribute(defaults: &mut Defaults, name: &str, value: &Expr) {
    match name {
        "primary_key" => {
            defaults.primary_key = Some(match &value.kind {
                Kind::Bool(false) => PrimaryKey::None,
                Kind::Tuple(items) => {
                    let items_positional = positional(items);
                    let name = items_positional.first().and_then(|e| e.atom()).unwrap_or("id").to_owned();
                    let r#type = items_positional.get(1).map_or_else(|| ":id".to_owned(), |e| e.compact());
                    let options = options(items, 2).iter().map(|(k, v)| ((*k).to_owned(), v.compact())).collect();
                    PrimaryKey::Field { name, r#type, options }
                }
                _ => return,
            })
        }
        "foreign_key_type" => defaults.foreign_key_type = Some(value.compact()),
        "timestamps_opts" => {
            if let Some(items) = value.list() {
                defaults.timestamps = options(items, usize::MAX)
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), v.compact()))
                    .collect();
            }
        }
        "schema_prefix" => defaults.prefix = value.string().map(str::to_owned),
        _ => {}
    }
}

/// The configuring attributes a module's `__using__` macro sets in the modules that use it, by module.
pub fn using_defaults(statements: &[Expr], parent: Option<&str>, found: &mut BTreeMap<String, Defaults>) {
    for statement in statements {
        let Some(("defmodule", [Arg::Positional(name), ..], Some(block))) = statement.local_call() else {
            continue;
        };
        let Some(name) = name.alias() else { continue };
        let module = match parent {
            Some(parent) => format!("{parent}.{name}"),
            None => name.to_owned(),
        };
        for item in &block.body {
            if let Some(("defmacro", [Arg::Positional(head), ..], Some(body))) = item.local_call()
                && guarded(head).call().is_some_and(|(name, ..)| name == "__using__")
            {
                let mut defaults = Defaults::default();
                quoted_attributes(&body.body, &mut defaults);
                found.insert(module.clone(), defaults);
            }
        }
        using_defaults(&block.body, Some(&module), found);
    }
}

/// Attributes set inside `quote do ... end` blocks, at any depth.
pub(super) fn quoted_attributes(body: &[Expr], defaults: &mut Defaults) {
    for statement in body {
        if let Kind::Attribute { name, value: Some(value) } = &statement.kind {
            attribute(defaults, name, value);
            continue;
        }
        match statement.local_call() {
            Some(("alias", args, None)) => {
                let mut aliases: Aliases = defaults.aliases.iter().cloned().collect();
                alias_directive(args, &mut aliases, "");
                defaults.aliases = aliases.into_iter().collect();
            }
            Some(("use", [Arg::Positional(used), ..], None)) => {
                if let Some(used) = used.alias().filter(|used| *used != "Ecto.Schema") {
                    defaults.uses.push(used.to_owned());
                }
            }
            Some((_, _, Some(block))) => quoted_attributes(&block.body, defaults),
            _ => {}
        }
    }
}

/// A function head without its guard: `__using__(which)` for `__using__(which) when is_atom(which)`.
fn guarded(head: &Expr) -> &Expr {
    match &head.kind {
        Kind::Binary { op, left, .. } if op == "when" => left,
        _ => head,
    }
}

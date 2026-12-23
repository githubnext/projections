//! The names a file gives an ORM's values (variables, parameters, struct fields and functions declared with one of its
//! types, and names assigned from an expression), and whether GORM's naming strategy keeps table names singular.

use super::receivers::{assignment, previous};
use super::{File, GORM_SCHEMA, NAMING_STRATEGY, ORM_TYPES, Orm, REGISTRY, SINGULAR_TABLE, closing, is_call};
use crate::lex::{Kind, Token};
use std::collections::BTreeMap;

/// Reads what the name at `at` says of an ORM into `file`: a name declared with an ORM's type, a name assigned from
/// an expression, or GORM's naming strategy with `SingularTable: true`.
pub(super) fn names(tokens: &[Token], at: usize, file: &mut File) {
    let imports = &file.imports;
    if tokens[at]
        .ident()
        .and_then(|name| imports.get(name))
        .is_some_and(|path| path == GORM_SCHEMA)
        && singular_naming(tokens, at)
    {
        file.singular_tables = true;
    }
    if let Some((names, orm)) = declared_type(tokens, at, imports) {
        file.orm_values.extend(names.into_iter().map(|name| (name, orm)));
    }
    file.assignments.extend(assignment(tokens, at));
}

/// Reads what the function declared from the token after `func` at `at` says of an ORM into `file`: whether it returns
/// an ORM's value, and whether it's a `RegisterModel` function.
pub(super) fn declared_function(tokens: &[Token], at: usize, file: &mut File) {
    if let Some((name, method, orm)) = returns(tokens, at, &file.imports) {
        let names = if method { &mut file.orm_fields } else { &mut file.orm_values };
        names.insert(name, orm);
    }
    file.declares_registry |= tokens.get(at).is_some_and(|token| token.is_ident(REGISTRY)) && is_call(tokens, at);
}

/// Reads the struct fields of `file` declared with an ORM's type into its `orm_fields`.
pub(super) fn struct_fields(file: &mut File) {
    for field in file.structs.iter().flat_map(|declared| &declared.fields) {
        if let Some((type_name, orm)) = field_type(&field.r#type, &file.imports) {
            let names = if field.names.is_empty() {
                vec![type_name]
            } else {
                field.names.clone()
            };
            file.orm_fields.extend(names.into_iter().map(|name| (name, orm)));
        }
    }
}

/// Whether GORM's schema package, named at `at`, starts a `NamingStrategy` literal that sets `SingularTable: true`.
fn singular_naming(tokens: &[Token], at: usize) -> bool {
    let literal = tokens.get(at + 1).is_some_and(|token| token.is('.'))
        && tokens.get(at + 2).is_some_and(|token| token.is_ident(NAMING_STRATEGY))
        && tokens.get(at + 3).is_some_and(|token| token.is('{'));
    if !literal {
        return false;
    }
    let end = closing(tokens, at + 3);
    (at + 4..end).any(|index| tokens[index].is_ident(SINGULAR_TABLE) && is_true_field(tokens, index))
}

/// Whether the field at `at` is set to `true` in a composite literal.
fn is_true_field(tokens: &[Token], at: usize) -> bool {
    tokens.get(at + 1).is_some_and(|token| token.is(':')) && tokens.get(at + 2).is_some_and(|token| token.is_ident("true"))
}

/// The tokens that may come before the first name of a list declared with one type (`a, b *xorm.Engine`).
fn starts_list(token: &Token) -> bool {
    token.kind == Kind::Newline || token.is('(') || token.is(',') || token.is('{') || token.is(';') || token.is_ident("var")
}

/// An ORM's type at `at`, `xorm.Engine` or `*gorm.DB` by the alias `imports` gives its package: the ORM and the
/// type's name.
fn orm_type(tokens: &[Token], at: usize, imports: &BTreeMap<String, String>) -> Option<(Orm, String)> {
    let at = if tokens.get(at)?.is('*') { at + 1 } else { at };
    let orm = Orm::of_import(imports.get(tokens.get(at)?.ident()?)?)?;
    if !tokens.get(at + 1)?.is('.') {
        return None;
    }
    let name = tokens.get(at + 2)?.ident()?;
    ORM_TYPES
        .iter()
        .any(|(type_name, of)| *type_name == name && *of == orm)
        .then(|| (orm, name.to_owned()))
}

/// The names the name at `at` starts or ends declaring with an ORM's type: `x *xorm.Engine`, `a, b *gorm.DB`.
fn declared_type(tokens: &[Token], at: usize, imports: &BTreeMap<String, String>) -> Option<(Vec<String>, Orm)> {
    let name = tokens.get(at)?.ident()?;
    if previous(tokens, at).is_some_and(|before| tokens[before].is('.')) {
        return None;
    }
    let (orm, _) = orm_type(tokens, at + 1, imports)?;
    let mut names = vec![name.to_owned()];
    let mut index = at;
    while index >= 3 && tokens[index - 1].is(',') && starts_list(&tokens[index - 3]) {
        let Some(earlier) = tokens[index - 2].ident() else { break };
        names.push(earlier.to_owned());
        index -= 2;
    }
    Some((names, orm))
}

/// A struct field's type as written, `*gorm.DB` or `xorm.Engine`, when it's an ORM's: the type's name (an embedded
/// field's name) and the ORM.
fn field_type(written: &str, imports: &BTreeMap<String, String>) -> Option<(String, Orm)> {
    let (alias, name) = written.trim_start_matches('*').split_once('.')?;
    let orm = Orm::of_import(imports.get(alias)?)?;
    ORM_TYPES
        .iter()
        .any(|(type_name, of)| *type_name == name && *of == orm)
        .then(|| (name.to_owned(), orm))
}

/// A function declared from the token after `func` at `at` whose first result is an ORM's type: its name, whether it's
/// a method, and the ORM.
fn returns(tokens: &[Token], at: usize, imports: &BTreeMap<String, String>) -> Option<(String, bool, Orm)> {
    let method = tokens.get(at)?.is('(');
    let name_at = if method { closing(tokens, at) } else { at };
    let name = tokens.get(name_at)?.ident()?.to_owned();
    if !tokens.get(name_at + 1)?.is('(') {
        return None;
    }
    let after = closing(tokens, name_at + 1);
    let result = if tokens.get(after)?.is('(') { after + 1 } else { after };
    let (orm, _) = orm_type(tokens, result, imports)?;
    Some((name, method, orm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::tokens;
    use crate::read::Step;

    fn at(tokens: &[Token], name: &str) -> usize {
        tokens.iter().position(|token| token.is_ident(name)).unwrap()
    }

    fn steps(names: &[(&str, bool)]) -> Vec<Step> {
        names
            .iter()
            .map(|(name, called)| Step {
                name: (*name).to_owned(),
                called: *called,
            })
            .collect()
    }

    #[test]
    fn names_declared_and_assigned_from_the_orm() {
        let imports = BTreeMap::from([("xorm".to_owned(), "xorm.io/xorm".to_owned())]);
        let source = tokens("func f(n int, a, b *xorm.Engine) {\n\tsess, err := a.NewSession(), nil\n\ts.x = y\n\tok := n == 1\n}\n");
        assert_eq!(
            declared_type(&source, at(&source, "b"), &imports),
            Some((vec!["b".to_owned(), "a".to_owned()], Orm::Xorm))
        );
        assert_eq!(declared_type(&source, at(&source, "n"), &imports), None);
        assert_eq!(
            assignment(&source, at(&source, "sess")),
            Some(("sess".to_owned(), steps(&[("a", false), ("NewSession", true)])))
        );
        assert_eq!(assignment(&source, at(&source, "err")), None);
        assert_eq!(assignment(&source, at(&source, "x")), None);
        assert_eq!(assignment(&source, at(&source, "ok")).map(|(name, _)| name), Some("ok".to_owned()));
        let other = BTreeMap::from([("xorm".to_owned(), "example.com/not/xorm".to_owned())]);
        assert_eq!(declared_type(&source, at(&source, "b"), &other), None);
    }
}

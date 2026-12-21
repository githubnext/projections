//! A small reader of XML manifests (Maven POMs, .NET project files): their tags and the text between them, past
//! comments, CDATA sections, processing instructions and declarations, and their entity and character references
//! decoded. It checks nothing; a manifest that isn't well-formed is read as far as it goes.

use std::borrow::Cow;

/// What a tag does: opens an element, closes one, or is a whole element (`<a/>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Open,
    Close,
    Empty,
}

/// A tag: its element's name, what it does, and the source of its attributes.
#[derive(Debug)]
pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    pub(super) kind: Kind,
    attributes: &'a str,
}

/// A tag, or the text between two tags.
#[derive(Debug)]
pub(super) enum Event<'a> {
    Tag(Tag<'a>),
    Text(&'a str),
}

/// The markup skipped whole, each by how it starts and ends: comments, CDATA sections, processing instructions and
/// declarations (`<!DOCTYPE …>`), in the order they're tried.
const SKIPPED: [(&str, &str); 4] = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"), ("<!", ">")];

/// The tags and text of `xml`, in order.
pub(super) fn events(xml: &str) -> Vec<Event<'_>> {
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        if start > 0 {
            found.push(Event::Text(&rest[..start]));
        }
        rest = &rest[start..];
        if let Some((_, close)) = SKIPPED.iter().find(|(open, _)| rest.starts_with(open)) {
            rest = rest.find(close).map_or("", |end| &rest[end + close.len()..]);
            continue;
        }
        let end = tag_end(rest);
        found.extend(tag(&rest[1..end]).map(Event::Tag));
        rest = rest.get(end + 1..).unwrap_or("");
    }
    if !rest.is_empty() {
        found.push(Event::Text(rest));
    }
    found
}

/// Where the tag at the start of `text` ends: its `>` outside a quoted attribute value, or the end of `text`.
fn tag_end(text: &str) -> usize {
    let mut quote = None;
    for (at, character) in text.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), _) if open == character => quote = None,
            (None, '>') => return at,
            _ => {}
        }
    }
    text.len()
}

/// The tag whose source, between `<` and `>`, is `source`.
fn tag(source: &str) -> Option<Tag<'_>> {
    let (kind, body) = match (source.strip_prefix('/'), source.strip_suffix('/')) {
        (Some(body), _) => (Kind::Close, body),
        (None, Some(body)) => (Kind::Empty, body),
        (None, None) => (Kind::Open, source),
    };
    let end = body.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(body.len());
    let name = &body[..end];
    (!name.is_empty()).then_some(Tag {
        name,
        kind,
        attributes: &body[end..],
    })
}

impl<'a> Tag<'a> {
    /// The value of the attribute named exactly `name`, wherever it is among the tag's attributes, decoded.
    pub(super) fn attribute(&self, name: &str) -> Option<Cow<'a, str>> {
        let mut rest = self.attributes;
        loop {
            let (key, after) = rest.trim_start().split_once('=')?;
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let (value, next) = after[1..].split_once(quote)?;
            if key.trim() == name {
                return Some(decoded(value));
            }
            rest = next;
        }
    }
}

/// XML's predefined entities, and the characters they stand for.
const ENTITIES: [(&str, char); 5] = [("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\'')];

/// `text` with its entity and character references (`&apos;`, `&#39;`, `&#x27;`) decoded; one it doesn't know stays
/// as written.
pub(super) fn decoded(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        kept.push_str(&rest[..at]);
        rest = &rest[at..];
        let reference = rest.find(';').and_then(|end| Some((character(&rest[1..end])?, end)));
        let Some((character, end)) = reference else {
            kept.push('&');
            rest = &rest[1..];
            continue;
        };
        kept.push(character);
        rest = &rest[end + 1..];
    }
    kept.push_str(rest);
    Cow::Owned(kept)
}

/// The character the reference named `name` (between `&` and `;`) stands for.
fn character(name: &str) -> Option<char> {
    if let Some((_, character)) = ENTITIES.iter().find(|(entity, _)| *entity == name) {
        return Some(*character);
    }
    let number = name.strip_prefix('#')?;
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hexadecimal) => u32::from_str_radix(hexadecimal, 16).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(code)
}

#[cfg(test)]
mod tests;

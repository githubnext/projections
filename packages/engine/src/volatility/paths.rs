use crate::model::{Datum, Fields};
use crate::pointer;

use super::MAX_POINTER_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Segment {
    Key(String),
    Any,
}

/// Parses a declared pointer: `/data/` and at least one more segment, RFC
/// 6901 escapes, `*` for any key or index. The segments are those below
/// `data`.
pub(crate) fn segments(raw: &str) -> Result<Vec<Segment>, &'static str> {
    if raw.len() > MAX_POINTER_BYTES {
        return Err("Pointer exceeds 1024 bytes");
    }
    let Some(rest) = raw.strip_prefix("/data/") else {
        return Err("Expected a JSON pointer under /data/");
    };
    let mut result = Vec::new();
    for segment in rest.split('/') {
        if segment == "*" {
            result.push(Segment::Any);
            continue;
        }
        let mut key = String::new();
        let mut chars = segment.chars();
        while let Some(c) = chars.next() {
            if c == '~' {
                match chars.next() {
                    Some('0') => key.push('~'),
                    Some('1') => key.push('/'),
                    _ => return Err("Expected ~0 or ~1 after ~"),
                }
            } else {
                key.push(c);
            }
        }
        result.push(Segment::Key(key));
    }
    Ok(result)
}

pub(crate) fn wildcards(segments: &[Segment]) -> usize {
    segments.iter().filter(|segment| **segment == Segment::Any).count()
}

/// A concrete path below an item's `data`: its keys, and the pointer into
/// the item they spell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Concrete {
    pub(crate) keys: Vec<String>,
    pub(crate) pointer: String,
}

impl Concrete {
    fn new(keys: Vec<String>) -> Concrete {
        let pointer = keys.iter().fold("/data".to_owned(), |path, key| pointer(&path, key));
        Concrete { keys, pointer }
    }
}

/// A level of an item's `data`: the object itself, or a value inside it.
#[derive(Clone, Copy)]
enum Node<'a> {
    Data(&'a Fields),
    Value(&'a Datum),
}

impl<'a> Node<'a> {
    fn child(self, key: &str) -> Option<Node<'a>> {
        match self {
            Node::Data(fields) => fields.get(key).map(Node::Value),
            Node::Value(value) => value.child(key).map(Node::Value),
        }
    }

    fn keys(self) -> Vec<String> {
        match self {
            Node::Data(fields) => fields.keys().cloned().collect(),
            Node::Value(value) => value.keys(),
        }
    }
}

/// The key a declared segment names in the data: the key as written, or, when
/// it is a reserved name after zero or more `~` and the object on either side
/// is the one-key object escaping it, that escaped key ("Reserved forms" in the
/// extractions contract), so a path the extractor wrote for its document still
/// matches.
fn escaped_key(sides: [Option<Node>; 2], key: &str) -> String {
    let escaped = format!("~{key}");
    let reserved = crate::parse::reserved::NAMES.contains(&key.trim_start_matches('~'));
    // `data` itself is never escaped: only an object inside it is.
    let holds = |node: Node| matches!(node, Node::Value(_)) && node.keys() == [escaped.as_str()];
    if reserved && sides.into_iter().flatten().any(holds) {
        escaped
    } else {
        key.to_owned()
    }
}

/// A key as the extractor wrote it: one `~` less when it is the only key of
/// an object inside `data` and escapes a reserved name, so a `*` binds the
/// name a basis or spread path written for the same key resolves.
fn written_key(sides: [Option<Node>; 2], key: &str) -> String {
    let Some(name) = key.strip_prefix('~') else {
        return key.to_owned();
    };
    let reserved = crate::parse::reserved::NAMES.contains(&name.trim_start_matches('~'));
    let escapes = |node: Node| matches!(node, Node::Value(_)) && node.keys() == [key];
    if reserved && sides.into_iter().flatten().any(escapes) {
        name.to_owned()
    } else {
        key.to_owned()
    }
}

/// Every concrete path a declared path matches in either item's `data`,
/// with the keys its `*` segments bound.
pub(crate) fn expand(segments: &[Segment], data: [Option<&Fields>; 2]) -> Vec<(Concrete, Vec<String>)> {
    let mut out = Vec::new();
    walk(
        segments,
        data.map(|data| data.map(Node::Data)),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut out,
    );
    out
}

fn walk(
    segments: &[Segment],
    sides: [Option<Node>; 2],
    keys: &mut Vec<String>,
    bound: &mut Vec<String>,
    out: &mut Vec<(Concrete, Vec<String>)>,
) {
    if sides.iter().all(Option::is_none) {
        return;
    }
    let Some((segment, rest)) = segments.split_first() else {
        out.push((Concrete::new(keys.clone()), bound.clone()));
        return;
    };
    let wild = *segment == Segment::Any;
    let all = match segment {
        Segment::Key(key) => vec![escaped_key(sides, key)],
        Segment::Any => {
            let mut all = sides[0].map(Node::keys).unwrap_or_default();
            for key in sides[1].map(Node::keys).unwrap_or_default() {
                if !all.contains(&key) {
                    all.push(key);
                }
            }
            all
        }
    };
    for key in all {
        let next = sides.map(|side| side.and_then(|node| node.child(&key)));
        if wild {
            bound.push(written_key(sides, &key));
        }
        keys.push(key);
        walk(rest, next, keys, bound, out);
        keys.pop();
        if wild {
            bound.pop();
        }
    }
}

/// A declared path with its `*` segments bound, in order, to `bound`, which
/// has at least as many keys as the path has `*` segments.
///
/// `bound` holds keys as the extractor wrote them; each key is spelled as
/// `data` stores it, escaped where it escapes a reserved name
/// ([`escaped_key`]).
pub(crate) fn render(segments: &[Segment], bound: &[String], data: [Option<&Fields>; 2]) -> Concrete {
    let mut wild = 0;
    let mut sides = data.map(|data| data.map(Node::Data));
    let mut keys = Vec::with_capacity(segments.len());
    for segment in segments {
        let written = match segment {
            Segment::Key(key) => key.as_str(),
            Segment::Any => {
                wild += 1;
                bound[wild - 1].as_str()
            }
        };
        let key = escaped_key(sides, written);
        sides = sides.map(|side| side.and_then(|node| node.child(&key)));
        keys.push(key);
    }
    Concrete::new(keys)
}

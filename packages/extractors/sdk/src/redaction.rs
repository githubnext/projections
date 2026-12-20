//! Keeping credentials out of what an extractor writes.

use std::borrow::Cow;

mod templates;

use templates::{Piece, masked, piece};

/// What ends a URL's authority (`user:password@host:port`) in any URL: the delimiters the WHATWG URL Standard and
/// RFC 3986 end it with. Anything else, a caret, a brace or a quote among them, can be part of a password, so the
/// user information runs to the authority's last `@`, as a URL parser reads it.
const AUTHORITY_ENDS: &[char] = &['/', '?', '#'];

/// What also ends an HTTP(S) URL's authority, and what web URL parsers skip, any number of them, between its scheme and
/// its authority (`https:\\host`).
const WEB_SLASHES: &[char] = &['/', '\\'];

/// What web URL parsers remove from anywhere in a URL: tabs and line breaks.
const LINE_BREAKS: &[char] = &['\t', '\n', '\r'];

/// What starts an ANSI control sequence (`ESC [`), as coloured output writes before a URL (`\x1b[31mhttps://…`).
const CONTROL_SEQUENCE_START: &str = "\x1b[";

/// A control sequence's parameter bytes: digits and `:;<=>?` (`\x1b[1;31m`, `\x1b[?25l`).
const CONTROL_SEQUENCE_PARAMETERS: std::ops::RangeInclusive<char> = '\x30'..='\x3f';

/// A control sequence's intermediate bytes, between its parameters and its final byte: a space and ``!"#$%&'()*+,-./``.
const CONTROL_SEQUENCE_INTERMEDIATES: std::ops::RangeInclusive<char> = '\x20'..='\x2f';

/// The bytes that end a control sequence (`m` in `\x1b[31m`, `l` in `\x1b[?25l`).
const CONTROL_SEQUENCE_FINALS: std::ops::RangeInclusive<char> = '\x40'..='\x7e';

/// `text` with the credentials of every URL in it removed: a password (`https://user:password@host`) always, and a
/// user alone over HTTP(S), where a token often stands in for one (`https://ghp_…@github.com`). A user alone over
/// another scheme only names an account (`ssh://git@github.com`) and stays. An HTTP(S) URL, alone or carried by
/// another transport (`git+https:`, `git::https:`), is read as web URL parsers read it, with any slashes or
/// backslashes before its authority. In running text whitespace ends a URL; for a value that is one URL, such as a
/// lockfile's source, use [`url_without_credentials`]. `${` and `%{` are plain text here; for a template language's
/// text, use [`template_without_credentials`]. Text without credentials is borrowed.
pub fn without_credentials(text: &str) -> Cow<'_, str> {
    clean(
        text,
        Reading {
            running: true,
            templates: false,
        },
    )
}

/// `url`, a value that is a single URL (a lockfile's source, a manifest's location), with its credentials removed as
/// [`without_credentials`] removes them. Its authority runs to its first `/`, `?` or `#` (or `\` over HTTP(S)) even
/// across whitespace, as a URL parser reads it, so a password with a space in it is removed whole. A value without
/// credentials is borrowed.
pub fn url_without_credentials(url: &str) -> Cow<'_, str> {
    clean(
        url,
        Reading {
            running: false,
            templates: false,
        },
    )
}

/// [`without_credentials`] for the text of a template language such as HCL, where a URL can hold an interpolation or
/// directive (`https://${var.user}:${var.password}@host`): each is read whole, an `@` in it never ends user information,
/// and a URL's password after one is removed all the same. A `${` that never closes is plain text.
pub fn template_without_credentials(text: &str) -> Cow<'_, str> {
    clean(
        text,
        Reading {
            running: true,
            templates: true,
        },
    )
}

/// [`url_without_credentials`] for a template language's value that is a single URL, reading interpolations as
/// [`template_without_credentials`] does.
pub fn template_url_without_credentials(url: &str) -> Cow<'_, str> {
    clean(
        url,
        Reading {
            running: false,
            templates: true,
        },
    )
}

/// [`template_without_credentials`] for a template language's value that may be one URL, such as an HCL string: when it
/// reads as a single URL whose only whitespace outside template elements is in its password (after the user
/// information's `:`), the one place a URL parser reads past one, it is cleaned as one
/// ([`template_url_without_credentials`]), so the whole password goes. Otherwise it is running text, so text that only
/// starts with a link (`https://docs.example.test contact ops@example.test`) keeps its other words, unless they could
/// be that URL's password (after a `:` in its user information): then they go with it, so none of a password is left.
pub fn template_value_without_credentials(value: &str) -> Cow<'_, str> {
    if !one_url(value) {
        return template_without_credentials(value);
    }
    // Then any URL its query or fragment holds, which the URL's own cleaning leaves as data.
    match template_url_without_credentials(value) {
        Cow::Borrowed(_) => template_without_credentials(value),
        Cow::Owned(url) => Cow::Owned(template_without_credentials(&url).into_owned()),
    }
}

/// Whether `value` is one URL: it starts with a URL (after at most a transport, `git::`), and its first whitespace
/// outside a template element, if any, could be in that URL's password: after a `:` in its user information. Text
/// that could be either (`https://docs.example.test:443 contact ops@example.test`) is read as a URL, so a password
/// that starts with digits never passes for a port.
fn one_url(value: &str) -> bool {
    let value = value.trim();
    let reading = Reading {
        running: false,
        templates: true,
    };
    let first = value
        .char_indices()
        .filter(|(_, c)| *c == ':')
        .find_map(|(colon, _)| authority(value, colon, reading));
    let Some(Authority { scheme, host, .. }) = first else {
        return false;
    };
    let transport = value[..scheme].chars().all(|c| c.is_ascii_alphanumeric() || "+.-:".contains(c));
    let bare = masked(value, true);
    // Tabs and line breaks are no more a separator than they are part of a URL: URL parsers drop them.
    match bare.find(|c: char| c.is_whitespace() && !LINE_BREAKS.contains(&c)) {
        None => transport,
        Some(space) => {
            let user = bare[host..space.max(host)].split(AUTHORITY_ENDS).next().unwrap_or_default();
            transport && space > host && user.contains(':')
        }
    }
}

/// A URL found in a text: where its scheme starts, where its authority starts, and whether it is HTTP(S).
struct Authority {
    scheme: usize,
    host: usize,
    web: bool,
}

/// The URL whose scheme ends at the `:` at `colon`, if one does. Web URL parsers skip any slashes or backslashes before
/// an HTTP(S) authority, and in a value that is one URL they ignore tabs and line breaks, so these do too. A scheme is
/// HTTP(S) read whole or after a control sequence that ends in it ([`after_control_sequence`]), so neither a colour
/// (`\x1b[31mhttps`) nor a sequence's final byte that touches the scheme hides one.
fn authority(text: &str, colon: usize, reading: Reading) -> Option<Authority> {
    let breaks = !reading.running;
    let scheme = scheme(&text[..colon], breaks)?;
    let start = colon - scheme.len();
    let web = web_scheme(scheme) || after_control_sequence(&text[..colon], start, breaks).is_some_and(web_scheme);
    let ignored = |c: char| !reading.running && LINE_BREAKS.contains(&c);
    let after = &text[colon + 1..];
    let rest = if web {
        after.trim_start_matches(|c: char| WEB_SLASHES.contains(&c) || ignored(c))
    } else {
        after.trim_start_matches(ignored).strip_prefix("//")?
    };
    Some(Authority {
        scheme: start,
        host: text.len() - rest.len(),
        web,
    })
}

/// Where the template element (`${…}`, `%{…}`) that opens at `start` in a template language's text ends: just after
/// its closing brace, with any quoted strings, comments and elements it holds read whole. `None` when none opens there
/// (HCL's `$${` and `%%{` are literal text) or it never closes. For a caller that rewrites a template's literal text
/// and must keep its elements as written.
pub fn template_element_end(text: &str, start: usize) -> Option<usize> {
    match piece(text, start)? {
        Piece::Element(end) => Some(end),
        Piece::Literal(_) => None,
    }
}

/// How a text is read: whether whitespace ends a URL in it (running text), and whether `${…}` and `%{…}` in it are
/// template elements.
#[derive(Clone, Copy)]
struct Reading {
    running: bool,
    templates: bool,
}

fn clean(text: &str, reading: Reading) -> Cow<'_, str> {
    let mut out = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find(':') {
        let colon = from + found;
        // The search resumes after this colon, so a URL that follows with nothing between (`…@one.test,https://…`)
        // is cleaned too.
        from = colon + 1;
        let Some(Authority { host, web, .. }) = authority(text, colon, reading) else {
            continue;
        };
        if host < copied {
            continue;
        }
        if let Some(at) = user_end(text, host, reading, web)
            && (web || masked(&text[host..at], reading.templates).contains(':'))
        {
            out.push_str(&text[copied..host]);
            copied = at + 1;
        }
        // A value that is one URL has one authority: a URL in its query or fragment (`?mirror=https://…`) is data.
        if !reading.running {
            break;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Where the user information of the authority that starts at `host` ends: its last `@` outside a template, if it has
/// one. The authority ends at a `/`, `?` or `#`, at a `\` over HTTP(S) after a well-formed host and port, at
/// whitespace in running text, or where the scheme of a URL that follows it directly starts. A template in it is skipped
/// whole.
fn user_end(text: &str, host: usize, reading: Reading, web: bool) -> Option<usize> {
    let mut at = host;
    let mut user = None;
    while let Some(c) = text[at..].chars().next() {
        if reading.templates
            && let Some(Piece::Element(end) | Piece::Literal(end)) = piece(text, at)
        {
            at = end;
            continue;
        }
        let address = user.map_or(host, |user| user + 1);
        let web_end = web && WEB_SLASHES.contains(&c) && !malformed(&text[address..at]);
        if AUTHORITY_ENDS.contains(&c) || web_end || (reading.running && c.is_whitespace()) {
            // `…@one.test,https://…`: the authority ends before the next URL's scheme.
            if text[..at].ends_with(':')
                && let Some(next) = scheme(&text[..at - 1], !reading.running)
            {
                let next = at - 1 - next.len();
                return user.filter(|user| *user < next);
            }
            break;
        }
        if c == '@' {
            user = Some(at);
        }
        at += c.len_utf8();
    }
    user
}

/// Whether `authority`, read up to a backslash, can't be a host and port: its port isn't a number. Then the backslash
/// is more likely part of a password (`https://user:a\b@host`) than the start of a path, and the user information is
/// read on to the last `@`, which removes more rather than less.
fn malformed(authority: &str) -> bool {
    !authority.ends_with(']')
        && authority
            .rsplit_once(':')
            .is_some_and(|(_, port)| !port.chars().all(|c| c.is_ascii_digit()))
}

/// The scheme that `before` ends with: the run of letters, digits, `+`, `.` and `-` before its end, from its first
/// letter, as a scheme starts with one, and with any tabs and line breaks in it when they are `breaks` URL parsers
/// ignore (in a value that is one URL). `None` when there is none.
fn scheme(before: &str, breaks: bool) -> Option<&str> {
    let part = |c: char| c.is_ascii_alphanumeric() || "+.-".contains(c) || (breaks && LINE_BREAKS.contains(&c));
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| !part(*c))
        .map_or(0, |(at, c)| at + c.len_utf8());
    let run = &before[start..];
    let letter = run.find(|c: char| c.is_ascii_alphabetic())?;
    Some(&run[letter..])
}

/// The scheme after the control sequence (`ESC [`, parameter and intermediate bytes, a final byte) whose final byte is
/// the first letter of the scheme at `start` in `before`, when one is: `https` in `\x1b[31mhttps` and `\x1b[?25lhttps`,
/// whose schemes read from their first letter are `mhttps` and `lhttps`.
fn after_control_sequence(before: &str, start: usize, breaks: bool) -> Option<&str> {
    let inside = |c: char| CONTROL_SEQUENCE_PARAMETERS.contains(&c) || CONTROL_SEQUENCE_INTERMEDIATES.contains(&c);
    if !before[..start].trim_end_matches(inside).ends_with(CONTROL_SEQUENCE_START) {
        return None;
    }
    let last = before[start..]
        .chars()
        .next()
        .filter(|last| CONTROL_SEQUENCE_FINALS.contains(last))?;
    scheme(&before[start + last.len_utf8()..], breaks)
}

/// Whether `scheme` is HTTP or HTTPS, alone or after a `+` (`git+https`), read without tabs and line breaks.
fn web_scheme(scheme: &str) -> bool {
    let scheme: String = scheme.chars().filter(|c| !LINE_BREAKS.contains(c)).collect();
    let scheme = scheme.rsplit('+').next().unwrap_or_default().to_ascii_lowercase();
    scheme == "http" || scheme == "https"
}

#[cfg(test)]
mod tests;

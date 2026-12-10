//! A Go package's documentation, as `go doc` reads it: the doc comment on its package clause.

/// A Go source file's package doc comment: the comment group right before its package clause, with no blank line
/// between, its comment markers taken off. `None` when there is none, or only build constraints and directives.
pub(super) fn doc_comment(text: &str) -> Option<String> {
    let mut group: Vec<&str> = Vec::new();
    let mut block = false;
    for line in text.strip_prefix('\u{feff}').unwrap_or(text).lines() {
        let trimmed = line.trim();
        if block {
            let (inside, closed) = trimmed.split_once("*/").map_or((trimmed, false), |(inside, _)| (inside, true));
            group.push(inside);
            block = !closed;
        } else if let Some(comment) = trimmed.strip_prefix("//") {
            // Directives (`//go:build`, `//go:generate`) and legacy constraints are no documentation, but stay in the
            // comment group, as `go doc` reads it.
            if !(comment.starts_with("go:") || comment.trim_start().starts_with("+build")) {
                group.push(comment.trim());
            }
        } else if let Some(comment) = trimmed.strip_prefix("/*") {
            let (inside, closed) = comment.split_once("*/").map_or((comment, false), |(inside, _)| (inside, true));
            group.push(inside.trim());
            block = !closed;
        } else if trimmed.starts_with("package") {
            break;
        } else {
            // A blank line, or anything else, ends the group.
            group.clear();
        }
    }
    let doc = group.join(" ").trim().to_owned();
    (!doc.is_empty()).then_some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_doc_comment_is_the_group_right_before_the_package_clause() {
        let doc = doc_comment(
            "// Copyright 2026.\n\n//go:build linux\n\n// Package api implements the client-side API.\n// See the docs.\npackage api\n",
        );
        assert_eq!(doc.as_deref(), Some("Package api implements the client-side API. See the docs."));
        let block = doc_comment("/*\nPackage sdk is the client\nfor the service.\n*/\npackage sdk\n");
        assert_eq!(block.as_deref(), Some("Package sdk is the client for the service."));
        // A blank line between them, or only a directive, is no doc comment.
        assert_eq!(doc_comment("// Package api is detached.\n\npackage api\n"), None);
        assert_eq!(doc_comment("//go:build linux\npackage api\n"), None);
        // A directive between the documentation and the clause keeps it.
        let generated = doc_comment("// Package remote provides the client API.\n//go:generate stringer -type=Mode\npackage remote\n");
        assert_eq!(generated.as_deref(), Some("Package remote provides the client API."));
    }
}

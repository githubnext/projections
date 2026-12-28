/// Swift string literals in a declaration's text, which a parameter's default can be: skipped whole when reading it.
extension Fragments {
    /// Whether a string literal starts here: `"`, or `#`s and then `"`.
    static func startsLiteral(_ chars: ArraySlice<Unicode.Scalar>) -> Bool {
        chars.first { $0 != "#" } == "\""
    }

    /// Just past the string literal starting at `start`: single-line, multiline or raw (`#"…"#`, whose escapes need as
    /// many `#`).
    static func literalEnd(_ chars: [Unicode.Scalar], _ start: Int) -> Int {
        let hashes = chars[start...].prefix { $0 == "#" }.count
        let open = start + hashes
        let quotes = chars[open...].starts(with: ["\"", "\"", "\""] as [Unicode.Scalar]) ? 3 : 1
        var at = open + quotes
        while at < chars.count {
            let after = at + quotes <= chars.count ? chars[(at + quotes)...] : []
            let closes =
                chars[at...].prefix(quotes).filter { $0 == "\"" }.count == quotes
                && after.prefix(hashes).filter { $0 == "#" }.count == hashes
            if closes {
                return min(at + quotes + hashes, chars.count)
            }
            let escapes = chars[at] == "\\" && chars[(at + 1)...].prefix(hashes).filter { $0 == "#" }.count == hashes
            if escapes && at + 1 + hashes < chars.count && chars[at + 1 + hashes] == "(" {
                at = interpolationEnd(chars, at + 1 + hashes)
            } else {
                at += escapes ? 2 + hashes : 1
            }
        }
        return chars.count
    }

    /// Just past the interpolation whose `(` is at `open`: its parentheses balanced, and the string literals in it
    /// skipped whole, so their quotes don't end the literal around it.
    private static func interpolationEnd(_ chars: [Unicode.Scalar], _ open: Int) -> Int {
        var depth = 0
        var at = open
        while at < chars.count {
            if startsLiteral(chars[at...]) {
                at = literalEnd(chars, at)
                continue
            }
            if chars[at] == "(" {
                depth += 1
            } else if chars[at] == ")" {
                depth -= 1
                if depth == 0 {
                    return at + 1
                }
            }
            at += 1
        }
        return chars.count
    }
}

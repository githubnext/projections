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
            at += escapes ? 2 + hashes : 1
        }
        return chars.count
    }
}

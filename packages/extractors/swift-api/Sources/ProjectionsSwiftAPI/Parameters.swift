import ProjectionsExtractor

/// What a declaration's parameter list shows: each parameter's default, and whether it is variadic or `inout`.
extension Fragments {
    /// The parameters of the first parameter list after the name, in order. String literals in defaults are skipped
    /// whole, so their commas, parentheses and `=` don't split anything; `variadic` and `inout` come from the type alone.
    static func parameters(_ value: JSONValue) -> [Shown] {
        let rest = afterName(value)
        guard let open = rest.byteOffset(of: "(") else { return [] }
        let chars = Array(rest.bytes(open + 1, rest.utf8.count).unicodeScalars)
        // Each parameter's text before its top-level ` = `, and its default.
        var chunks: [(typed: String, default: String?)] = [("", nil)]
        var depth = 0
        var at = 0
        func push(_ text: ArraySlice<Unicode.Scalar>) {
            var added = String.UnicodeScalarView()
            added.append(contentsOf: text)
            if chunks[chunks.count - 1].default != nil {
                chunks[chunks.count - 1].default! += String(added)
            } else {
                chunks[chunks.count - 1].typed += String(added)
            }
        }
        scan: while at < chars.count {
            let c = chars[at]
            if startsLiteral(chars[at...]) {
                let end = literalEnd(chars, at)
                push(chars[at..<end])
                at = end
                continue
            }
            if c == "(" || c == "[" || c == "<" {
                depth += 1
            } else if c == ">" && at > 0 && chars[at - 1] == "-" {
                // An arrow's, not a generic argument list's.
            } else if (c == ")" || c == "]" || c == ">") && depth > 0 {
                depth -= 1
            } else if c == ")" {
                break scan
            } else if c == "," && depth == 0 {
                chunks.append(("", nil))
                at += 1
                continue scan
            } else if c == "=" && depth == 0 && chunks[chunks.count - 1].default == nil && at > 0
                && chars[at - 1] == " " && at + 1 < chars.count && chars[at + 1] == " "
            {
                chunks[chunks.count - 1].default = ""
                at += 1
                continue scan
            }
            push(chars[at...at])
            at += 1
        }
        return chunks.filter { !$0.typed.trimmed.isEmpty }.map { chunk in
            let typed = (chunk.typed.splitOnce(":")?.1 ?? "").trimmed
            return Shown(
                defaultValue: chunk.default?.trimmed, variadic: typed.endsBytes(with: "..."),
                byReference: typed.startsBytes(with: "inout "))
        }
    }
}

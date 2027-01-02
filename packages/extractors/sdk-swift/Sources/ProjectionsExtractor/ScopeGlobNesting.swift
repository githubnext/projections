// How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
// for the parser. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than one item,
// repetition and bracketed class, and for a class's union of more than one member.
extension ScopeGlob {
    /// The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A
    /// sequence, class or star inside alternatives nests a level more, so a glob within `maxAlternatesDepth` can still
    /// nest past it (`{a{a{…},b},b}` does at 84 groups).
    static let maxExpressionNesting = 250

    /// How deep the runner's matcher's regular expression for alternatives of `branches` nests: 0 when no branch writes
    /// anything, else a group, holding an alternation of those that do when more than one does.
    static func alternatesNesting(_ branches: [[Token]]) -> Int {
        let parts = branches.compactMap(sequenceNesting)
        guard let deepest = parts.max() else { return 0 }
        return parts.count == 1 ? deepest + 1 : deepest + 2
    }

    /// Whether the runner's matcher's regular expression for `tokens`, the sequence `(?-u)^…$`, nests deeper than its
    /// parser takes.
    static func nestsTooDeep(_ tokens: [Token]) -> Bool {
        1 + (tokens.map { $0.written.nesting }.max() ?? 0) > maxExpressionNesting
    }

    /// How deep `tokens` nest as the runner's matcher writes them in a sequence, a level more when that holds more than
    /// one item, or nil when they write nothing.
    private static func sequenceNesting(_ tokens: [Token]) -> Int? {
        var items = 0
        var nesting = 0
        for token in tokens {
            let written = token.written
            items += written.items
            nesting = max(nesting, written.nesting)
        }
        switch items {
        case 0: return nil
        case 1: return nesting
        default: return nesting + 1
        }
    }
}

extension ScopeGlob.Token {
    /// What the runner's matcher writes for this token in its regular expression: how many items it adds to the
    /// sequence it's in, and how deep the deepest of them nests. `?` is `[^/]`, `*` is `[^/]*`, `**/` is `(?:/?|.*/)`,
    /// `/**/` is `(?:/|/.*/)` and a trailing `/**` is `/` then `.*`; a literal is its UTF-8 bytes; a class is
    /// bracketed, and a union of its members' bytes when more than one (a range writes its start's bytes and its end's,
    /// the last of one and the first of the other a range); and alternatives are what their parser noted as it closed
    /// them.
    var written: (items: Int, nesting: Int) {
        switch self {
        case .literal(let scalar):
            return (UTF8.width(scalar), 0)
        case .characterClass(_, let ranges):
            let members = ranges.reduce(0) { members, span in
                members + (span.0 == span.1 ? UTF8.width(span.0) : UTF8.width(span.0) + UTF8.width(span.1) - 1)
            }
            return (1, members == 1 ? 1 : 2)
        case .any:
            return (1, 1)
        case .zeroOrMore:
            return (1, 2)
        case .recursivePrefix, .recursiveZeroOrMore:
            return (1, 4)
        case .recursiveSuffix:
            return (2, 1)
        case .alternates(_, let depth, let nesting):
            return (depth == 0 ? 0 : 1, nesting)
        }
    }
}

extension ScopeGlob {
    /// A glob's token, as globset parses it.
    indirect enum Token {
        case literal(Unicode.Scalar)
        case characterClass(negated: Bool, ranges: [(Unicode.Scalar, Unicode.Scalar)])
        case any
        case zeroOrMore
        case recursivePrefix
        case recursiveSuffix
        case recursiveZeroOrMore
        /// Alternatives, whether any of their branches writes something, and how deep the runner's matcher's regular
        /// expression for them nests: 0 for ones that write nothing, which globset leaves out, and which keep no
        /// branches.
        case alternates([[Token]], writes: Bool, nesting: Int)

        /// Whether it writes nothing: alternatives, each of whose branches does too.
        var isEmpty: Bool {
            if case .alternates(_, false, _) = self { true } else { false }
        }
    }

    /// The deepest that alternatives may nest: the runner's matcher holds globset 0.4.22's limit, which refuses a glob
    /// whose groups nest 101 deep. Every group counts, even one whose branches write nothing (`{}`, `{,}`).
    static let maxAlternatesDepth = 100
}

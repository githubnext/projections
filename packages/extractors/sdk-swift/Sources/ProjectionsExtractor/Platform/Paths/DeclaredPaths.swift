// Paths a definition declares: `/`-separated on every system, and read by their text
// (.decisions/0218-declared-paths-stay-in-the-repository.md).
extension RepositoryPaths {
    /// Fails, with the shared words saying to use `/`, when `declared`, a path as a definition declares it (an input, a
    /// subject anchor or a glob anchor), holds a `\`. A declared path has `/` as its only separator on every system, so
    /// a `\` is refused rather than read as a separator on Windows and a file-name character elsewhere. Only declared
    /// paths are held to it: a file the revision lists may hold a `\` in its name where the system allows one.
    ///
    /// - Throws: ``ExtractorInputError`` when it holds a `\`.
    public static func declared(_ declared: String) throws {
        if let refusal = backslashRefusal(declared) {
            throw ExtractorInputError(message: refusal, path: declared)
        }
    }

    /// What a declared path that holds a `\` is refused with, or `nil` when it holds none.
    static func backslashRefusal(_ declared: String) -> String? {
        declared.utf8.contains(UInt8(ascii: "\\")) ? Words.say(Messages.pathBackslash, ["path": declared]) : nil
    }

    /// `path`, a `/`-separated path or glob in the project, with its `.` and empty steps dropped and each `..` resolved
    /// against the step before it, by their text alone; the `..` steps that climb out of the project stay at its start.
    static func lexical(_ path: String) -> String {
        var steps: [String] = []
        for step in path.exactSplit(where: { $0 == "/" }) where !step.isEmpty && !step.isExactly(".") {
            if step.isExactly(".."), let last = steps.last, !last.isExactly("..") {
                steps.removeLast()
            } else {
                steps.append(step)
            }
        }
        return steps.joined(separator: "/")
    }

    /// Whether `pattern`, a `/`-separated glob, has a `.` or `..` step, which a glob anchor resolves by its text.
    static func dotSteps(_ pattern: String) -> Bool {
        pattern.exactSplit(where: { $0 == "/" }).contains { $0.isExactly(".") || $0.isExactly("..") }
    }

    /// `pattern`, a glob, as a glob anchor names it: without a trailing `/`, and with its `.` and `..` steps resolved
    /// by their text (``lexical(_:)``), as a declared path's are, so it matches what it names. A rooted one stays as it
    /// is.
    static func globPattern(_ pattern: String) -> String {
        // Trimmed by bytes: Swift reads a `/` and a combining mark after it as one character.
        var trimmed = pattern
        while trimmed.utf8.last == UInt8(ascii: "/") {
            trimmed = String(decoding: trimmed.utf8.dropLast(), as: UTF8.self)
        }
        return dotSteps(trimmed) && !leavesAtOnce(trimmed) ? lexical(trimmed) : trimmed
    }
}

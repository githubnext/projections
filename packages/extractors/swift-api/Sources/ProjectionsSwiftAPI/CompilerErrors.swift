import ProjectionsExtractor

/// Reading what a failed build said: the compiler's located errors, without SwiftPM's colors and progress.
extension Build {
    /// The distinct located compiler errors in what a build said, in order, for a project at `root`.
    static func errors(_ said: String, root: String) -> [CompilerError] {
        let prefix = root.strippingSuffixes("/") + "/"
        var seen: [CompilerError] = []
        for line in lines(said) {
            // The same error can come from more than one compiler job.
            if let error = parse(plain(line), prefix: prefix), !seen.contains(error) {
                seen.append(error)
            }
        }
        return seen
    }

    /// The lines of `text` as Rust's `lines` splits them: at `\n`, a `\r` before it dropped.
    private static func lines(_ text: String) -> [String] {
        var lines = text.utf8.split(separator: UInt8(ascii: "\n"), omittingEmptySubsequences: false).map {
            String(decoding: $0.last == UInt8(ascii: "\r") ? $0.dropLast() : $0[...], as: UTF8.self)
        }
        if text.utf8.last == UInt8(ascii: "\n") {
            lines.removeLast()
        }
        return lines
    }

    /// `line` without the ANSI escape sequences that color it (`ESC[1;31merror: ESC[1;39m…`), as SwiftPM colors the
    /// compiler's diagnostics when its environment says the terminal can show them.
    static func plain(_ line: String) -> String {
        var text = String.UnicodeScalarView()
        var characters = line.unicodeScalars.makeIterator()
        while let character = characters.next() {
            if character != "\u{1b}" {
                text.append(character)
            } else if characters.next() == "[" {
                // A control sequence's parameters, up to its final character in `@`..`~`.
                while let parameter = characters.next() {
                    if ("@"..."~").contains(parameter) {
                        break
                    }
                }
            }
        }
        return String(text)
    }

    /// A located compiler error line, `path:line[:column]: error: message`, without any progress SwiftPM wrote before
    /// it on the same line, its path relative to the project when it starts with `prefix`, the project's directory; nil
    /// for any other line, SwiftPM's own unlocated `error: Build failed` included.
    static func parse(_ line: String, prefix: String) -> CompilerError? {
        guard let (location, said) = line.splitOnce(errorMarker) else { return nil }
        let message = said.trimmed
        // As Rust's `rsplitn(3, ':')`: the last two fields, and what is before them.
        let fields = location.utf8.split(separator: UInt8(ascii: ":"), omittingEmptySubsequences: false).map {
            String(decoding: $0, as: UTF8.self)
        }
        guard fields.count >= 2 else { return nil }
        let (last, previous) = (fields[fields.count - 1], fields[fields.count - 2])
        let path: String
        let at: UInt64
        let column: UInt64?
        if let columnNumber = number(last), let lineNumber = number(previous) {
            guard fields.count >= 3 else { return nil }
            (path, at, column) = (fields[..<(fields.count - 2)].joined(separator: ":"), lineNumber, columnNumber)
        } else if let lineNumber = number(last) {
            (path, at, column) = (fields[..<(fields.count - 1)].joined(separator: ":"), lineNumber, nil)
        } else {
            return nil
        }
        let file = Paths.slashed(withoutProgress(path))
        if message.isEmpty || file.isEmpty {
            return nil
        }
        if let relative = file.strippingPrefix(prefix) {
            return CompilerError(path: relative, inProject: true, line: at, column: column, message: message)
        }
        return CompilerError(path: file, inProject: false, line: at, column: column, message: message)
    }

    /// `text` as Rust's `u64` parses it: an optional `+`, then decimal digits.
    private static func number(_ text: String) -> UInt64? {
        let digits = text.strippingPrefix("+") ?? text
        guard !digits.isEmpty, digits.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return UInt64(digits)
    }

    /// `path` without the progress SwiftPM can write before a compiler error on the same line (`[9 / 13] Alamofire` in
    /// `[9 / 13] Alamofire/w/Source/Retrier.swift`): from where its absolute path starts after the progress.
    static func withoutProgress(_ path: String) -> String {
        guard let progress = path.strippingPrefix("["), let (_, rest) = progress.splitOnce("] ") else {
            return path.trimmed
        }
        let bytes = Array(rest.utf8)
        let start = bytes.indices.first { absolute(bytes[$0...]) } ?? 0
        return rest.bytes(start, bytes.count).trimmed
    }

    /// Whether `text` starts an absolute path: `/…`, or a Windows drive's `C:\…` or `C:/…`.
    private static func absolute(_ text: ArraySlice<UInt8>) -> Bool {
        let bytes = Array(text.prefix(3))
        if bytes.first == UInt8(ascii: "/") {
            return true
        }
        guard bytes.count == 3, bytes[1] == UInt8(ascii: ":"),
            bytes[2] == UInt8(ascii: "\\") || bytes[2] == UInt8(ascii: "/")
        else { return false }
        return (UInt8(ascii: "a")...UInt8(ascii: "z")).contains(bytes[0])
            || (UInt8(ascii: "A")...UInt8(ascii: "Z")).contains(bytes[0])
    }
}

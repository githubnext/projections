import ProjectionsExtractor

// The pointers a volatile declaration writes, read as the Engine reads them: `/data/` and the segments below it, each
// a key with its RFC 6901 escapes undone, or `*` for any key or index.
extension WellFormed {
    /// The longest pointer, in UTF-8 bytes, as the Engine bounds it.
    static let maxPointerBytes = 1024

    /// A segment of a pointer under `/data/`.
    enum Segment: Equatable {
        case key(String)
        case any

        static func == (left: Segment, right: Segment) -> Bool {
            switch (left, right) {
            case (.any, .any): true
            case (.key(let left), .key(let right)): left.utf8.elementsEqual(right.utf8)
            default: false
            }
        }
    }

    /// `value`'s segments below `data`, or nil when it isn't a pointer under `/data/` of at most ``maxPointerBytes``.
    static func segments(_ value: JSONValue?) -> [Segment]? {
        guard let pointer = value?.stringValue, pointer.utf8.count <= maxPointerBytes,
            pointer.utf8.starts(with: "/data/".utf8)
        else {
            return nil
        }
        var result: [Segment] = []
        // Split by scalar, as the Engine splits its bytes: a `/` before a combining mark still separates.
        let rest = String(decoding: pointer.utf8.dropFirst("/data/".utf8.count), as: UTF8.self)
        for part in rest.unicodeScalars.split(separator: "/", omittingEmptySubsequences: false) {
            if part.elementsEqual(["*"]) {
                result.append(.any)
                continue
            }
            var key = ""
            var scalars = part.makeIterator()
            while let scalar = scalars.next() {
                guard scalar == "~" else {
                    key.unicodeScalars.append(scalar)
                    continue
                }
                switch scalars.next() {
                case "0": key += "~"
                case "1": key += "/"
                default: return nil
                }
            }
            result.append(.key(key))
        }
        return result
    }

    /// How many `*` segments `segments` has.
    static func wildcards(_ segments: [Segment]) -> Int {
        segments.filter { $0 == .any }.count
    }

    /// Whether two pointers can address overlapping values: one equals the other or holds it, `*` matching any segment.
    static func overlap(_ left: [Segment], _ right: [Segment]) -> Bool {
        zip(left, right).allSatisfy { pair in
            switch pair {
            case (.key(let left), .key(let right)): left.utf8.elementsEqual(right.utf8)
            default: true
            }
        }
    }
}

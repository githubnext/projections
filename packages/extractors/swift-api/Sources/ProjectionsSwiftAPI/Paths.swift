import Foundation

#if canImport(Glibc)
    import Glibc
#elseif canImport(Musl)
    import Musl
#elseif canImport(Darwin)
    import Darwin
#endif

/// Paths on disk outside what the SDK reads from the revision: the package's directory to build in, the build directory
/// the compiler writes its graphs to, and those graphs.
enum Paths {
    /// Whether this is Windows, whose paths also separate at `\` and start at a drive.
    #if os(Windows)
        static let windows = true
    #else
        static let windows = false
    #endif

    /// The directory `relative` names under `base`, checked component by component: it stays below `base` (no root, no
    /// drive, no `..`), no component is a symlink, every parent is a directory, and it exists unless `allowMissing`.
    static func beneath(_ base: String, _ relative: String, allowMissing: Bool) throws -> String {
        let separator = { (scalar: Unicode.Scalar) in scalar == "/" || (windows && scalar == "\\") }
        let rooted =
            relative.unicodeScalars.first.map(separator) == true
            || (windows && relative.utf8.count > 1 && Array(relative.utf8)[1] == UInt8(ascii: ":"))
        let parts = relative.unicodeScalars.split(whereSeparator: separator).map {
            String(String.UnicodeScalarView($0))
        }
        if relative.unicodeScalars.contains("\0") || rooted || parts.contains(where: { Bytes.same($0, "..") }) {
            throw InputError("Path must stay within the repository: \(relative)")
        }
        let components = parts.filter { !Bytes.same($0, ".") }
        var cursor = base
        for (index, component) in components.enumerated() {
            cursor = (cursor as NSString).appendingPathComponent(component)
            let attributes: [FileAttributeKey: Any]
            do {
                attributes = try FileManager.default.attributesOfItem(atPath: cursor)
            } catch {
                if allowMissing, missing(error) {
                    continue
                }
                throw InputError("Cannot access extractor input \(relative): \(error.localizedDescription)")
            }
            let type = attributes[.type] as? FileAttributeType
            if type == .typeSymbolicLink {
                throw InputError("Extractor input may not traverse symlinks: \(relative)")
            } else if index + 1 < components.count, type != .typeDirectory {
                throw InputError("Extractor input parent must be a directory: \(relative)")
            }
        }
        return cursor
    }

    /// Whether `error`, from reading a path's attributes, says nothing is there.
    private static func missing(_ error: any Error) -> Bool {
        let error = error as NSError
        if error.domain == NSCocoaErrorDomain, error.code == NSFileReadNoSuchFileError {
            return true
        }
        let underlying = (error.userInfo[NSUnderlyingErrorKey] as? NSError) ?? error
        return underlying.domain == NSPOSIXErrorDomain && underlying.code == Int(ENOENT)
    }

    /// `path` resolved through every link, as the compiler sees it: on Windows the ordinary spelling, without `\\?\`.
    static func canonical(_ path: String) throws -> String {
        #if os(Windows)
            let resolved = URL(fileURLWithPath: path).resolvingSymlinksInPath()
            let native = resolved.withUnsafeFileSystemRepresentation { $0.map { String(cString: $0) } } ?? path
            return native.strippingPrefix(#"\\?\"#) ?? native
        #else
            guard let resolved = realpath(path, nil) else {
                throw InputError("Cannot access extractor input \(path)")
            }
            defer { free(resolved) }
            return String(cString: resolved)
        #endif
    }

    /// `path` with its separators as `/`: on Windows `\` is one too.
    static func slashed(_ path: String) -> String {
        // Byte by byte, so a `\\` before a combining mark is replaced too.
        guard windows else { return path }
        return String(decoding: path.utf8.map { $0 == UInt8(ascii: "\\") ? UInt8(ascii: "/") : $0 }, as: UTF8.self)
    }

    /// The bytes of the regular file `path`, at most `maxBytes`: a file the compiler wrote outside the revision.
    static func read(_ path: String, maxBytes: Int) throws -> Data {
        let attributes = try FileManager.default.attributesOfItem(atPath: path)
        guard attributes[.type] as? FileAttributeType == .typeRegular else {
            throw InputError("Not a regular file: \(path)")
        }
        guard let handle = FileHandle(forReadingAtPath: path) else { throw InputError("Cannot open \(path)") }
        defer { try? handle.close() }
        var data = Data()
        while let chunk = try handle.read(upToCount: 64 * 1024), !chunk.isEmpty {
            data.append(chunk)
            if data.count > maxBytes {
                throw InputError("\(path) exceeds \(maxBytes) bytes")
            }
        }
        return data
    }
}

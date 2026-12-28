import Foundation

/// Reads from the runner's copy of the revision's files with no links in it (`repository.linkFree.root`), which it gives
/// where the definition's `extractor.linkFree` names the operating system it runs on.
extension RepositoryPaths {
    /// The bytes of the regular file `relative` (repository-relative) in `copy`, the runner's copy of the revision's
    /// files with no links in it (`repository.linkFree.root`), at most `maxBytes`: read by its path, which no link can
    /// redirect, on every platform. Should the copy hold a link after all, a path through it is refused. A file the copy
    /// left out (a link or a special file) reads as absent.
    static func readCopied(_ copy: String, _ relative: String, maxBytes: Int, given: String) throws -> Data {
        let parts = try segments(relative)
        var path = copy
        for (index, segment) in parts.enumerated() {
            path = (path as NSString).appendingPathComponent(segment)
            let attributes = try? FileManager.default.attributesOfItem(atPath: path)
            guard let type = attributes?[.type] as? FileAttributeType else {
                throw ExtractorInputError(
                    message:
                        "Not a regular file: \(relative) isn't in the runner's copy of the revision's files, which "
                        + "leaves out links and special files",
                    path: given)
            }
            if type == .typeSymbolicLink {
                throw ExtractorInputError(
                    message: "Extractor input may not traverse symlinks: \(relative)", path: given)
            } else if index + 1 < parts.count, type != .typeDirectory {
                throw ExtractorInputError(
                    message: "Extractor input parent must be a directory: \(relative)", path: given)
            } else if index + 1 == parts.count, type != .typeRegular {
                throw ExtractorInputError(message: "Not a regular file: \(path)", path: given)
            }
        }
        guard !parts.isEmpty else { throw ExtractorInputError(message: "Not a regular file: \(copy)", path: given) }
        #if os(Windows)
            guard let handle = FileHandle(forReadingAtPath: path) else {
                throw ExtractorInputError(message: "Cannot open \(path)", path: given)
            }
            defer { try? handle.close() }
            // Read to the end, a chunk past the bound at most: the file may grow while it is read.
            var data = Data()
            while true {
                let chunk: Data?
                do {
                    chunk = try handle.read(upToCount: Limits.readChunkBytes)
                } catch {
                    throw ExtractorInputError(message: "Cannot read \(path)", path: given)
                }
                // The end of the file: nil on Windows, empty elsewhere.
                guard let chunk, !chunk.isEmpty else { return data }
                data.append(chunk)
                if data.count > maxBytes {
                    throw ExtractorInputError(message: "\(path) exceeds \(maxBytes) bytes", path: given)
                }
            }
        #else
            // Opened without following a link at any component, as a checkout's file is.
            return try readBeneath(copy, relative, maxBytes: maxBytes)
        #endif
    }
}

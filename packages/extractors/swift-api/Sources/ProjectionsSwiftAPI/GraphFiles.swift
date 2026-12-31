import Foundation
import ProjectionsExtractor

/// The symbol graph files the compiler wrote, outside the revision.
extension Dumps {
    /// The `symbolgraph` folder under a build directory.
    static func find(_ scratch: String) -> String? {
        guard let entries = try? FileManager.default.contentsOfDirectory(atPath: scratch) else { return nil }
        return entries.sorted(by: Bytes.precedes).lazy.map {
            ((scratch as NSString).appendingPathComponent($0) as NSString).appendingPathComponent("symbolgraph")
        }.first { path in
            var directory: ObjCBool = false
            return FileManager.default.fileExists(atPath: path, isDirectory: &directory) && directory.boolValue
        }
    }

    /// Every `*.symbols.json` the compiler wrote in `folder`, in name order.
    static func graphs(_ folder: String) throws -> [JSONValue] {
        let names: [String]
        do {
            names = try FileManager.default.contentsOfDirectory(atPath: folder)
        } catch {
            throw InputError("Cannot read symbol graphs in \(folder): \(error.localizedDescription)")
        }
        let files = names.filter { $0.endsBytes(with: ".symbols.json") }.sorted(by: Bytes.precedes).map {
            (folder as NSString).appendingPathComponent($0)
        }
        if files.isEmpty {
            throw InputError("\(folder) holds no *.symbols.json symbol graphs")
        }
        return try files.map { file in
            let data = try Paths.read(file, maxBytes: maxGraphBytes)
            guard let text = String(validating: data, as: UTF8.self) else {
                throw InputError("A symbol graph isn't UTF-8")
            }
            do {
                return try JSONValue.parse(text)
            } catch {
                throw InputError("\(file) isn't a symbol graph: \(error)")
            }
        }
    }
}

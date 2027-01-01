import Foundation

/// The revision's own files, as the runner listed them, or else as Git lists them or a walk finds them.
enum RevisionFiles {
    /// The paths the runner listed in `file` (`repository.files.file`): a JSON array of them.
    static func listed(_ file: String) throws -> [String] {
        if let data = FileManager.default.contents(atPath: file), let names = (try? JSONValue.parse(data))?.arrayValue {
            let paths = names.compactMap(\.stringValue)
            if paths.count == names.count {
                return paths
            }
        }
        throw ProtocolError(Words.say(Messages.fileListNotPaths, ["file": file]))
    }

    /// Files and symlinks under `directory`, `/`-separated and relative to it, never following a symlinked directory.
    static func walked(_ directory: String) throws -> [String] {
        var names: [String] = []
        try walk(directory, "", &names)
        return names
    }

    private static func walk(_ directory: String, _ prefix: String, _ names: inout [String]) throws {
        let files = FileManager.default
        for entry in try files.contentsOfDirectory(atPath: directory) {
            let path = (directory as NSString).appendingPathComponent(entry)
            let type = (try? files.attributesOfItem(atPath: path)[.type] as? FileAttributeType) ?? nil
            if type == .typeDirectory {
                try walk(path, prefix + entry + "/", &names)
            } else if type == .typeRegular || type == .typeSymbolicLink {
                names.append(prefix + entry)
            }
        }
    }

    /// What Git lists in the checkout `directory`, relative to it: tracked files and untracked ones it doesn't ignore.
    static func gitListed(_ directory: String) throws -> [String] {
        let output = try git(
            ["-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            in: directory)
        let files = FileManager.default
        // A tracked file deleted from the working tree is listed too, and a nested repository as `name/`. A name that
        // isn't UTF-8 is left out, never decoded with replacements into a name Git didn't list.
        return output.split(separator: 0).compactMap { String(validating: $0, as: UTF8.self) }.filter { name in
            guard !name.hasSuffix("/") else { return false }
            let type = try? files.attributesOfItem(atPath: (directory as NSString).appendingPathComponent(name))[.type]
            return type as? FileAttributeType == .typeRegular || type as? FileAttributeType == .typeSymbolicLink
        }
    }

    /// What `git` with `arguments` writes to stdout in `directory`, reading nothing.
    static func git(_ arguments: [String], in directory: String) throws -> Data {
        let output = Pipe()
        let launch = try Launch.start(
            try gitProgram(), arguments, directory: directory, purpose: Launch.gitPurpose
        ) { process in
            process.standardInput = FileHandle.nullDevice
            process.standardError = FileHandle.nullDevice
            process.standardOutput = output
        }
        let data = output.fileHandleForReading.readDataToEndOfFile()
        launch.wait()
        let process = launch.process
        guard process.terminationReason == .exit, process.terminationStatus == 0 else {
            throw ProtocolError("git \(arguments.joined(separator: " ")) failed in \(directory)")
        }
        return data
    }

    /// Git, as this process's `PATH` finds it.
    private static func gitProgram() throws -> String {
        guard let found = ToolPath.resolved("git", environment: ProcessInfo.processInfo.environment, directory: ".")
        else {
            Launch.notStarted("git", purpose: Launch.gitPurpose, directory: "", reason: "No program named git on PATH")
            throw ProtocolError("Git isn't on PATH, so the revision's files can't be listed")
        }
        return found
    }
}

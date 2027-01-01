import Foundation
import ProjectionsExtractor
import Testing

@testable import ProjectionsSwiftAPI

@Suite struct UnitTests {
    @Test func decodesSwiftsPunycode() {
        #expect(Punycode.decode(Array("Caf_dma".utf8)) == "Café")
        #expect(Punycode.decode(Array("Caf_d!a".utf8)) == nil)
    }

    @Test func aFileURINamesItsPathAWindowsDrivesWithoutTheURLsSlash() {
        #expect(Fragments.uriPath("file:///work/app/a.swift") == "/work/app/a.swift")
        #expect(Fragments.uriPath("file:///C:/dev/a.swift") == "C:/dev/a.swift")
        #expect(Fragments.uriPath("https://example.com/a.swift") == nil)
    }

    func declared(_ usr: String, _ constraints: JSONValue = []) -> String? {
        SwiftAPI.declaringModule([
            "identifier": ["precise": .string(usr)], "swiftExtension": ["constraints": constraints],
        ])
    }

    @Test func readsTheDeclaringModuleFromAUSRAsSwiftDemanglesIt() {
        for (usr, module) in [
            ("s:20FoundationNetworking10URLSessionC", "FoundationNetworking"),
            ("s:20FoundationNetworking10URLSessionC6sharedACvpZ", "FoundationNetworking"),
            // An extension's member, and members of a type declared in an extension.
            ("s:20FoundationNetworking10URLSessionC6FacadeE10facadeNameSSvp", "Facade"),
            ("s:20FoundationNetworking10URLSessionC6FacadeE4ModeO8rawValueAFSgSS_tcfc", "Facade"),
            ("s:e:s:6DepKit10DescribingP6FacadeE7summarySSvp", "Facade"),
            // Word substitutions: `FoundationNetworking` and `DateExtras` from words already mangled.
            (
                "s:10Foundation14NSNotificationC4NameV0A10NetworkingE29NSURLCredentialStorageChangedAEvpZ",
                "FoundationNetworking"
            ),
            ("s:20FoundationEssentials4DateV0C6ExtrasE13isDistantPastSbvp", "DateExtras"),
            ("s:6Ledger0A0C10_debugDumpyyF", "Ledger"),
            ("s:So8NSObjectC6FacadeE4nameSSvp", "Facade"),
            ("s:Si6FacadeE7doubledSivp", "Facade"),
            ("s:SY", "Swift"),
            ("s:e:s:20FoundationEssentials11JSONDecoderCs:9Alamofire11DataDecoderP", nil),
            ("c:objc(cs)NSObject", nil),
            ("s:So8NSObjectC", nil),
        ] as [(String, String?)] {
            #expect(declared(usr) == module, "\(usr)")
        }
        // A constrained extension's module comes before its generic signature, however its context nests.
        let constrained: JSONValue = [["kind": "sameType", "lhs": "Element", "rhs": "Int"]]
        #expect(declared("s:Sa5ReproSiRszlE5totalSivp", constrained) == "Repro")
        #expect(
            declared("s:20FoundationNetworking10URLSessionC6DepKitE4ModeO5ReproSiRszlE4nameSSvp", constrained)
                == "Repro")
        // A type declared in another module's extension: its members are the innermost extension's module's.
        #expect(declared("s:20FoundationNetworking10URLSessionC6DepKitE4ModeO6FacadeE4nameSSvp") == "Facade")
        // A Punycode identifier (`Café`) is read as Swift's demangler reads it, and one it can't read says nothing.
        #expect(declared("s:6DepKit007Caf_dmaV6FacadeE4nameSSvp") == "Facade")
        #expect(declared("s:6DepKit007Caf_d!aV6FacadeE4nameSSvp") == nil)
        // A substitution's number beyond any read, however large, says nothing.
        #expect(declared("s:1XA9223372036854775807_") == nil)
        // So does an identifier's length, Punycode's too, past the text's end.
        #expect(declared("s:9223372036854775807") == nil)
        #expect(declared("s:009223372036854775807") == nil)
        // A substitution names an identifier read before: `Ledger.Ledger`, extended in Facade.
        #expect(declared("s:6LedgerAAC6FacadeE4nameSSvp") == "Facade")
        // And past a constrained extension's generic signature, to an extension nested in it.
        for constraints in [[], constrained] as [JSONValue] {
            #expect(declared("s:Sa6DepKitSiRszlE4ModeO6FacadeE4nameSSvp", constraints) == "Facade")
        }
    }

    func declaration(_ parts: [(String, String)]) -> JSONValue {
        .array(parts.map { ["kind": .string($0.0), "spelling": .string($0.1)] })
    }

    @Test func aPackagePathIsReadAsTheProjectsFilesAreWritten() {
        #expect(Dumps.normalized("./Packages//Ledger/.") == "Packages/Ledger")
        #expect(Dumps.normalized(".") == ".")
        // A directory whose name starts with a combining mark: its `/` still separates, as the project's files are written.
        #expect(Bytes(Dumps.normalized("./\u{301}pkg/.")) == Bytes("\u{301}pkg"))
        // A Windows path's separators are the project's `/`; elsewhere `\\` is part of a name.
        #expect(Dumps.normalized("Packages\\Ledger") == (Paths.windows ? "Packages/Ledger" : "Packages\\Ledger"))
    }

    @Test func readsTypesAndParametersFromFragments() {
        let property = declaration([
            ("keyword", "var"), ("text", " "), ("identifier", "entries"), ("text", ": "), ("typeIdentifier", "Store"),
            ("text", " { "), ("keyword", "get"), ("text", " }"),
        ])
        #expect(Fragments.declaredType(property) == "Store")
        let method = declaration([
            ("keyword", "func"), ("text", " "), ("identifier", "balance"), ("text", "<T>(in currency: "),
            ("typeIdentifier", "String"), ("text", ", by: ("), ("typeIdentifier", "Int"), ("text", ") -> "),
            ("typeIdentifier", "Bool"), ("text", ", rates: [String : Double] = [:], _ values: inout "),
            ("typeIdentifier", "Int"), ("text", "...) -> "), ("typeIdentifier", "Amount"),
        ])
        let shown = Fragments.parameters(method)
        #expect(shown.count == 4)
        #expect(shown[2].defaultValue == "[:]")
        #expect(shown[3].variadic && shown[3].byReference)
        let initializer = declaration([
            ("keyword", "init"), ("text", "("), ("externalParam", "memo"), ("text", ": "), ("typeIdentifier", "String"),
            ("text", "? = nil)"),
        ])
        #expect(Fragments.parameters(initializer)[0].defaultValue == "nil")
        let tricky = declaration([
            ("keyword", "func"), ("text", " "), ("identifier", "f"), ("text", "(message: "),
            ("typeIdentifier", "String"),
            ("text", " = \"a, (b) = ...\", raw: "), ("typeIdentifier", "String"), ("text", " = #\"x\\\"y\"#, count: "),
            ("typeIdentifier", "Int"), ("text", " = 0)"),
        ])
        let parameters = Fragments.parameters(tricky)
        #expect(parameters.count == 3)
        #expect(parameters[0] == Fragments.Shown(defaultValue: "\"a, (b) = ...\""))
        #expect(parameters[1].defaultValue == "#\"x\\\"y\"#")
        #expect(parameters[2].defaultValue == "0")
        // An interpolation's own literals don't end the literal around it.
        let interpolated = declaration([
            ("keyword", "func"), ("text", " "), ("identifier", "f"), ("text", "(message: "),
            ("typeIdentifier", "String"), ("text", " = \"x \\(String(\"a,b\"))\", count: "),
            ("typeIdentifier", "Int"), ("text", " = 0)"),
        ])
        let interpolatedParameters = Fragments.parameters(interpolated)
        #expect(interpolatedParameters.count == 2)
        #expect(interpolatedParameters.first?.defaultValue == "\"x \\(String(\"a,b\"))\"")
        #expect(interpolatedParameters.last?.defaultValue == "0")
        // Nor do a comment's parentheses in an interpolation.
        let commented = declaration([
            ("keyword", "func"), ("text", " "), ("identifier", "f"), ("text", "(message: "),
            ("typeIdentifier", "String"), ("text", " = \"\\(/* ( */ value)\", count: "),
            ("typeIdentifier", "Int"), ("text", " = 0)"),
        ])
        let commentedParameters = Fragments.parameters(commented)
        #expect(commentedParameters.count == 2)
        #expect(commentedParameters.first?.defaultValue == "\"\\(/* ( */ value)\"")
        #expect(commentedParameters.last?.defaultValue == "0")
        let alias = declaration([
            ("keyword", "typealias"), ("text", " "), ("identifier", "Rates"), ("text", " = ["),
            ("typeIdentifier", "String"),
            ("text", "]"),
        ])
        #expect(Fragments.aliased(alias) == "[String]")
    }

    @Test func readsLocatedCompilerErrorsAfterSwiftPMProgressAndNotItsOwn() {
        let said =
            "[9 / 13] Alamofire/w/Source/Retrier.swift:26:8: error: no such module 'Network'\n"
            + "    |        `- error: no such module 'Network'\n"
            + "/elsewhere/A.swift:3: \u{1b}[1;31merror: \u{1b}[1;39mexpected '}'\u{1b}[0;0m\n"
            + "[10 / 13] Dep/elsewhere/A.swift:3: error: expected '}'\n" + "error: Build failed\n"
            + "/w/Source/Retrier.swift:26:8: error: no such module 'Network'\n"
            + "warning: 'w': /w/Package.swift:32:45: warning: deprecated\n"
        #expect(
            Build.errors(said, root: "/w") == [
                Build.CompilerError(
                    path: "Source/Retrier.swift", inProject: true, line: 26, column: 8,
                    message: "no such module 'Network'"),
                Build.CompilerError(
                    path: "/elsewhere/A.swift", inProject: false, line: 3, column: nil, message: "expected '}'"),
            ])
        // Files whose names differ only in their Unicode normalization are two, as their bytes are.
        let twoFiles = "/w/Caf\u{E9}.swift:1:1: error: expected '}'\n/w/Cafe\u{301}.swift:1:1: error: expected '}'\n"
        #expect(Build.errors(twoFiles, root: "/w").count == 2)
        #expect(Build.authored("no such module 'Network'") == "no such module Network")
        #expect(Build.authored("no such module 'Net work'") == "no such module")
        #expect(Build.authored("no such module '\(String(repeating: "N", count: 65))'") == "no such module")
        #expect(Build.authored("cannot find 'token-s3cr3t' in scope") == "a compiler error")
        #expect(Build.withoutProgress("[1 / 2] App C:\\w\\A.swift") == "C:\\w\\A.swift")
    }

    func symbol(_ usr: String, _ path: [String], _ kind: String) -> JSONValue {
        [
            "identifier": ["precise": .string(usr)], "pathComponents": .array(path.map(JSONValue.string)),
            "kind": ["identifier": .string(kind)], "names": ["title": .string(path.last ?? "")],
        ]
    }

    @Test func aMemberAnotherModuleDeclaresIsNeverThePackagesForItsType() {
        // DepKit extends the package's own Core.Amount: its member stays DepKit's, and Facade re-exports DepKit.
        var graphs: [JSONValue] = [
            [
                "module": ["name": "Facade"],
                "symbols": [
                    symbol("s:4Core6AmountV", ["Amount"], "swift.struct"),
                    symbol("s:4Core6AmountV6DepKitE4nameSSvp", ["Amount", "name"], "swift.property"),
                ],
                "relationships": [
                    ["kind": "memberOf", "source": "s:4Core6AmountV6DepKitE4nameSSvp", "target": "s:4Core6AmountV"]
                ],
            ]
        ]
        let reexported = SwiftAPI.leaveOutReexported(&graphs, package: ["Facade", "Core"]) { _ in true }
        #expect(
            graphs[0]["symbols"].items.compactMap { $0["identifier"]["precise"].stringValue } == ["s:4Core6AmountV"])
        #expect(reexported.map(\.module) == ["Facade"])
        #expect(reexported.first?.sources == ["DepKit"])
    }

    @Test func aConformanceBeforeTheMembersOfACTypeStillMovesToItsBlock() {
        // A C type's identifier names no module: its block takes the module from the member the package adds to it.
        let member = symbol("s:So6WidgetV6FacadeE4nameSSvp", ["Widget", "name"], "swift.property").setting(
            "swiftExtension", ["extendedModule": "CWidgets", "typeKind": "swift.struct"])
        var graphs: [JSONValue] = [
            [
                "module": ["name": "Facade"],
                "symbols": [
                    symbol("c:@S@Widget", ["Widget"], "swift.struct"),
                    symbol("s:6Facade5NamedP", ["Named"], "swift.protocol"), member,
                ],
                "relationships": [
                    ["kind": "conformsTo", "source": "c:@S@Widget", "target": "s:6Facade5NamedP"],
                    ["kind": "memberOf", "source": "s:So6WidgetV6FacadeE4nameSSvp", "target": "c:@S@Widget"],
                ],
            ]
        ]
        _ = SwiftAPI.leaveOutReexported(&graphs, package: ["Facade"]) { _ in false }
        let relationships = graphs[0]["relationships"].items
        #expect(
            relationships.contains {
                $0["kind"] == "conformsTo" && $0["source"] == "s:e:c:@S@Widget" && $0["target"] == "s:6Facade5NamedP"
            })
        #expect(relationships.contains { $0["kind"] == "memberOf" && $0["target"] == "s:e:c:@S@Widget" })
    }
}

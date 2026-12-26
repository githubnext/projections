// A module of the package, a package dependency's module and, on Linux, a toolchain module, all re-exported.
@_exported import Core
@_exported import DepKit
@_exported import DateExtras
#if canImport(FoundationNetworking)
@_exported import FoundationNetworking
#endif
import Foundation

public protocol Named {
    var name: String { get }
}

public struct Client {
    public init() {}
    public func send(_ request: URLRequest) {}
}

public enum Kind: String {
    case plain
}

extension Amount: Named {
    public var name: String { "amount" }
}

public struct Widget {
    public init() {}
    public var size: Int { 1 }
}

public protocol Describing {
    var summary: String { get }
}

// Declarations that share a path, and so an ID.
public struct Box<Value> {
    public var value: Value

    public init(value: Value) {
        self.value = value
    }

    public static var shared: Int { 0 }
    public var shared: Int { 1 }

    public func describe(_ other: Int) -> String { "\(other)" }
    public func describe(_ other: String) -> String { other }
}

extension Box where Value == Bool {
    public var flag: Bool { value }
    public subscript(index: Int) -> Bool { value }
    public typealias Element = Bool
    public func describe() -> String { "bool" }
}

extension Box where Value == Int {
    public var flag: Bool { value != 0 }
    public subscript(index: Int) -> Int { value }
    public typealias Element = Int
    public func describe() -> String { "int" }
}

extension Box where Value: Equatable {
    public var comparable: Bool { true }
}

extension Box where Value: Hashable {
    public var comparable: Bool { false }
}

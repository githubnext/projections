extension Array where Element == Int {
    public var total: Int { reduce(0, +) }
}

extension Array where Element == Double {
    public var total: Double { reduce(0, +) }
}

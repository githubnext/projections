public struct Validation<Value> {
    public let isValid: (Value) -> Bool
}

extension Validation where Value == Bool {
    public static let required = Validation<Bool>(isValid: { $0 })
}

extension Validation where Value == Int {
    public static let required = Validation<Int>(isValid: { $0 != 0 })
}

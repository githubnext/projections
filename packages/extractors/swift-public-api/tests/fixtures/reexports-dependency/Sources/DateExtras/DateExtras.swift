import Foundation

// A module of extensions only.
extension Date {
    public var isDistantPast: Bool { self == .distantPast }
}

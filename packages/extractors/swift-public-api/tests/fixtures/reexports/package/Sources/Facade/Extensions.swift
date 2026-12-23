import Foundation

extension URLSession {
    public var facadeName: String { "session" }
}

extension URLCache: Named {
    public var name: String { "cache" }
}

extension Widget: Named {
    public var name: String { "widget" }
}

extension Notification.Name {
    public static let facadeDidStart = Notification.Name("FacadeDidStart")
}

extension URLSession {
    public enum Mode: String {
        case eager
    }
}

extension Describing {
    public var summary: String { "described" }
}

import Foundation

struct Card: Codable {
    var devices: [Device] = []
    var language = ""

    private static let usual = "group.dev.henny.vibebird"

    private static let group: String = {
        guard let file = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"), let data = try? Data(contentsOf: file),
              let start = data.range(of: Data("<?xml".utf8)),
              let end = data.range(of: Data("</plist>".utf8), in: start.lowerBound..<data.endIndex),
              let plist = try? PropertyListSerialization.propertyList(from: Data(data[start.lowerBound..<end.upperBound]), format: nil),
              let rights = (plist as? [String: Any])?["Entitlements"] as? [String: Any],
              let groups = rights["com.apple.security.application-groups"] as? [String]
        else { return usual }
        return groups.first { $0.hasPrefix(usual) } ?? groups.first ?? usual
    }()

    private static var file: URL? {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)?.appending(path: "karte.json")
    }

    static func load() -> Card? {
        file.flatMap { try? Data(contentsOf: $0) }.flatMap { try? JSONDecoder().decode(Card.self, from: $0) }
    }

    func store() {
        guard let file = Card.file, let data = try? JSONEncoder().encode(self) else { return }
        try? data.write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }
}

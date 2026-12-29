import Foundation

enum Art: String, Codable {
    case desktop, server, plain, unknown

    init(_ kind: Kind) {
        switch kind {
        case .desktop: self = .desktop
        case .server: self = .server
        case .plain: self = .plain
        case .silent: self = .unknown
        }
    }

    var kind: Kind {
        switch self {
        case .desktop: .desktop
        case .server: .server
        case .plain: .plain
        case .unknown: .plain
        }
    }
}

struct Wire: Codable, Hashable {
    var mac: [UInt8]
    var address: String
    var prefix: UInt8
}

struct Device: Codable, Identifiable, Hashable {
    var address: String
    var name: String
    var nick = ""
    var manual = false
    var art = Art.unknown
    var stage = false
    var system = ""
    var version = ""
    var milliseconds = 0.0
    var last: Date?
    var user = ""
    var identity: String?
    var stageIdentity: String?
    var wires: [Wire] = []

    var id: String { address }
    var title: String { nick.isEmpty ? name : nick }
    var isOurs: Bool { art == .desktop || art == .server }
    var hasScreen: Bool { art == .desktop }

    var isCurrent: Bool {
        let parts = version.split(separator: ".").map { Int($0) ?? 0 } + [0, 0]
        return isOurs && (parts[0], parts[1]) >= (0, 9)
    }

    var isPhone: Bool {
        let words = name.lowercased()
        return ["iphone", "ipad", "android", "pixel", "galaxy"].contains { words.contains($0) }
    }

    var systemName: String {
        if !system.isEmpty { return system }
        if isPhone { return say("Handy") }
        return art == .plain ? "SSH" : say("Unbekanntes System")
    }

    var logo: Logo {
        let words = "\(system) \(name)".lowercased()
        if !system.isEmpty {
            for name in ["windows", "ubuntu", "debian"] where words.contains(name) {
                return Logo(rawValue: name) ?? .linux
            }
            return .linux
        }
        if ["iphone", "ipad", "macbook", "imac"].contains(where: { words.contains($0) }) { return .apple }
        if ["android", "pixel", "galaxy"].contains(where: { words.contains($0) }) { return .android }
        return .unknown
    }

    mutating func learn(_ found: Found) {
        guard found.kind != .silent else { return }
        art = Art(found.kind)
        stage = found.stage
        if !found.system.isEmpty { system = found.system }
        if !found.version.isEmpty { version = found.version }
        milliseconds = Double(found.milliseconds)
        last = .now
    }

    func target(stage wanted: Bool, password: String?, key: String?) -> Target {
        let deep = wanted && stage
        return Target(
            name: title, address: address, kind: art.kind, stage: deep, version: version, port: nil, user: user,
            password: password, key: key, known: deep ? stageIdentity : identity
        )
    }
}

enum Logo: String {
    case windows, ubuntu, debian, linux, apple, android, unknown
}

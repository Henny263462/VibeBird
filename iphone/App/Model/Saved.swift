import SwiftUI

enum Look: String, Codable, CaseIterable, Identifiable {
    case system, light, dark

    var id: Self { self }

    var label: String {
        switch self {
        case .system: say("Wie das iPhone")
        case .light: say("Hell")
        case .dark: say("Dunkel")
        }
    }

    var scheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
}

enum Touch: String, Codable, CaseIterable, Identifiable {
    case pad, finger

    var id: Self { self }
    var label: String { self == .pad ? say("Mauspad") : say("Finger") }
    var symbol: String { self == .pad ? "cursorarrow" : "hand.tap" }
}

struct ScreenPlan: Codable, Equatable {
    var gaming = false
    var frames = 60
    var megabits = 0
    var percent = 100
    var sound = true
    var clipboard = true
    var stats = false
    var touch = Touch.pad
    var pace = 1.3

    var wish: Wish {
        Wish(
            gaming: gaming, frames: UInt16(frames), megabits: UInt16(megabits), percent: UInt8(percent), sound: sound,
            clipboard: clipboard
        )
    }
}

struct Pen: Codable, Equatable {
    var theme = 0
    var size = 13.0
}

struct Saved: Codable {
    var devices: [Device] = []
    var source: String?
    var look = Look.system
    var locked = false
    var usual = ScreenPlan()
    var plans: [String: ScreenPlan] = [:]
    var pen = Pen()
    var hiddenFiles = false
    var sort = Sort.name
    var falling = false
    var arrived: [Arrival] = []

    static var file: URL { URL.applicationSupportDirectory.appending(path: "einstellungen.json") }

    static func load() -> Saved {
        guard let data = try? Data(contentsOf: file) else { return Saved() }
        return (try? JSONDecoder().decode(Saved.self, from: data)) ?? Saved()
    }

    func store() {
        try? FileManager.default.createDirectory(at: .applicationSupportDirectory, withIntermediateDirectories: true)
        try? JSONEncoder().encode(self).write(to: Self.file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        Card(devices: devices.filter(\.isCurrent), language: Speech.code).store()
    }
}

enum Sort: String, Codable, CaseIterable, Identifiable {
    case name, changed, size

    var id: Self { self }

    var label: String {
        switch self {
        case .name: say("Name")
        case .changed: say("Geändert")
        case .size: say("Größe")
        }
    }
}

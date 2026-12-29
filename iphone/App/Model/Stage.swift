#if DEBUG
import Foundation

enum Stage {
    static let isOn = ProcessInfo.processInfo.arguments.contains("-buehne")
    static let isEmpty = ProcessInfo.processInfo.arguments.contains("-leer")

    static let hasPost = ProcessInfo.processInfo.arguments.contains("-post")

    static func prepare() {
        guard isOn else { return }
        try? FileManager.default.removeItem(at: Saved.file)
        for old in (try? FileManager.default.contentsOfDirectory(at: .documentsDirectory, includingPropertiesForKeys: nil)) ?? [] {
            try? FileManager.default.removeItem(at: old)
        }
        guard !isEmpty else { return }
        var saved = Saved()
        var asleep = Device(address: "127.0.0.9", name: "Wohnzimmer", manual: true, art: .desktop, system: "Windows 10", version: "9.9.9")
        asleep.wires = [Wire(mac: [2, 0, 0, 0, 0, 9], address: "192.0.2.14", prefix: 24)]
        saved.devices = [Device(address: "127.0.0.1", name: "Arbeitszimmer", manual: true), asleep]
        saved.store()
    }
}
#endif

#if DEBUG
import Foundation

enum Stage {
    static let isOn = ProcessInfo.processInfo.arguments.contains("-buehne")
    static let isEmpty = ProcessInfo.processInfo.arguments.contains("-leer")

    static func prepare() {
        guard isOn else { return }
        try? FileManager.default.removeItem(at: Saved.file)
        guard !isEmpty else { return }
        var saved = Saved()
        saved.devices = [Device(address: "127.0.0.1", name: "Arbeitszimmer", manual: true)]
        saved.store()
    }
}
#endif

import Foundation

struct Arrival: Codable, Identifiable, Equatable {
    var id: String
    var from: String
    var date = Date.now
    var names: [String] = []
    var text: String?

    var files: [URL] {
        names.map { URL.documentsDirectory.appending(path: $0) }.filter { FileManager.default.fileExists(atPath: $0.path(percentEncoded: false)) }
    }

    var isThere: Bool { text != nil || !files.isEmpty }
}

struct Waiting: Identifiable, Equatable {
    let device: Device
    let letter: Letter
    var id: String { letter.id }
}

@MainActor @Observable
final class Inbox {
    static let large: UInt64 = 100_000_000
    static let keep: TimeInterval = 7 * 86_400

    var waiting: [Waiting] = []
    var loads: [Transfer] = []
    @ObservationIgnored weak var hub: Hub?
    @ObservationIgnored private var busy: Set<String> = []
    @ObservationIgnored private var wanted: Set<String> = []
    @ObservationIgnored private var refused: Set<String> = []

    func look() {
        guard let hub, hub.isActive else { return }
        #if DEBUG
        if Stage.isOn, !Stage.hasPost { return }
        #endif
        for device in hub.devices where device.hasScreen && device.isCurrent && hub.online.contains(device.id) {
            Task { await empty(device) }
        }
    }

    func want(_ one: Waiting) {
        wanted.insert(one.id)
        refused.remove(one.id)
        waiting.removeAll { $0.id == one.id }
        Task { await empty(one.device) }
    }

    private func empty(_ device: Device) async {
        guard busy.insert(device.address).inserted else { return }
        defer { busy.remove(device.address) }
        guard let door = try? await Door.open(target: device.target(stage: false, password: nil, key: nil)) else { return }
        defer { Task { await door.close() } }
        let identity = door.identity()
        hub?.change(device.address) { $0.identity = $0.identity ?? identity }
        await hub?.care.learn(device.address, from: door)
        guard let post = try? await door.post() else { return }
        let letters = await post.letters()
        waiting.removeAll { $0.device.address == device.address }
        for letter in letters {
            if hub?.saved.arrived.contains(where: { $0.id == letter.id }) == true {
                try? await post.done(id: letter.id)
            } else if letter.size > Inbox.large || refused.contains(letter.id), !wanted.contains(letter.id) {
                waiting.append(Waiting(device: device, letter: letter))
            } else {
                await take(letter, from: post, of: device)
            }
        }
    }

    private func take(_ letter: Letter, from post: Post, of device: Device) async {
        var arrival = Arrival(id: letter.id, from: device.title, text: letter.text)
        if letter.text == nil {
            let transfer = Transfer(name: letter.label, up: false)
            loads.append(transfer)
            let watching = Task { await transfer.watch() }
            defer {
                watching.cancel()
                loads.removeAll { $0.id == transfer.id }
            }
            do {
                let folder = URL.documentsDirectory.path(percentEncoded: false)
                arrival.names = try await post.take(id: letter.id, folder: folder, load: transfer.load).map { ($0 as NSString).lastPathComponent }
            } catch {
                wanted.remove(letter.id)
                guard transfer.isCancelled else { return }
                refused.insert(letter.id)
                waiting.append(Waiting(device: device, letter: letter))
                return
            }
        }
        hub?.saved.arrived.insert(arrival, at: 0)
        try? await post.done(id: letter.id)
    }
}

extension Letter {
    var label: String {
        if let text { return Things.text(text).label }
        return names.count == 1 ? names[0] : say("{} Dateien", names.count)
    }
}

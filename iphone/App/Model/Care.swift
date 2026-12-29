import Foundation

@MainActor @Observable
final class Care {
    static let patience: TimeInterval = 120

    var shells: [String: [Running]] = [:]
    var waking: Set<String> = []
    var problems: [String: String] = [:]
    @ObservationIgnored weak var hub: Hub?
    @ObservationIgnored private var learned: Set<String> = []

    private func open(_ address: String) async throws -> Door {
        guard let device = hub?.device(address) else { throw CancellationError() }
        return try await Door.open(target: device.target(stage: false, password: nil, key: nil))
    }

    func learn(_ address: String, from door: Door) async {
        guard !learned.contains(address), hub?.device(address)?.hasScreen == true, let lans = try? await door.lans() else { return }
        learned.insert(address)
        guard !lans.isEmpty else { return }
        hub?.change(address) { $0.wires = lans.map { Wire(mac: Array($0.mac), address: $0.address, prefix: $0.prefix) } }
    }

    func watch(_ address: String) async {
        var door: Door?
        while !Task.isCancelled {
            if door?.isClosed() ?? true { door = try? await open(address) }
            if let door {
                if let all = try? await door.shells(), !Task.isCancelled { show(all, on: address) }
                await learn(address, from: door)
            }
            try? await Task.sleep(for: .seconds(6))
        }
        await door?.close()
    }

    private func show(_ all: [Running], on address: String) {
        let old = shells[address] ?? []
        guard !all.elementsEqual(old, by: { $0.looksLike($1) }) else { return }
        shells[address] = all
    }

    func end(_ running: Running, on address: String) {
        shells[address]?.removeAll { $0.id == running.id }
        Task {
            guard let door = try? await open(address) else { return }
            try? await door.endShell(id: running.id)
            await door.close()
        }
    }

    func act(_ deed: Deed, on address: String) async {
        problems[address] = nil
        do {
            let door = try await open(address)
            defer { Task { await door.close() } }
            try await door.power(deed: deed)
        } catch {
            problems[address] = words(error)
            return
        }
        guard deed != .lock else { return }
        try? await Task.sleep(for: .seconds(8))
        await hub?.look(at: [address])
    }

    func wake(_ address: String) async {
        guard let hub, let device = hub.device(address), !device.wires.isEmpty, waking.insert(address).inserted else { return }
        defer { waking.remove(address) }
        problems[address] = nil
        let lans = device.wires.map { Lan(mac: Data($0.mac), address: $0.address, prefix: $0.prefix) }
        let helpers = hub.devices.filter { $0.isCurrent && $0.address != address && hub.online.contains($0.address) }
        var doors: [Door] = []
        for helper in helpers {
            if let door = try? await open(helper.address) { doors.append(door) }
        }
        let (begun, ready) = (Date.now, doors)
        defer { Task { for door in ready { await door.close() } } }
        var called = false
        while Date.now.timeIntervalSince(begun) < Care.patience {
            for door in ready where (try? await door.wake(lans: lans)) == true { called = true }
            guard called else { break }
            try? await Task.sleep(for: .seconds(4))
            await hub.look(at: [address])
            if hub.online.contains(address) { return }
        }
        problems[address] = called
            ? say("{} ist nicht aufgewacht. Ist „Wake on LAN“ dort im BIOS eingeschaltet?", device.title)
            : say("Zum Einschalten muss ein anderes Gerät mit VibeBird im selben Netz wie {} an sein.", device.title)
    }
}

private extension Running {
    func looksLike(_ other: Running) -> Bool {
        id == other.id && title == other.title && busy == other.busy && age / 60 == other.age / 60
    }
}

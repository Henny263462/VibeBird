import SwiftUI
import UIKit

enum Route: Hashable {
    case device(String)
    case terminal(String, UUID)
    case files(String, String)
}

struct ScreenVisit: Identifiable, Equatable {
    let address: String
    var id: String { address }
}

@MainActor @Observable
final class Hub {
    var saved: Saved { didSet { saved.store() } }
    var online: Set<String> = []
    var asked: Set<String> = []
    var path: [Route] = []
    var visit: ScreenVisit?
    var ownAddress: String?
    var isLooking = false
    var listed: Date?
    var isActive = true {
        didSet { if isActive != oldValue { terminals.changed(to: isActive) } }
    }
    var sendings: [Sending] = []
    let terminals = Terminals()
    let inbox = Inbox()
    let care = Care()
    let pulse = Pulse()
    @ObservationIgnored private var drawers: [String: Drawer] = [:]

    init() {
        #if DEBUG
        Stage.prepare()
        #endif
        saved = Saved.load()
        saved.arrived.removeAll { $0.date.timeIntervalSinceNow < -Inbox.keep }
        saved.store()
        ownAddress = Hub.address()
        inbox.hub = self
        care.hub = self
        Drawer.sweep()
    }

    static func address() -> String? {
        #if DEBUG
        if Stage.isOn { return "100.64.0.9" }
        #endif
        return netbirdAddress()
    }

    var devices: [Device] {
        saved.devices.sorted { left, right in
            let (first, second) = (online.contains(left.id), online.contains(right.id))
            if first != second { return first }
            return left.title.localizedStandardCompare(right.title) == .orderedAscending
        }
    }

    func device(_ address: String) -> Device? {
        saved.devices.first { $0.address == address }
    }

    func change(_ address: String, _ edit: (inout Device) -> Void) {
        guard let place = saved.devices.firstIndex(where: { $0.address == address }) else { return }
        var device = saved.devices[place]
        edit(&device)
        if device != saved.devices[place] { saved.devices[place] = device }
    }

    func forget(_ address: String) {
        saved.devices.removeAll { $0.address == address }
        saved.plans[address] = nil
        online.remove(address)
        if saved.source == address { saved.source = nil }
        Secrets.forget(address)
    }

    func plan(_ address: String) -> ScreenPlan {
        saved.plans[address] ?? saved.usual
    }

    func drawer(_ address: String) -> Drawer {
        if let drawer = drawers[address] { return drawer }
        let drawer = Drawer(address: address, hub: self)
        drawers[address] = drawer
        return drawer
    }

    func open(_ url: URL) {
        guard url.scheme == "vibebird", let address = url.host(), device(address) != nil else { return }
        path = [.device(address)]
    }

    func refresh() async {
        guard !isLooking else { return }
        isLooking = true
        defer { isLooking = false }
        ownAddress = Hub.address()
        await look(at: saved.devices.map(\.address))
        inbox.look()
        guard let fresh = await askForPeers() else { return }
        await look(at: fresh)
        inbox.look()
    }

    func look(at addresses: [String]) async {
        await withTaskGroup(of: (String, Found?).self) { group in
            for address in addresses {
                group.addTask { (address, try? await VibeBird.look(address: address)) }
            }
            for await (address, found) in group {
                if !asked.contains(address) { asked.insert(address) }
                if let found, found.kind != .silent {
                    heard(found, from: address)
                } else if online.contains(address) {
                    online.remove(address)
                    if let seen = pulse.seen[address] { change(address) { $0.last = seen } }
                }
            }
        }
    }

    private func heard(_ found: Found, from address: String) {
        pulse.beat(address, Double(found.milliseconds))
        if !online.contains(address) { online.insert(address) }
        change(address) { device in
            device.learn(found)
            if (device.last ?? .distantPast).timeIntervalSinceNow < -Pulse.keep { device.last = .now }
        }
    }

    private func askForPeers() async -> [String]? {
        let able = devices.filter { $0.isOurs && online.contains($0.id) && !($0.art == .desktop && $0.version.isEmpty) }
        let sources = able.sorted { left, _ in left.address == saved.source }
        for source in sources {
            guard let door = try? await Door.open(target: source.target(stage: false, password: nil, key: nil)) else { continue }
            let peers = try? await door.peers()
            await door.close()
            guard let peers, !peers.isEmpty else { continue }
            return merge(peers, from: source.address)
        }
        return nil
    }

    func merge(_ peers: [Peer], from source: String) -> [String] {
        let known = Set(saved.devices.map(\.address))
        let told = Set(peers.map(\.address))
        var devices = saved.devices.filter { $0.manual || told.contains($0.address) || $0.address == source }
        for peer in peers where peer.address != ownAddress && !peer.name.isEmpty {
            if let place = devices.firstIndex(where: { $0.address == peer.address }) {
                devices[place].name = peer.name
            } else {
                devices.append(Device(address: peer.address, name: peer.name))
            }
        }
        if saved.devices != devices { saved.devices = devices }
        if saved.source != source { saved.source = source }
        listed = .now
        return devices.map(\.address).filter { !known.contains($0) }
    }

    func add(_ address: String, name: String) async throws {
        let found = try await VibeBird.look(address: address)
        guard found.kind != .silent else {
            throw Trouble.Failed(reason: say("Unter {} antwortet niemand. Ist das Gerät an und NetBird auf dem iPhone verbunden?", address))
        }
        saved.devices.removeAll { $0.address == address }
        var device = Device(address: address, name: name.isEmpty ? address : name, nick: name, manual: true)
        device.learn(found)
        device.last = .now
        saved.devices.append(device)
        pulse.beat(address, Double(found.milliseconds))
        online.insert(address)
        asked.insert(address)
        if device.isOurs { await refresh() }
    }
}

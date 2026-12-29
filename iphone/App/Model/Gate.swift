import SwiftUI

@MainActor @Observable
final class Gate {
    enum State: Equatable {
        case opening
        case login(wrong: Bool)
        case changed(String)
        case failed(String)
        case open
    }

    let address: String
    let stage: Bool
    var state = State.opening
    @ObservationIgnored private weak var hub: Hub?
    @ObservationIgnored private var work: ((Door) async throws -> Void)?
    @ObservationIgnored private var running: Task<Void, Never>?
    @ObservationIgnored private(set) var door: Door?

    init(address: String, stage: Bool = false, hub: Hub) {
        self.address = address
        self.stage = stage
        self.hub = hub
    }

    var device: Device? { hub?.device(address) }

    func pass(_ work: @escaping (Door) async throws -> Void) {
        self.work = work
        again()
    }

    func again() {
        running?.cancel()
        state = .opening
        running = Task { await enter() }
    }

    private func enter() async {
        guard let hub, let device = hub.device(address), let work else { return }
        if device.art == .plain, device.user.isEmpty {
            state = .login(wrong: false)
            return
        }
        let secret = device.isOurs ? Secret() : Secrets.read(address)
        do {
            let door = try await Door.open(target: device.target(stage: stage, password: secret.password, key: secret.key))
            if Task.isCancelled { return await door.close() }
            let identity = door.identity()
            hub.change(address) { device in
                if stage && device.stage { device.stageIdentity = identity } else { device.identity = identity }
            }
            self.door = door
            try await work(door)
            if !Task.isCancelled { state = .open }
        } catch let trouble as Trouble {
            if !Task.isCancelled { fail(trouble) }
        } catch {
            if !Task.isCancelled { state = .failed(error.localizedDescription) }
        }
    }

    private func fail(_ trouble: Trouble) {
        switch trouble {
        case .Access(let wrong): state = .login(wrong: wrong)
        case .Changed(let found): state = .changed(found)
        case .Failed(let reason): state = .failed(reason)
        }
    }

    func signIn(user: String, secret: Secret) {
        hub?.change(address) { $0.user = user }
        Secrets.write(secret, for: address)
        again()
    }

    func trust(_ found: String) {
        hub?.change(address) { device in
            if stage && device.stage { device.stageIdentity = found } else { device.identity = found }
        }
        again()
    }

    func leave() {
        running?.cancel()
        let door = door
        self.door = nil
        Task { await door?.close() }
    }
}

extension Trouble {
    var words: String {
        switch self {
        case .Access(let wrong): wrong ? say("Benutzer oder Passwort stimmt nicht.") : say("Benutzer oder Passwort fehlt.")
        case .Changed: say("Das Gerät hat eine andere Kennung als beim letzten Mal.")
        case .Failed(let reason): reason
        }
    }
}

func words(_ error: Error) -> String {
    (error as? Trouble)?.words ?? error.localizedDescription
}

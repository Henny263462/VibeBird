import LocalAuthentication
import SwiftUI

@MainActor @Observable
final class Lock {
    var isClosed = false
    var isHidden = false
    @ObservationIgnored private var left: Date?
    @ObservationIgnored private var started = false
    @ObservationIgnored private var asking = false

    func changed(to phase: ScenePhase, wanted: Bool) {
        guard wanted else {
            (isClosed, isHidden, started) = (false, false, true)
            return
        }
        switch phase {
        case .active:
            isHidden = false
            if !started || left.map({ Date.now.timeIntervalSince($0) > 60 }) == true { isClosed = true }
            (started, left) = (true, nil)
            if isClosed { ask() }
        case .inactive:
            isHidden = !asking
        case .background:
            isHidden = true
            left = left ?? .now
        @unknown default:
            break
        }
    }

    func ask() {
        guard !asking else { return }
        asking = true
        Task {
            let opened = try? await LAContext().evaluatePolicy(.deviceOwnerAuthentication, localizedReason: say("VibeBird öffnen"))
            if opened == true { isClosed = false }
            asking = false
        }
    }
}

struct LockView: View {
    @Environment(Lock.self) private var lock

    var body: some View {
        if lock.isClosed || lock.isHidden {
            ZStack {
                Rectangle().fill(.background).ignoresSafeArea()
                VStack(spacing: 28) {
                    Image("logo").resizable().frame(width: 64, height: 64).foregroundStyle(.tint)
                    if lock.isClosed {
                        Button(say("Entsperren"), systemImage: "faceid") { lock.ask() }
                            .buttonStyle(.glassProminent)
                            .controlSize(.large)
                    }
                }
            }
        }
    }
}

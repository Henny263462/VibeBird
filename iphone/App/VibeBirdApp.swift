import SwiftUI

@main
struct VibeBirdApp: App {
    @State private var hub = Hub()
    @State private var lock = Lock()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            StartView()
                .environment(hub)
                .environment(lock)
                .overlay { LockView().environment(lock) }
                .preferredColorScheme(hub.saved.look.scheme)
                .onOpenURL { hub.open($0) }
        }
        .onChange(of: phase) { _, now in
            lock.changed(to: now, wanted: hub.saved.locked)
            hub.isActive = now == .active
            if now == .active {
                Task { await hub.refresh() }
            }
        }
    }
}

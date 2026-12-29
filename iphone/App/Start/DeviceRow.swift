import SwiftUI

struct DeviceRow: View {
    let device: Device
    @Environment(Hub.self) private var hub

    private var isOnline: Bool { hub.online.contains(device.id) }

    var body: some View {
        NavigationLink(value: Route.device(device.address)) {
            HStack(spacing: 14) {
                SystemMark(device: device).opacity(isOnline ? 1 : 0.4)
                VStack(alignment: .leading, spacing: 2) {
                    Text(device.title).foregroundStyle(isOnline ? .primary : .secondary)
                    Text(state).font(.footnote).foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                if isOnline, !device.isPhone {
                    Button(device.hasScreen ? say("Bildschirm") : say("Konsole"), systemImage: device.hasScreen ? "display" : "terminal", action: start)
                        .labelStyle(.iconOnly)
                        .buttonStyle(.glass)
                        .buttonBorderShape(.circle)
                }
            }
            .padding(.vertical, 5)
        }
        .contextMenu { DeviceActions(device: device) }
    }

    private var state: String {
        guard isOnline else { return hub.asked.contains(device.id) ? "\(device.systemName) · \(ago(device.last))" : say("Wird gesucht …") }
        let time = device.milliseconds < 1 ? "< 1 ms" : "\(Int(device.milliseconds.rounded())) ms"
        return "\(device.systemName) · \(time)"
    }

    private func start() {
        device.hasScreen ? hub.showScreen(device.address) : hub.openTerminal(device.address)
    }
}

struct DeviceActions: View {
    let device: Device
    @Environment(Hub.self) private var hub

    var body: some View {
        if device.hasScreen {
            Button(say("Bildschirm"), systemImage: "display") { hub.showScreen(device.address) }
        }
        if !device.isPhone {
            Button(say("Konsole"), systemImage: "terminal") { hub.openTerminal(device.address) }
            Button(say("Dateien"), systemImage: "folder") { hub.openFiles(device.address) }
        }
        Divider()
        Button(say("Adresse kopieren"), systemImage: "doc.on.doc") { UIPasteboard.general.string = device.address }
    }
}

extension Hub {
    func showScreen(_ address: String) {
        visit = ScreenVisit(address: address)
    }

    func openTerminal(_ address: String, running: Running? = nil) {
        let known = terminals.all.first { $0.address == address && $0.name == running?.id }
        let session = known ?? terminals.start(address, name: running?.id, hub: self)
        path.append(.terminal(address, session.id))
    }

    func openFiles(_ address: String, folder: String = "") {
        path.append(.files(address, folder))
    }
}

import SwiftUI

struct DeviceView: View {
    let address: String
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @State private var renaming = false
    @State private var forgetting = false
    @State private var nick = ""
    @State private var asked: Deed?

    private var isOnline: Bool { hub.online.contains(address) }

    var body: some View {
        if let device = hub.device(address) { page(device) }
    }

    private func page(_ device: Device) -> some View {
        List {
            head(device).listRowSeparator(.hidden).listRowBackground(Color.clear)
            if device.isPhone {
                Text(say("Handys lassen sich von außen nicht öffnen.")).foregroundStyle(.secondary).listRowSeparator(.hidden)
            } else {
                if !isOnline, !device.wires.isEmpty { WakeButton(address: address).listRowSeparator(.hidden) }
                Actions(address: address, hasScreen: device.hasScreen, canSend: device.isCurrent)
                    .listRowSeparator(.hidden).listRowBackground(Color.clear)
            }
            if let problem = hub.care.problems[address] {
                Text(problem).font(.callout).foregroundStyle(.red).listRowSeparator(.hidden)
            }
            if isOnline { RunningSection(address: address) }
            Section(say("Verbindung")) {
                Fact(label: say("Adresse"), text: device.address, mono: true)
                Fact(label: say("Status"), text: isOnline ? say("Online") : say("Offline"))
                if isOnline {
                    PulseFact(address: address)
                } else {
                    Fact(label: say("Zuletzt online"), text: ago(device.last))
                }
                if !device.version.isEmpty { Fact(label: "VibeBird", text: device.version) }
                if device.hasScreen {
                    Fact(label: say("Admin-Abfragen"), text: device.stage ? say("Auch aus der Ferne") : say("Nur am Gerät"))
                }
                if device.art == .plain, !device.user.isEmpty { Fact(label: say("SSH-Benutzer"), text: device.user) }
            }
        }
        .listStyle(.plain)
        .refreshable { await hub.look(at: [address]) }
        .task(id: isOnline && device.isCurrent && hub.isActive) {
            if isOnline, device.isCurrent, hub.isActive { await hub.care.watch(address) }
        }
        .modifier(PowerQuestion(address: address, asked: $asked))
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 0) { ForEach(hub.sendings.filter { $0.address == address }) { SendingBar(sending: $0) } }
        }
        .navigationTitle(device.title)
        .toolbarTitleDisplayMode(.inline)
        .toolbar {
            Menu(say("Mehr"), systemImage: "ellipsis") {
                if isOnline, device.isCurrent, device.hasScreen { PowerMenu(address: address, asked: $asked) }
                Button(say("Umbenennen"), systemImage: "pencil") {
                    nick = device.title
                    renaming = true
                }
                if device.art == .plain, !device.user.isEmpty {
                    Button(say("Anmeldung vergessen"), systemImage: "key.slash") {
                        Secrets.forget(address)
                        hub.change(address) { $0.user = "" }
                    }
                }
                Button(say("Entfernen"), systemImage: "trash", role: .destructive) { forgetting = true }
            }
        }
        .alert(say("Umbenennen"), isPresented: $renaming) {
            TextField(say("Name"), text: $nick)
            Button(say("Abbrechen"), role: .cancel) {}
            Button(say("Sichern")) { hub.change(address) { $0.nick = nick == $0.name ? "" : nick } }
        } message: {
            Text(say("Der Name gilt nur hier auf dem iPhone."))
        }
        .confirmationDialog(say("{} entfernen?", device.title), isPresented: $forgetting, titleVisibility: .visible) {
            Button(say("Entfernen"), role: .destructive) {
                dismiss()
                hub.forget(address)
            }
        } message: {
            Text(say("Steht das Gerät in deinem NetBird, taucht es beim nächsten Suchen wieder auf."))
        }
    }

    private func head(_ device: Device) -> some View {
        HStack(spacing: 16) {
            SystemMark(device: device, size: 44)
            VStack(alignment: .leading, spacing: 3) {
                Text(device.title).font(.title2.weight(.semibold))
                Text(device.systemName).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 8)
    }
}

private struct PulseFact: View {
    let address: String
    @Environment(Hub.self) private var hub

    var body: some View { Fact(label: say("Antwortzeit"), text: hub.pulse.words(address)) }
}

private struct Actions: View {
    let address: String
    let hasScreen: Bool
    let canSend: Bool
    @Environment(Hub.self) private var hub

    var body: some View {
        GlassEffectContainer(spacing: 10) {
            HStack(spacing: 10) {
                if hasScreen {
                    action(say("Bildschirm"), "display", main: true) { hub.showScreen(address) }
                }
                action(say("Konsole"), "terminal", main: !hasScreen) { hub.openTerminal(address) }
                action(say("Dateien"), "folder", main: false) { hub.openFiles(address) }
                if canSend {
                    SendMenu(address: address) { face(say("Senden"), "paperplane", main: false) }
                        .modifier(Tile(main: false))
                }
            }
        }
        .buttonStyle(.plain)
        .padding(.vertical, 6)
    }

    private func action(_ label: String, _ symbol: String, main: Bool, _ run: @escaping () -> Void) -> some View {
        Button(action: run) { face(label, symbol, main: main) }.modifier(Tile(main: main)).accessibilityLabel(label)
    }

    private func face(_ label: String, _ symbol: String, main: Bool) -> some View {
        VStack(spacing: 9) {
            Image(systemName: symbol).font(.title2).frame(height: 28)
            Text(label).font(.footnote.weight(.medium)).lineLimit(1).minimumScaleFactor(0.75)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 16)
        .padding(.horizontal, 4)
        .foregroundStyle(main ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
        .contentShape(.rect)
    }
}

private struct Tile: ViewModifier {
    let main: Bool

    func body(content: Content) -> some View {
        content.glassEffect(
            main ? .regular.tint(Color(hex: 0xD9501C)).interactive() : .regular.interactive(), in: .rect(cornerRadius: 22)
        )
    }
}

import SwiftUI

struct DeviceView: View {
    let address: String
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @State private var renaming = false
    @State private var forgetting = false
    @State private var nick = ""

    var body: some View {
        if let device = hub.device(address) { page(device) }
    }

    private func page(_ device: Device) -> some View {
        List {
            head(device).listRowSeparator(.hidden).listRowBackground(Color.clear)
            if device.isPhone {
                Text("Handys lassen sich von außen nicht öffnen.").foregroundStyle(.secondary).listRowSeparator(.hidden)
            } else {
                actions(device).listRowSeparator(.hidden).listRowBackground(Color.clear)
            }
            Section("Verbindung") {
                Fact(label: "Adresse", text: device.address, mono: true)
                Fact(label: "Status", text: hub.online.contains(address) ? "Online" : "Offline")
                if hub.online.contains(address) {
                    Fact(label: "Antwortzeit", text: String(format: "%.0f ms", max(1, device.milliseconds)))
                } else {
                    Fact(label: "Zuletzt online", text: ago(device.last))
                }
                if !device.version.isEmpty { Fact(label: "VibeBird", text: device.version) }
                if device.hasScreen {
                    Fact(label: "Admin-Abfragen", text: device.stage ? "Auch aus der Ferne" : "Nur am Gerät")
                }
                if device.art == .plain, !device.user.isEmpty { Fact(label: "SSH-Benutzer", text: device.user) }
            }
        }
        .listStyle(.plain)
        .refreshable { await hub.look(at: [address]) }
        .navigationTitle(device.title)
        .toolbarTitleDisplayMode(.inline)
        .toolbar {
            Menu("Mehr", systemImage: "ellipsis") {
                Button("Umbenennen", systemImage: "pencil") {
                    nick = device.title
                    renaming = true
                }
                if device.art == .plain, !device.user.isEmpty {
                    Button("Anmeldung vergessen", systemImage: "key.slash") {
                        Secrets.forget(address)
                        hub.change(address) { $0.user = "" }
                    }
                }
                Button("Entfernen", systemImage: "trash", role: .destructive) { forgetting = true }
            }
        }
        .alert("Umbenennen", isPresented: $renaming) {
            TextField("Name", text: $nick)
            Button("Abbrechen", role: .cancel) {}
            Button("Sichern") { hub.change(address) { $0.nick = nick == $0.name ? "" : nick } }
        } message: {
            Text("Der Name gilt nur hier auf dem iPhone.")
        }
        .confirmationDialog("\(device.title) entfernen?", isPresented: $forgetting, titleVisibility: .visible) {
            Button("Entfernen", role: .destructive) {
                dismiss()
                hub.forget(address)
            }
        } message: {
            Text("Steht das Gerät in deinem NetBird, taucht es beim nächsten Suchen wieder auf.")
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

    private func actions(_ device: Device) -> some View {
        GlassEffectContainer(spacing: 12) {
            HStack(spacing: 12) {
                if device.hasScreen {
                    action("Bildschirm", "display", main: true) { hub.showScreen(address) }
                }
                action("Konsole", "terminal", main: !device.hasScreen) { hub.openTerminal(address) }
                action("Dateien", "folder", main: false) { hub.openFiles(address) }
            }
        }
        .buttonStyle(.plain)
        .padding(.vertical, 6)
    }

    private func action(_ label: String, _ symbol: String, main: Bool, _ run: @escaping () -> Void) -> some View {
        Button(action: run) {
            VStack(spacing: 9) {
                Image(systemName: symbol).font(.title2).frame(height: 28)
                Text(label).font(.footnote.weight(.medium))
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 16)
            .foregroundStyle(main ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
            .contentShape(.rect)
        }
        .glassEffect(main ? .regular.tint(Color(hex: 0xD9501C)).interactive() : .regular.interactive(), in: .rect(cornerRadius: 22))
        .accessibilityLabel(label)
    }
}

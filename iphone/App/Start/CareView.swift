import SwiftUI

struct RunningSection: View {
    let address: String
    @Environment(Hub.self) private var hub

    private var all: [Running] { hub.care.shells[address] ?? [] }

    var body: some View {
        if !all.isEmpty {
            Section(say("Laufende Konsolen")) {
                ForEach(all, id: \.id) { running in
                    Button { hub.openTerminal(address, running: running) } label: { RunningRow(running: running) }
                        .buttonStyle(.plain)
                        .swipeActions {
                            Button(say("Beenden"), systemImage: "xmark", role: .destructive) { hub.care.end(running, on: address) }
                        }
                        .contextMenu {
                            Button(say("Beenden"), systemImage: "xmark", role: .destructive) { hub.care.end(running, on: address) }
                        }
                }
            }
        }
    }
}

private struct RunningRow: View {
    let running: Running

    private var title: String {
        let name = running.title.split(whereSeparator: { "/\\".contains($0) }).last.map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
        return name.isEmpty || name.lowercased().hasSuffix(".exe") ? say("Konsole") : name
    }

    private var span: String {
        switch running.age {
        case ..<60: say("Läuft seit eben")
        case ..<3600: say("Läuft seit {} min", running.age / 60)
        case ..<172_800: say("Läuft seit {} h", running.age / 3600)
        default: say("Läuft seit {} Tagen", running.age / 86_400)
        }
    }

    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: "terminal").foregroundStyle(running.busy ? AnyShapeStyle(.green) : AnyShapeStyle(.secondary)).frame(width: 26)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).lineLimit(1)
                Text(span).font(.footnote).foregroundStyle(.secondary)
            }
            Spacer()
            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
        }
        .contentShape(.rect)
    }
}

struct WakeButton: View {
    let address: String
    @Environment(Hub.self) private var hub

    private var isWaking: Bool { hub.care.waking.contains(address) }

    var body: some View {
        Button { Task { await hub.care.wake(address) } } label: {
            HStack(spacing: 10) {
                if isWaking { ProgressView().tint(.white) } else { Image(systemName: "power") }
                Text(isWaking ? say("Wird eingeschaltet …") : say("Einschalten"))
            }
            .font(.callout.weight(.medium))
            .frame(maxWidth: .infinity)
            .padding(.vertical, 5)
        }
        .buttonStyle(.glassProminent)
        .controlSize(.large)
        .disabled(isWaking)
    }
}

struct PowerMenu: View {
    let address: String
    @Binding var asked: Deed?
    @Environment(Hub.self) private var hub

    var body: some View {
        Menu(say("Ausschalten"), systemImage: "power") {
            Button(say("Sperren"), systemImage: "lock") { Task { await hub.care.act(.lock, on: address) } }
            Button(say("Energie sparen"), systemImage: "moon") { Task { await hub.care.act(.sleep, on: address) } }
            Button(say("Neu starten"), systemImage: "arrow.clockwise") { asked = .restart }
            Button(say("Herunterfahren"), systemImage: "power") { asked = .off }
        }
    }
}

struct PowerQuestion: ViewModifier {
    let address: String
    @Binding var asked: Deed?
    @Environment(Hub.self) private var hub

    private var isShown: Binding<Bool> { Binding { asked != nil } set: { if !$0 { asked = nil } } }

    func body(content: Content) -> some View {
        content.confirmationDialog(
            asked == .off ? say("Wirklich herunterfahren?") : say("Wirklich neu starten?"), isPresented: isShown, titleVisibility: .visible,
            presenting: asked
        ) { deed in
            Button(deed == .off ? say("Herunterfahren") : say("Neu starten"), role: .destructive) {
                Task { await hub.care.act(deed, on: address) }
            }
        }
    }
}

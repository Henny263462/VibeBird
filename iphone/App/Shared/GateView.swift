import SwiftUI

struct GateView: View {
    let gate: Gate
    let text: String
    var leave: (() -> Void)?

    var body: some View {
        VStack(spacing: 0) {
            switch gate.state {
            case .opening, .open:
                Whirl()
                Text(gate.device?.title ?? "").font(.title3.weight(.medium)).padding(.top, 26)
                Text(text).foregroundStyle(.secondary).padding(.top, 4)
            case .login(let wrong):
                LoginView(gate: gate, wrong: wrong)
            case .changed(let found):
                message(
                    say("Andere Kennung"), "exclamationmark.shield",
                    say("{} meldet sich mit einer anderen Kennung als beim letzten Mal. Das ist normal, wenn du es neu eingerichtet hast. Sonst brich lieber ab.", gate.device?.title ?? gate.address)
                )
                Button(say("Neuer Kennung vertrauen")) { gate.trust(found) }.buttonStyle(.glassProminent).controlSize(.large)
            case .failed(let reason):
                message(say("Keine Verbindung"), "wifi.exclamationmark", reason)
                Button(say("Neu verbinden"), systemImage: "arrow.clockwise") { gate.again() }
                    .buttonStyle(.glassProminent)
                    .controlSize(.large)
            }
            if let leave, gate.state != .open {
                Button(say("Abbrechen"), action: leave).buttonStyle(.glass).controlSize(.large).padding(.top, 14)
            }
        }
        .multilineTextAlignment(.center)
        .padding(28)
        .frame(maxWidth: 460)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func message(_ title: String, _ symbol: String, _ text: String) -> some View {
        VStack(spacing: 10) {
            Image(systemName: symbol).font(.system(size: 34)).foregroundStyle(.tint)
            Text(title).font(.title3.weight(.medium))
            Text(text).foregroundStyle(.secondary)
        }
        .padding(.bottom, 24)
    }
}

struct LoginView: View {
    let gate: Gate
    let wrong: Bool
    @State private var user = ""
    @State private var password = ""
    @State private var key = ""
    @State private var withKey = false

    private var ready: Bool { !user.isEmpty && !(withKey ? key : password).isEmpty }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(say("Bei {} anmelden", gate.device?.title ?? "")).font(.title3.weight(.medium))
            Text(wrong ? say("Benutzer oder Passwort stimmt nicht.") : say("Auf dem Gerät läuft kein VibeBird, deshalb braucht es die SSH-Anmeldung."))
                .font(.callout)
                .foregroundStyle(wrong ? AnyShapeStyle(.red) : AnyShapeStyle(.secondary))
            Picker(say("Art"), selection: $withKey) {
                Text(say("Passwort")).tag(false)
                Text(say("Schlüssel")).tag(true)
            }
            .pickerStyle(.segmented)
            field { TextField(say("Benutzer"), text: $user).textContentType(.username) }
            if withKey {
                field { TextField(say("Privater SSH-Schlüssel"), text: $key, axis: .vertical).font(.caption.monospaced()).lineLimit(3...6) }
            } else {
                field { SecureField(say("Passwort"), text: $password).textContentType(.password).onSubmit(enter) }
            }
            Button(action: enter) { Text(say("Anmelden")).frame(maxWidth: .infinity) }
                .buttonStyle(.glassProminent)
                .controlSize(.large)
                .disabled(!ready)
        }
        .multilineTextAlignment(.leading)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .onAppear { user = gate.device?.user ?? "" }
    }

    private func field(@ViewBuilder _ inside: () -> some View) -> some View {
        inside().padding(.horizontal, 16).padding(.vertical, 13).background(.quaternary.opacity(0.6), in: .rect(cornerRadius: 14))
    }

    private func enter() {
        guard ready else { return }
        gate.signIn(user: user, secret: withKey ? Secret(key: key) : Secret(password: password))
    }
}

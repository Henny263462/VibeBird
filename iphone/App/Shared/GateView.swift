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
                    "Andere Kennung", "exclamationmark.shield",
                    "\(gate.device?.title ?? "Das Gerät") meldet sich mit einer anderen Kennung als beim letzten Mal. Das ist normal, wenn du es neu eingerichtet hast. Sonst brich lieber ab."
                )
                Button("Neuer Kennung vertrauen") { gate.trust(found) }.buttonStyle(.glassProminent).controlSize(.large)
            case .failed(let reason):
                message("Keine Verbindung", "wifi.exclamationmark", reason)
                Button("Neu verbinden", systemImage: "arrow.clockwise") { gate.again() }
                    .buttonStyle(.glassProminent)
                    .controlSize(.large)
            }
            if let leave, gate.state != .open {
                Button("Abbrechen", action: leave).buttonStyle(.glass).controlSize(.large).padding(.top, 14)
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
            Text("Bei \(gate.device?.title ?? "") anmelden").font(.title3.weight(.medium))
            Text(wrong ? "Benutzer oder Passwort stimmt nicht." : "Auf dem Gerät läuft kein VibeBird, deshalb braucht es die SSH-Anmeldung.")
                .font(.callout)
                .foregroundStyle(wrong ? AnyShapeStyle(.red) : AnyShapeStyle(.secondary))
            Picker("Art", selection: $withKey) {
                Text("Passwort").tag(false)
                Text("Schlüssel").tag(true)
            }
            .pickerStyle(.segmented)
            field { TextField("Benutzer", text: $user).textContentType(.username) }
            if withKey {
                field { TextField("Privater SSH-Schlüssel", text: $key, axis: .vertical).font(.caption.monospaced()).lineLimit(3...6) }
            } else {
                field { SecureField("Passwort", text: $password).textContentType(.password).onSubmit(enter) }
            }
            Button(action: enter) { Text("Anmelden").frame(maxWidth: .infinity) }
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

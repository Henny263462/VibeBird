import SwiftUI

struct WelcomeView: View {
    @Environment(Hub.self) private var hub
    @Environment(\.openURL) private var openURL
    @Binding var adding: Bool

    var body: some View {
        VStack(spacing: 0) {
            Spacer()
            Image("logo").resizable().frame(width: 72, height: 72).foregroundStyle(.tint)
            Text(say("Deine Geräte in der Hand")).font(.title2.weight(.semibold)).padding(.top, 20)
            Text(say("Bildschirm, Konsole und Dateien über dein eigenes NetBird."))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .padding(.top, 6)
            VStack(alignment: .leading, spacing: 22) {
                step(1, hub.ownAddress == nil ? say("NetBird verbinden") : say("NetBird ist verbunden"), done: hub.ownAddress != nil) {
                    if hub.ownAddress == nil {
                        Text(say("Öffne die NetBird-App und schalte sie ein."))
                    } else {
                        Text(say("Dieses iPhone ist {}.", hub.ownAddress ?? ""))
                    }
                }
                step(2, say("Ein Gerät eintragen"), done: false) {
                    Text(say("Eine Adresse reicht. Die anderen Geräte holt VibeBird von dort."))
                }
            }
            .padding(.top, 36)
            Spacer()
            if hub.ownAddress == nil {
                Button { openURL(URL(string: "netbird://")!) } label: { Text(say("NetBird öffnen")).frame(maxWidth: .infinity) }
                    .buttonStyle(.glass)
                    .controlSize(.large)
                    .padding(.bottom, 10)
            }
            Button { adding = true } label: { Text(say("Gerät eintragen")).frame(maxWidth: .infinity) }
                .buttonStyle(.glassProminent)
                .controlSize(.large)
        }
        .padding(.horizontal, 28)
        .padding(.bottom, 20)
        .frame(maxWidth: 480)
        .toolbarTitleDisplayMode(.inline)
    }

    private func step(_ number: Int, _ title: String, done: Bool, @ViewBuilder text: () -> some View) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: done ? "checkmark.circle.fill" : "\(number).circle")
                .font(.title2)
                .foregroundStyle(done ? AnyShapeStyle(.green) : AnyShapeStyle(.tint))
            VStack(alignment: .leading, spacing: 3) {
                Text(title).fontWeight(.medium)
                text().font(.callout).foregroundStyle(.secondary)
            }
        }
    }
}

struct AddView: View {
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @State private var address = ""
    @State private var name = ""
    @State private var problem: String?
    @State private var busy = false
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("100.64.0.1", text: $address)
                        .font(.body.monospaced())
                        .keyboardType(.URL)
                        .focused($focused)
                        .accessibilityIdentifier("adresse")
                    TextField(say("Name, wenn du magst"), text: $name)
                } footer: {
                    if let problem {
                        Text(problem).foregroundStyle(.red)
                    } else {
                        Text(say("Die Adresse steht in der NetBird-App in der Liste der Geräte."))
                    }
                }
            }
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .navigationTitle(say("Gerät eintragen"))
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(say("Abbrechen"), systemImage: "xmark", role: .cancel) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    if busy {
                        ProgressView()
                    } else {
                        Button(say("Suchen"), systemImage: "checkmark", action: add).disabled(address.isEmpty)
                    }
                }
            }
            .onAppear { focused = true }
        }
    }

    private func add() {
        busy = true
        problem = nil
        Task {
            do {
                try await hub.add(address.trimmingCharacters(in: .whitespaces), name: name.trimmingCharacters(in: .whitespaces))
                dismiss()
            } catch {
                problem = words(error)
            }
            busy = false
        }
    }
}

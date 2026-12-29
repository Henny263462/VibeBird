import SwiftUI

struct SettingsView: View {
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        @Bindable var hub = hub
        NavigationStack {
            Form {
                Section {
                    Picker(say("Aussehen"), selection: $hub.saved.look) { ForEach(Look.allCases) { Text($0.label).tag($0) } }
                    Toggle(say("Mit Face ID sperren"), isOn: $hub.saved.locked)
                    LabeledContent(say("Sprache")) {
                        Link(Speech.name, destination: URL(string: UIApplication.openSettingsURLString)!)
                    }
                } footer: {
                    Text(say("Gesperrt wird, wenn VibeBird länger als eine Minute zu war."))
                }
                Section(say("Konsole")) {
                    Picker(say("Farben"), selection: $hub.saved.pen.theme) {
                        ForEach(Array(Theme.all(dark: scheme == .dark).enumerated()), id: \.offset) { index, theme in Text(theme.name).tag(index) }
                    }
                    Stepper(say("Schriftgröße {}", Int(hub.saved.pen.size)), value: $hub.saved.pen.size, in: 8...28)
                }
                Section {
                    NavigationLink(say("Bildschirm")) { Form { PlanForm(plan: $hub.saved.usual) }.navigationTitle(say("Bildschirm")) }
                } footer: {
                    Text(say("Gilt für Geräte, bei denen du noch nichts geändert hast."))
                }
                Section("NetBird") {
                    Fact(label: say("Status"), text: hub.ownAddress == nil ? say("Aus") : say("Verbunden"))
                    if let address = hub.ownAddress { Fact(label: say("Dieses iPhone"), text: address, mono: true) }
                    if let source = hub.saved.source.flatMap(hub.device) { Fact(label: say("Geräteliste von"), text: source.title) }
                }
                Section(say("Über VibeBird")) {
                    Fact(label: say("Version"), text: version)
                    Link(say("Quelltext auf GitHub"), destination: URL(string: "https://github.com/Henny263462/VibeBird")!)
                    Link(say("Lizenz AGPL-3.0"), destination: URL(string: "https://github.com/Henny263462/VibeBird/blob/main/LICENSE")!)
                    NavigationLink(say("Verwendete Software")) { Licences().navigationTitle(say("Verwendete Software")).ignoresSafeArea(edges: .bottom) }
                }
            }
            .navigationTitle(say("Einstellungen"))
            .toolbarTitleDisplayMode(.inline)
            .toolbar { Button(say("Fertig"), systemImage: "checkmark") { dismiss() } }
        }
        .preferredColorScheme(hub.saved.look.scheme)
    }

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }
}

struct Licences: UIViewRepresentable {
    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.isEditable = false
        view.font = .preferredFont(forTextStyle: .footnote)
        view.textContainerInset = UIEdgeInsets(top: 12, left: 14, bottom: 40, right: 14)
        view.text = Bundle.main.url(forResource: "lizenzen", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) }
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {}
}

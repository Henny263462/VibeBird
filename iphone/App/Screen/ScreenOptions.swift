import SwiftUI

struct ScreenOptions: View {
    @Bindable var model: ScreenModel
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                PlanForm(plan: $model.plan)
                Section {
                    Toggle("Nur zusehen", isOn: $model.onlyWatch)
                    Toggle("Werte einblenden", isOn: $model.plan.stats)
                }
                if !model.codec.isEmpty {
                    Section("Bild") {
                        Fact(label: "Größe", text: "\(Int(model.size.width)) × \(Int(model.size.height))")
                        Fact(label: "Format", text: model.codec)
                        Fact(label: "Rechnet", text: model.encoder)
                    }
                }
                Section("Gesten") {
                    ForEach(Hint.all(model.plan.touch)) { hint in
                        LabeledContent(hint.hand) { Text(hint.does) }.font(.callout)
                    }
                }
            }
            .navigationTitle(model.title)
            .toolbarTitleDisplayMode(.inline)
            .toolbar { Button("Fertig", systemImage: "checkmark") { dismiss() } }
        }
        .preferredColorScheme(.dark)
    }
}

struct PlanForm: View {
    @Binding var plan: ScreenPlan

    var body: some View {
        Section {
            Picker("Modus", selection: $plan.gaming) {
                Text("Arbeiten").tag(false)
                Text("Spielen").tag(true)
            }
            .pickerStyle(.segmented)
        } footer: {
            Text(plan.gaming ? "Reaktion geht vor. Bei wenig Netz wird das Bild kurz gröber." : "Schärfe geht vor. Schrift bleibt gut lesbar.")
        }
        Section {
            Picker("Bilder pro Sekunde", selection: $plan.frames) { ForEach([30, 60, 90, 120], id: \.self) { Text("\($0)").tag($0) } }
            Picker("Datenrate", selection: $plan.megabits) {
                Text("Automatisch").tag(0)
                ForEach([5, 15, 40, 100], id: \.self) { Text("\($0) Mbit/s").tag($0) }
            }
            Picker("Bildgröße", selection: $plan.percent) {
                Text("Voll").tag(100)
                Text("75 %").tag(75)
                Text("Halb").tag(50)
            }
            Toggle("Ton", isOn: $plan.sound)
            Toggle("Zwischenablage teilen", isOn: $plan.clipboard)
        }
        Section {
            Picker("Bedienung", selection: $plan.touch) { ForEach(Touch.allCases) { Text($0.label).tag($0) } }
            if plan.touch == .pad {
                LabeledContent("Tempo") { Slider(value: $plan.pace, in: 0.5...3) }
            }
        }
    }
}

struct Hint: Identifiable {
    let hand: String
    let does: String
    var id: String { hand }

    static func all(_ touch: Touch) -> [Hint] {
        let one = touch == .pad ? [Hint(hand: "Streichen", does: "Zeiger bewegen")] : [Hint(hand: "Streichen", does: "Scrollen")]
        let two = touch == .pad ? "Scrollen" : "Scrollen, vergrößert verschieben"
        return one + [
            Hint(hand: "Tippen", does: "Klick"),
            Hint(hand: "Doppelt tippen", does: "Doppelklick"),
            Hint(hand: "Doppelt tippen und ziehen", does: "Fenster ziehen, markieren"),
            Hint(hand: "Halten", does: "Rechtsklick"),
            Hint(hand: "Halten und ziehen", does: "Ziehen"),
            Hint(hand: "Zwei Finger tippen", does: "Rechtsklick"),
            Hint(hand: "Zwei Finger streichen", does: two),
            Hint(hand: "Zwei Finger spreizen", does: "Vergrößern"),
            Hint(hand: "Drei Finger tippen", does: "Tastatur")
        ]
    }
}

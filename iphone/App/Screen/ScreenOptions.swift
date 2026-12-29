import SwiftUI

struct ScreenOptions: View {
    @Bindable var model: ScreenModel
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                PlanForm(plan: $model.plan)
                Section {
                    Toggle(say("Nur zusehen"), isOn: $model.onlyWatch)
                    Toggle(say("Werte einblenden"), isOn: $model.plan.stats)
                }
                if !model.codec.isEmpty {
                    Section(say("Bild")) {
                        Fact(label: say("Größe"), text: "\(Int(model.size.width)) × \(Int(model.size.height))")
                        Fact(label: say("Format"), text: model.codec)
                        Fact(label: say("Rechnet"), text: model.encoder)
                    }
                }
                Section(say("Gesten")) {
                    ForEach(Hint.all(model.plan.touch)) { hint in
                        LabeledContent(hint.hand) { Text(hint.does) }.font(.callout)
                    }
                }
            }
            .navigationTitle(model.title)
            .toolbarTitleDisplayMode(.inline)
            .toolbar { Button(say("Fertig"), systemImage: "checkmark") { dismiss() } }
        }
        .preferredColorScheme(.dark)
    }
}

struct PlanForm: View {
    @Binding var plan: ScreenPlan

    var body: some View {
        Section {
            Picker(say("Modus"), selection: $plan.gaming) {
                Text(say("Arbeiten")).tag(false)
                Text(say("Spielen")).tag(true)
            }
            .pickerStyle(.segmented)
        } footer: {
            Text(plan.gaming ? say("Reaktion geht vor. Bei wenig Netz wird das Bild kurz gröber.") : say("Schärfe geht vor. Schrift bleibt gut lesbar."))
        }
        Section {
            Picker(say("Bilder pro Sekunde"), selection: $plan.frames) { ForEach([30, 60, 90, 120], id: \.self) { Text("\($0)").tag($0) } }
            Picker(say("Datenrate"), selection: $plan.megabits) {
                Text(say("Automatisch")).tag(0)
                ForEach([5, 15, 40, 100], id: \.self) { Text("\($0) Mbit/s").tag($0) }
            }
            Picker(say("Bildgröße"), selection: $plan.percent) {
                Text(say("Voll")).tag(100)
                Text("75 %").tag(75)
                Text(say("Halb")).tag(50)
            }
            Toggle(say("Ton"), isOn: $plan.sound)
            Toggle(say("Zwischenablage teilen"), isOn: $plan.clipboard)
        }
        Section {
            Picker(say("Bedienung"), selection: $plan.touch) { ForEach(Touch.allCases) { Text($0.label).tag($0) } }
            if plan.touch == .pad {
                LabeledContent(say("Tempo")) { Slider(value: $plan.pace, in: 0.5...3) }
            }
        }
    }
}

struct Hint: Identifiable {
    let hand: String
    let does: String
    var id: String { hand }

    static func all(_ touch: Touch) -> [Hint] {
        let one = touch == .pad ? [Hint(hand: say("Streichen"), does: say("Zeiger bewegen"))] : [Hint(hand: say("Streichen"), does: say("Scrollen"))]
        let two = touch == .pad ? say("Scrollen") : say("Scrollen, vergrößert verschieben")
        return one + [
            Hint(hand: say("Tippen"), does: say("Klick")),
            Hint(hand: say("Doppelt tippen"), does: say("Doppelklick")),
            Hint(hand: say("Doppelt tippen und ziehen"), does: say("Fenster ziehen, markieren")),
            Hint(hand: say("Halten"), does: say("Rechtsklick")),
            Hint(hand: say("Halten und ziehen"), does: say("Ziehen")),
            Hint(hand: say("Zwei Finger tippen"), does: say("Rechtsklick")),
            Hint(hand: say("Zwei Finger streichen"), does: two),
            Hint(hand: say("Zwei Finger spreizen"), does: say("Vergrößern")),
            Hint(hand: say("Drei Finger tippen"), does: say("Tastatur"))
        ]
    }
}

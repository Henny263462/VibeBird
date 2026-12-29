import SwiftUI

struct ScreenPage: View {
    @State private var model: ScreenModel
    @State private var options = false
    @State private var hidden = false
    @State private var stirred = 0
    @State private var turned = false
    @Environment(\.dismiss) private var dismiss
    @Environment(\.scenePhase) private var phase

    init(address: String, hub: Hub) {
        _model = State(initialValue: ScreenModel(address: address, hub: hub))
    }

    var body: some View {
        GeometryReader { space in
            let whole = CGSize(
                width: space.size.width + space.safeAreaInsets.leading + space.safeAreaInsets.trailing,
                height: space.size.height + space.safeAreaInsets.top + space.safeAreaInsets.bottom
            )
            let wide = space.size.width > space.size.height && !model.isTyping
            let beside = wide && (whole.width - whole.height * model.size.width / max(1, model.size.height)) / 2 >= 62
            ZStack {
                PaneHost(model: model) { if wide, !beside { hidden = true } }.ignoresSafeArea().opacity(model.hasPicture ? 1 : 0)
                if !model.hasPicture {
                    GateView(gate: model.gate, text: model.isBack ? say("Die Verbindung kommt gleich wieder …") : say("Der Bildschirm wird geholt …")) { leave() }
                        .padding(.vertical, 20)
                }
                if model.hasPicture {
                    controls(wide: wide, beside: beside)
                    if beside { side }
                }
            }
        }
        .background(Color.black.ignoresSafeArea())
        .preferredColorScheme(.dark)
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
        .defersSystemGestures(on: .all)
        .sheet(isPresented: $options) { ScreenOptions(model: model).presentationDetents([.medium, .large]) }
        .onAppear {
            UIApplication.shared.isIdleTimerDisabled = true
            model.connect()
        }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
            model.leave()
        }
        .onChange(of: phase) { _, now in
            if now == .background { model.rest() }
            if now == .active, model.screen == nil, model.gate.state == .open { model.connect() }
        }
    }

    private var side: some View {
        HStack {
            if isleRight { bar(wide: true, tall: true) }
            Spacer()
            if !isleRight { bar(wide: true, tall: true) }
        }
        .padding(.horizontal, 10)
        .ignoresSafeArea()
    }

    private var scene: UIWindowScene? { UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first }
    private var isleRight: Bool { scene?.effectiveGeometry.interfaceOrientation == .landscapeLeft }

    private func bar(wide: Bool, tall: Bool) -> some View {
        ScreenBar(model: model, tall: tall, options: $options, turn: { turn(wide: wide) }, leave: leave)
    }

    private func controls(wide: Bool, beside: Bool) -> some View {
        VStack(alignment: wide && hidden ? .trailing : .center, spacing: 10) {
            HStack(alignment: .top) {
                if model.plan.stats, let values = model.values { Values(values: values) }
                Spacer(minLength: 0)
            }
            Spacer()
            if let trouble = model.trouble { note(trouble, "exclamationmark.triangle") }
            if model.isTyping, !model.canWrite {
                note(say("Buchstaben gehen erst, wenn {} VibeBird 0.7.0 hat.", model.title), "arrow.down.circle")
            }
            if model.isTyping {
                ScreenKeys(model: model)
            } else if beside {
                EmptyView()
            } else if wide, hidden {
                Button(say("Leiste zeigen"), systemImage: "slider.horizontal.3") { hidden = false }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.glass)
                    .buttonBorderShape(.circle)
                    .controlSize(.large)
            } else {
                bar(wide: wide, tall: false)
            }
        }
        .padding(.horizontal, 10)
        .padding(.bottom, model.isTyping ? 8 : 4)
        .animation(.snappy(duration: 0.25), value: hidden)
        .animation(.snappy(duration: 0.25), value: model.isTyping)
    }

    private func note(_ text: String, _ symbol: String) -> some View {
        Label(text, systemImage: symbol)
            .font(.footnote)
            .padding(.horizontal, 16)
            .padding(.vertical, 11)
            .glassEffect(.regular, in: .rect(cornerRadius: 20))
    }

    private func turn(wide: Bool) {
        turned = true
        rotate(wide ? .portrait : .landscapeRight)
    }

    private func rotate(_ way: UIInterfaceOrientationMask) {
        scene?.requestGeometryUpdate(.iOS(interfaceOrientations: way))
    }

    private func leave() {
        model.isTyping = false
        if turned, UIDevice.current.userInterfaceIdiom == .phone { rotate(.portrait) }
        dismiss()
    }
}

struct Values: View {
    let values: (frames: Float, megabits: Float, delay: Float, loss: Float)

    var body: some View {
        HStack(spacing: 14) {
            Text(say("{} Bilder/s", Int(values.frames.rounded())))
            Text(String(format: "%.1f Mbit/s", locale: .current, values.megabits))
            Text("\(Int(values.delay.rounded())) ms")
            if values.loss >= 0.1 { Text(say("{} % weg", String(format: "%.1f", locale: .current, values.loss))) }
        }
        .font(.caption.monospacedDigit())
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .glassEffect()
    }
}

struct ScreenBar: View {
    @Bindable var model: ScreenModel
    let tall: Bool
    @Binding var options: Bool
    let turn: () -> Void
    let leave: () -> Void

    var body: some View {
        let line = tall ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 2))
        line {
            button(say("Schließen"), "xmark", leave)
            button(say("Tastatur"), "keyboard") { model.isTyping = true }
            button(model.plan.touch.label, model.plan.touch.symbol) { model.plan.touch = model.plan.touch == .pad ? .finger : .pad }
                .accessibilityIdentifier("bedienung")
            if model.monitors.count > 1 { monitors }
            button(say("Drehen"), "rotate.right", turn)
            Menu {
                Section {
                    ForEach(Chord.all) { chord in Button(chord.label, systemImage: chord.symbol) { model.strike(chord) } }
                    Button(say("Einfügen"), systemImage: "doc.on.clipboard") { model.paste() }
                    Button(say("Sperren"), systemImage: "lock") { model.strike(Chord(label: "", symbol: "", keys: [Key.windows, 0x0F])) }
                }
                Section { Button(say("Einstellungen"), systemImage: "slider.horizontal.3") { options = true } }
            } label: {
                face("ellipsis")
            }
            .accessibilityLabel(say("Mehr"))
            .accessibilityIdentifier("mehr-bild")
        }
        .padding(5)
        .glassEffect(.regular.interactive(), in: .capsule)
        .frame(maxWidth: tall ? 56 : 460)
    }

    private var monitors: some View {
        Menu {
            Picker(say("Monitor"), selection: Binding(get: { Int(model.monitor) }, set: { model.choose($0) })) {
                ForEach(Array(model.monitors.enumerated()), id: \.offset) { index, monitor in
                    Text("\(index + 1): \(monitor.name), \(monitor.width) × \(monitor.height)").tag(index)
                }
            }
        } label: {
            face("display.2")
        }
        .accessibilityLabel(say("Monitor wählen"))
    }

    private func button(_ label: String, _ symbol: String, _ run: @escaping () -> Void) -> some View {
        Button(action: run) { face(symbol) }.buttonStyle(.plain).accessibilityLabel(label)
    }

    private func face(_ symbol: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 18, weight: .medium))
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity, minHeight: 46)
            .contentShape(.rect)
            .contentTransition(.symbolEffect(.replace))
    }
}

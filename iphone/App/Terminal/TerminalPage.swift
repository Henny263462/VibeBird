import SwiftUI

struct TerminalPage: View {
    let address: String
    let id: UUID
    @Environment(Hub.self) private var hub

    var body: some View {
        if let session = hub.terminals.find(id) {
            TerminalStage(session: session)
        } else {
            ContentUnavailableView("Konsole beendet", systemImage: "terminal")
        }
    }
}

struct TerminalStage: View {
    @Bindable var session: TerminalSession
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme
    @State private var finding = false
    @State private var search = ""
    @State private var place = ""
    @State private var pinch: Double?

    private var theme: Theme { Theme.chosen(hub.saved.pen.theme, dark: scheme == .dark) }
    private var isOpen: Bool { session.gate.state == .open }

    var body: some View {
        ZStack {
            Color(hex: theme.back).ignoresSafeArea()
            TerminalHost(session: session).padding(.horizontal, 6).opacity(isOpen || session.isOver ? 1 : 0)
            if !isOpen, !session.isOver {
                GateView(gate: session.gate, text: "Die Konsole wird geöffnet …") { leave() }
                    .background(.background)
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) { foot }
        .navigationTitle(session.title.isEmpty ? hub.device(session.address)?.title ?? "Konsole" : session.title)
        .toolbarTitleDisplayMode(.inline)
        .toolbar { menu }
        .simultaneousGesture(
            MagnifyGesture()
                .onChanged { value in
                    let start = pinch ?? hub.saved.pen.size
                    pinch = start
                    hub.saved.pen.size = min(28, max(8, (start * value.magnification).rounded()))
                }
                .onEnded { _ in pinch = nil }
        )
        .onAppear { dress() }
        .onChange(of: hub.saved.pen) { dress() }
        .onChange(of: scheme) { dress() }
        .onChange(of: session.gate.state) { _, now in
            if now == .open { _ = session.view.becomeFirstResponder() }
        }
    }

    @ViewBuilder private var foot: some View {
        if session.isOver {
            HStack {
                Text("Die Verbindung ist zu Ende.").font(.callout)
                Spacer()
                Button("Neu verbinden") { session.connect() }.buttonStyle(.glassProminent)
            }
            .padding(12)
            .glassEffect(.regular, in: .rect(cornerRadius: 24))
            .padding(10)
        } else if isOpen {
            VStack(spacing: 8) {
                if finding { finder }
                TerminalKeys(session: session)
            }
            .padding(.bottom, 6)
        }
    }

    private var finder: some View {
        HStack(spacing: 10) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
            TextField("Suchen", text: $search)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .onSubmit { place = session.find(search, back: true) }
            Text(place).font(.footnote).foregroundStyle(.secondary)
            Button("Vorheriger", systemImage: "chevron.up") { place = session.find(search, back: true) }
            Button("Nächster", systemImage: "chevron.down") { place = session.find(search, back: false) }
            Button("Fertig", systemImage: "xmark") {
                finding = false
                _ = session.find("", back: false)
            }
        }
        .labelStyle(.iconOnly)
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .glassEffect()
        .padding(.horizontal, 10)
    }

    private var menu: some View {
        Menu("Mehr", systemImage: "ellipsis") {
            Picker("Farben", systemImage: "paintpalette", selection: Bindable(hub).saved.pen.theme) {
                ForEach(Array(Theme.all(dark: scheme == .dark).enumerated()), id: \.offset) { index, theme in Text(theme.name).tag(index) }
            }
            .pickerStyle(.menu)
            ControlGroup("Schriftgröße") {
                Button("Kleiner", systemImage: "textformat.size.smaller") { hub.saved.pen.size = max(8, hub.saved.pen.size - 1) }
                Button("Größer", systemImage: "textformat.size.larger") { hub.saved.pen.size = min(28, hub.saved.pen.size + 1) }
            }
            Button("Suchen", systemImage: "magnifyingglass") { finding = true }
            Button("Neue Konsole", systemImage: "plus") { hub.openTerminal(session.address) }
            Button("Dateien", systemImage: "folder") { hub.openFiles(session.address) }
            Divider()
            Button("Beenden", systemImage: "xmark", role: .destructive) { leave() }
        }
    }

    private func leave() {
        dismiss()
        hub.terminals.close(session.id)
    }

    private func dress() {
        session.dress(theme, size: hub.saved.pen.size)
    }
}

struct TerminalHost: UIViewRepresentable {
    let session: TerminalSession

    func makeUIView(context: Context) -> UIView { session.view }
    func updateUIView(_ view: UIView, context: Context) {}
}

struct TerminalKeys: View {
    let session: TerminalSession

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 4) {
                key("Esc") { session.press("\u{1B}") }
                key("Tab") { session.press("\t") }
                key("Strg", on: session.control) { session.toggleControl() }
                symbol("Links", "arrow.left") { session.arrow("D") }
                symbol("Hoch", "arrow.up") { session.arrow("A") }
                symbol("Runter", "arrow.down") { session.arrow("B") }
                symbol("Rechts", "arrow.right") { session.arrow("C") }
                symbol("Einfügen", "doc.on.clipboard") { session.view.paste(nil) }
                ForEach(["/", "|", "-", "~", "_", "$", "\\", "*"], id: \.self) { sign in key(sign) { session.press(sign) } }
                key("Strg+C") { session.press("\u{3}") }
                symbol("Tastatur", "keyboard.chevron.compact.down") {
                    _ = session.view.isFirstResponder ? session.view.resignFirstResponder() : session.view.becomeFirstResponder()
                }
            }
            .padding(5)
        }
        .glassEffect(.regular, in: .capsule)
        .clipShape(.capsule)
        .padding(.horizontal, 10)
    }

    private func key(_ label: String, on: Bool = false, _ run: @escaping () -> Void) -> some View {
        KeyCap(on: on, run: run) { Text(label).font(.callout.weight(.medium)) }
    }

    private func symbol(_ label: String, _ name: String, _ run: @escaping () -> Void) -> some View {
        KeyCap(on: false, run: run) { Image(systemName: name).font(.callout.weight(.medium)) }.accessibilityLabel(label)
    }
}

struct KeyCap<Inside: View>: View {
    var on = false
    let run: () -> Void
    @ViewBuilder let inside: Inside

    var body: some View {
        Button {
            UIImpactFeedbackGenerator(style: .light).impactOccurred(intensity: 0.6)
            run()
        } label: {
            inside
                .padding(.horizontal, 12)
                .frame(minWidth: 40, minHeight: 36)
                .foregroundStyle(on ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                .background(on ? AnyShapeStyle(Color(hex: 0xD9501C)) : AnyShapeStyle(.clear), in: .capsule)
                .contentShape(.capsule)
        }
        .buttonStyle(.plain)
    }
}

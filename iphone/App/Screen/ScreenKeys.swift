import SwiftUI

enum Key {
    static let enter: UInt16 = 0x28
    static let escape: UInt16 = 0x29
    static let back: UInt16 = 0x2A
    static let tab: UInt16 = 0x2B
    static let delete: UInt16 = 0x4C
    static let right: UInt16 = 0x4F
    static let left: UInt16 = 0x50
    static let down: UInt16 = 0x51
    static let up: UInt16 = 0x52
    static let control: UInt16 = 0xE0
    static let shift: UInt16 = 0xE1
    static let option: UInt16 = 0xE2
    static let windows: UInt16 = 0xE3
}

struct Chord: Identifiable {
    let label: String
    let symbol: String
    let keys: [UInt16]
    var id: String { label }

    static let all = [
        Chord(label: say("Kopieren"), symbol: "doc.on.doc", keys: [Key.control, 0x06]),
        Chord(label: say("Rückgängig"), symbol: "arrow.uturn.backward", keys: [Key.control, 0x1C]),
        Chord(label: say("Fenster wechseln"), symbol: "rectangle.on.rectangle", keys: [Key.option, Key.tab]),
        Chord(label: say("Desktop zeigen"), symbol: "menubar.dock.rectangle", keys: [Key.windows, 0x07]),
        Chord(label: say("Explorer öffnen"), symbol: "folder", keys: [Key.windows, 0x08]),
        Chord(label: say("Fenster schließen"), symbol: "xmark.square", keys: [Key.option, 0x3D]),
        Chord(label: say("Task-Manager"), symbol: "chart.bar", keys: [Key.control, Key.shift, Key.escape]),
        Chord(label: say("Bildschirmfoto"), symbol: "camera.viewfinder", keys: [Key.windows, Key.shift, 0x16])
    ]
}

extension ScreenModel {
    func press(_ usage: UInt16, down: Bool) {
        guard !onlyWatch else { return }
        screen?.key(usage: usage, down: down)
    }

    func strike(_ usage: UInt16) {
        press(usage, down: true)
        press(usage, down: false)
        letGo()
    }

    func strike(_ chord: Chord) {
        letGo()
        chord.keys.forEach { press($0, down: true) }
        chord.keys.reversed().forEach { press($0, down: false) }
    }

    func toggle(_ usage: UInt16) {
        let down = held.insert(usage).inserted
        if !down { held.remove(usage) }
        press(usage, down: down)
    }

    func letGo() {
        for usage in held { screen?.key(usage: usage, down: false) }
        if !held.isEmpty { held = [] }
    }

    func write(_ text: String) {
        guard !onlyWatch else { return }
        for part in text.split(separator: "\n", omittingEmptySubsequences: false).enumerated() {
            if part.offset > 0 { strike(Key.enter) }
            if !part.element.isEmpty { screen?.write(text: String(part.element)) }
        }
        letGo()
    }

    func paste() {
        guard let text = UIPasteboard.general.string, !text.isEmpty, let screen, !onlyWatch else { return }
        letGo()
        guard plan.clipboard else { return write(text) }
        screen.clip(text: text)
        Task {
            try? await Task.sleep(for: .milliseconds(180))
            strike(Chord(label: "", symbol: "", keys: [Key.control, 0x19]))
        }
    }

    func point(_ place: CGPoint) {
        spot = place.bounded
        guard !onlyWatch else { return }
        screen?.point(x: Float(spot.x), y: Float(spot.y))
    }

    func button(_ which: UInt8, down: Bool) {
        guard !onlyWatch else { return }
        screen?.button(which: which, down: down)
    }

    func click(_ which: UInt8) {
        button(which, down: true)
        button(which, down: false)
    }
}

struct ScreenKeys: View {
    let model: ScreenModel

    var body: some View {
        HStack(spacing: 0) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 3) {
                    key("Esc") { model.strike(Key.escape) }
                    key("Tab") { model.strike(Key.tab) }
                    hold(say("Strg"), Key.control)
                    hold("Alt", Key.option)
                    hold("Win", Key.windows)
                    KeyCap(on: model.held.contains(Key.shift), run: { model.toggle(Key.shift) }) { Image(systemName: "shift") }
                        .accessibilityLabel(say("Umschalt"))
                    symbol(say("Links"), "arrow.left", Key.left)
                    symbol(say("Hoch"), "arrow.up", Key.up)
                    symbol(say("Runter"), "arrow.down", Key.down)
                    symbol(say("Rechts"), "arrow.right", Key.right)
                    key(say("Entf")) { model.strike(Key.delete) }
                    key(say("Pos1")) { model.strike(0x4A) }
                    key(say("Ende")) { model.strike(0x4D) }
                    ForEach(1..<13) { number in key("F\(number)") { model.strike(0x39 + UInt16(number)) } }
                }
                .font(.callout.weight(.medium))
                .padding(5)
            }
            KeyCap(run: { model.isTyping = false }) { Image(systemName: "keyboard.chevron.compact.down") }
                .accessibilityLabel(say("Tastatur schließen"))
                .padding(.trailing, 5)
        }
        .glassEffect(.regular, in: .capsule)
        .clipShape(.capsule)
    }

    private func key(_ label: String, _ run: @escaping () -> Void) -> some View {
        KeyCap(run: run) { Text(label) }
    }

    private func hold(_ label: String, _ usage: UInt16) -> some View {
        KeyCap(on: model.held.contains(usage), run: { model.toggle(usage) }) { Text(label) }
    }

    private func symbol(_ label: String, _ name: String, _ usage: UInt16) -> some View {
        KeyCap(run: { model.strike(usage) }) { Image(systemName: name) }.accessibilityLabel(label)
    }
}

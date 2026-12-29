import Foundation
import SwiftTerm
import UIKit

@MainActor @Observable
final class Terminals {
    var all: [TerminalSession] = []

    func start(_ address: String, hub: Hub) -> TerminalSession {
        let session = TerminalSession(address: address, hub: hub)
        all.append(session)
        return session
    }

    func find(_ id: UUID) -> TerminalSession? {
        all.first { $0.id == id }
    }

    func close(_ id: UUID) {
        find(id)?.end()
        all.removeAll { $0.id == id }
    }
}

final class ShellEar: ShellWatcher, @unchecked Sendable {
    private weak var session: TerminalSession?

    init(_ session: TerminalSession) {
        self.session = session
    }

    func output(data: Data) {
        DispatchQueue.main.async { [weak session] in
            MainActor.assumeIsolated { session?.show(data) }
        }
    }

    func ended() {
        DispatchQueue.main.async { [weak session] in
            MainActor.assumeIsolated { session?.closed() }
        }
    }
}

@MainActor @Observable
final class TerminalSession: Identifiable {
    let id = UUID()
    let address: String
    let gate: Gate
    var line = say("Läuft")
    var title = ""
    var isOver = false
    var control = false
    @ObservationIgnored let view: TerminalView
    @ObservationIgnored private var shell: Shell?
    @ObservationIgnored private var hands: TerminalHands?
    @ObservationIgnored private var size = (columns: 80, rows: 24)
    @ObservationIgnored private var round = 0

    init(address: String, hub: Hub) {
        self.address = address
        gate = Gate(address: address, hub: hub)
        view = TerminalView(frame: CGRect(x: 0, y: 0, width: 390, height: 600))
        view.inputAccessoryView = nil
        view.contentInsetAdjustmentBehavior = .never
        view.keyboardDismissMode = .interactive
        view.accessibilityIdentifier = "konsole"
        let hands = TerminalHands(self)
        self.hands = hands
        view.terminalDelegate = hands
        view.changeScrollback(5000)
        connect()
    }

    func connect() {
        isOver = false
        line = say("Verbindet …")
        round += 1
        gate.pass { [weak self] door in
            guard let self else { return }
            shell = try await door.shell(columns: UInt32(size.columns), rows: UInt32(size.rows), watcher: ShellEar(self))
            line = say("Läuft")
            shell?.resize(columns: UInt32(size.columns), rows: UInt32(size.rows))
        }
    }

    func show(_ data: Data) {
        view.feed(byteArray: ArraySlice(data))
    }

    func closed() {
        guard shell != nil else { return }
        shell = nil
        isOver = true
        line = say("Beendet")
        _ = view.resignFirstResponder()
        gate.leave()
    }

    func end() {
        shell = nil
        gate.leave()
    }

    func resized(_ columns: Int, _ rows: Int) {
        size = (columns, rows)
        shell?.resize(columns: UInt32(columns), rows: UInt32(rows))
    }

    func send(_ data: ArraySlice<UInt8>) {
        shell?.send(data: Data(data))
        if control != view.controlModifier { control = view.controlModifier }
    }

    func press(_ text: String) {
        send(ArraySlice(Array(text.utf8)))
    }

    func arrow(_ letter: String) {
        press(view.getTerminal().applicationCursor ? "\u{1B}O\(letter)" : "\u{1B}[\(letter)")
    }

    func toggleControl() {
        view.controlModifier.toggle()
        control = view.controlModifier
        if !view.isFirstResponder { _ = view.becomeFirstResponder() }
    }

    func dress(_ theme: Theme, size: Double) {
        view.nativeBackgroundColor = UIColor(hex: theme.back)
        view.nativeForegroundColor = UIColor(hex: theme.front)
        view.caretColor = UIColor(hex: theme.cursor)
        view.selectedTextBackgroundColor = UIColor(hex: theme.mark)
        view.backgroundColor = UIColor(hex: theme.back)
        view.keyboardAppearance = theme.isDark ? .dark : .light
        view.indicatorStyle = theme.isDark ? .white : .black
        view.installColors(
            theme.colors.map { color in
                SwiftTerm.Color(red8: UInt16(color >> 16 & 0xFF), green8: UInt16(color >> 8 & 0xFF), blue8: UInt16(color & 0xFF))
            }
        )
        if view.font.pointSize != size { view.font = .monospacedSystemFont(ofSize: size, weight: .regular) }
    }

    func find(_ text: String, back: Bool) -> String {
        guard !text.isEmpty else {
            view.clearSearch()
            return ""
        }
        let found = back ? view.findPrevious(text) : view.findNext(text)
        guard found else { return say("Nichts gefunden") }
        let place = view.searchMatchSummary(text)
        return say("{} von {}", place.index, place.total)
    }
}

final class TerminalHands: TerminalViewDelegate {
    private weak var session: TerminalSession?

    init(_ session: TerminalSession) {
        self.session = session
    }

    private func tell(_ work: @MainActor (TerminalSession) -> Void) {
        MainActor.assumeIsolated {
            if let session { work(session) }
        }
    }

    func sizeChanged(source: TerminalView, newCols: Int, newRows: Int) {
        tell { $0.resized(newCols, newRows) }
    }

    func setTerminalTitle(source: TerminalView, title: String) {
        tell { $0.title = title }
    }

    func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}

    func send(source: TerminalView, data: ArraySlice<UInt8>) {
        tell { $0.send(data) }
    }

    func scrolled(source: TerminalView, position: Double) {}

    func requestOpenLink(source: TerminalView, link: String, params: [String: String]) {
        guard let url = URL(string: link), ["http", "https"].contains(url.scheme) else { return }
        MainActor.assumeIsolated { UIApplication.shared.open(url) }
    }

    func bell(source: TerminalView) {
        MainActor.assumeIsolated { UIImpactFeedbackGenerator(style: .soft).impactOccurred() }
    }

    func clipboardCopy(source: TerminalView, content: Data) {
        UIPasteboard.general.string = String(data: content, encoding: .utf8)
    }

    func clipboardRead(source: TerminalView) -> Data? { nil }
    func iTermContent(source: TerminalView, content: ArraySlice<UInt8>) {}
    func rangeChanged(source: TerminalView, startY: Int, endY: Int) {}
}

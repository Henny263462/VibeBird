import Foundation
import SwiftTerm
import UIKit

@MainActor @Observable
final class Terminals {
    var all: [TerminalSession] = []

    @ObservationIgnored private var left: Date?

    func start(_ address: String, name: String?, hub: Hub) -> TerminalSession {
        let session = TerminalSession(address: address, name: name, hub: hub)
        all.append(session)
        return session
    }

    func find(_ id: UUID) -> TerminalSession? {
        all.first { $0.id == id }
    }

    func close(_ id: UUID) {
        find(id)?.finish()
        all.removeAll { $0.id == id }
    }

    func changed(to active: Bool) {
        guard active else { return left = .now }
        let away = left.map { Date.now.timeIntervalSince($0) } ?? 0
        left = nil
        for session in all where session.isCut || away > 25 && session.lasts && !session.isOver { session.connect() }
    }
}

final class ShellEar: ShellWatcher, @unchecked Sendable {
    private weak var session: TerminalSession?
    private let round: Int

    init(_ session: TerminalSession, _ round: Int) {
        self.session = session
        self.round = round
    }

    private func tell(_ work: @escaping @MainActor (TerminalSession) -> Void) {
        DispatchQueue.main.async { [weak session, round] in
            MainActor.assumeIsolated {
                if let session, session.round == round { work(session) }
            }
        }
    }

    func past(columns: UInt32, rows: UInt32, data: Data) {
        tell { $0.replay(Int(columns), Int(rows), data) }
    }

    func output(data: Data) {
        tell { $0.show(data) }
    }

    func ended(how: Ending) {
        tell { $0.closed(how) }
    }
}

@MainActor @Observable
final class TerminalSession: Identifiable {
    let id = UUID()
    let address: String
    let name: String
    let gate: Gate
    var line = say("Läuft")
    var title = ""
    var isOver = false
    var isCut = false
    var reason = ""
    var control = false
    @ObservationIgnored let view: TerminalView
    @ObservationIgnored private var shell: Shell?
    @ObservationIgnored private var hands: TerminalHands?
    @ObservationIgnored private var size = (columns: 80, rows: 24)
    @ObservationIgnored private(set) var round = 0
    @ObservationIgnored private(set) var isQuiet = false
    @ObservationIgnored private var begun = Date.now
    @ObservationIgnored private weak var hub: Hub?

    var lasts: Bool { gate.device?.isCurrent ?? false }

    init(address: String, name: String?, hub: Hub) {
        self.address = address
        self.name = name ?? UUID().uuidString
        self.hub = hub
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
        (isOver, isCut, shell) = (false, false, nil)
        line = say("Verbindet …")
        round += 1
        gate.leave()
        let round = round
        gate.pass { [weak self] door in
            guard let self else { return }
            let known = lasts ? name : ""
            let opened = try await door.shell(id: known, columns: UInt32(size.columns), rows: UInt32(size.rows), watcher: ShellEar(self, round))
            guard self.round == round, !isOver else { return }
            shell = opened
            begun = .now
            line = say("Läuft")
            shell?.resize(columns: UInt32(size.columns), rows: UInt32(size.rows))
        }
    }

    func show(_ data: Data) {
        view.feed(byteArray: ArraySlice(data))
    }

    func replay(_ columns: Int, _ rows: Int, _ data: Data) {
        isQuiet = true
        defer { isQuiet = false }
        let terminal = view.getTerminal()
        terminal.resize(cols: columns, rows: rows)
        terminal.resetToInitialState()
        view.feed(byteArray: ArraySlice(data))
        terminal.resize(cols: size.columns, rows: size.rows)
        view.feed(byteArray: [])
    }

    func closed(_ how: Ending) {
        if how == .cut, lasts, begun.timeIntervalSinceNow < -5 {
            guard hub?.isActive == true else { return isCut = true }
            return connect()
        }
        shell = nil
        isOver = true
        line = say("Beendet")
        reason = how == .taken && lasts ? say("Diese Konsole ist jetzt auf einem anderen Gerät offen.") : say("Die Verbindung ist zu Ende.")
        _ = view.resignFirstResponder()
        gate.leave()
    }

    func finish() {
        round += 1
        guard let shell else { return gate.leave() }
        shell.finish()
        self.shell = nil
        Task { [gate] in
            try? await Task.sleep(for: .milliseconds(600))
            gate.leave()
        }
    }

    func resized(_ columns: Int, _ rows: Int) {
        size = (columns, rows)
        shell?.resize(columns: UInt32(columns), rows: UInt32(rows))
    }

    func send(_ data: ArraySlice<UInt8>) {
        guard !isQuiet else { return }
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
        tell { if !$0.isQuiet { UIImpactFeedbackGenerator(style: .soft).impactOccurred() } }
    }

    func clipboardCopy(source: TerminalView, content: Data) {
        tell { if !$0.isQuiet { UIPasteboard.general.string = String(data: content, encoding: .utf8) } }
    }

    func clipboardRead(source: TerminalView) -> Data? { nil }
    func iTermContent(source: TerminalView, content: ArraySlice<UInt8>) {}
    func rangeChanged(source: TerminalView, startY: Int, endY: Int) {}
}

import AVFoundation
import SwiftUI

@MainActor @Observable
final class ScreenModel {
    let address: String
    let gate: Gate
    var plan: ScreenPlan { didSet { if plan != oldValue { planned() } } }
    var monitors: [Monitor] = []
    var monitor = UInt32.max
    var size = CGSize(width: 1920, height: 1080)
    var codec = ""
    var encoder = ""
    var values: (frames: Float, megabits: Float, delay: Float, loss: Float)?
    var trouble: String?
    var hasPicture = false
    var isBack = false
    var onlyWatch = false { didSet { screen?.watch(only: onlyWatch) } }
    var held: Set<UInt16> = []
    var arrow: Arrow?
    var arrowShown = true
    var spot = CGPoint(x: 0.5, y: 0.5)
    var isTyping = false
    let feed = Feed()
    @ObservationIgnored private(set) var screen: Screen?
    @ObservationIgnored private weak var hub: Hub?
    @ObservationIgnored private var speaker: Speaker?
    @ObservationIgnored private var tries = 0
    @ObservationIgnored private var visit = 0
    @ObservationIgnored private var waiting: Task<Void, Never>?

    init(address: String, hub: Hub) {
        self.address = address
        self.hub = hub
        gate = Gate(address: address, stage: true, hub: hub)
        plan = hub.plan(address)
        feed.first = { [weak self] in DispatchQueue.main.async { self?.shown() } }
    }

    var title: String { hub?.device(address)?.title ?? address }
    var canWrite: Bool { screen?.canWrite() ?? true }
    var isPlaying: Bool { plan.gaming && !arrowShown }

    func connect() {
        waiting?.cancel()
        shut()
        visit += 1
        let watcher = Watcher(model: self, feed: feed, visit: visit)
        feed.reset()
        gate.pass { [weak self] door in
            guard let self else { return }
            let screen = try await door.screen(wish: plan.wish, monitor: monitor, watcher: watcher)
            guard watcher.visit == visit else { return screen.close() }
            screen.watch(only: onlyWatch)
            screen.point(x: Float(spot.x), y: Float(spot.y))
            self.screen = screen
            feed.stuck = { [weak screen] in screen?.again() }
            hear()
        }
    }

    private func shown() {
        hasPicture = true
        isBack = true
        tries = 0
    }

    func leave() {
        waiting?.cancel()
        visit += 1
        shut()
        gate.leave()
    }

    func rest() {
        guard screen != nil else { return }
        leave()
    }

    private func shut() {
        letGo()
        speaker?.stop()
        speaker = nil
        screen?.close()
        screen = nil
        values = nil
        trouble = nil
        hasPicture = false
    }

    private func hear() {
        speaker?.stop()
        speaker = plan.sound ? screen.flatMap(Speaker.init) : nil
    }

    private func planned() {
        hub?.saved.plans[address] = plan
        screen?.wish(wish: plan.wish)
        if (speaker != nil) != plan.sound, screen != nil { hear() }
    }

    func choose(_ place: Int) {
        monitor = UInt32(place)
        screen?.monitor(monitor: monitor)
    }

    func tell(_ news: News) {
        switch news {
        case .monitors(let all): monitors = all
        case .picture(let codec, let width, let height, let monitor, let encoder):
            (self.codec, self.encoder, self.monitor) = (codec, encoder, monitor)
            size = CGSize(width: Double(width), height: Double(height))
        case .trouble(let reason): trouble = reason
        case .stats(let frames, let megabits, let delay, let loss): values = (frames, megabits, delay, loss)
        case .closed(let reason): lost(reason)
        }
    }

    private func lost(_ reason: String?) {
        shut()
        guard tries < 5 else {
            gate.state = .failed(reason ?? say("Die Verbindung ist abgerissen."))
            tries = 0
            return
        }
        tries += 1
        gate.state = .opening
        let wait = Double(tries)
        waiting = Task { [weak self] in
            try? await Task.sleep(for: .seconds(wait))
            if !Task.isCancelled { self?.connect() }
        }
    }

    func isCurrent(_ visit: Int) -> Bool { visit == self.visit }
}

final class Watcher: ScreenWatcher, @unchecked Sendable {
    private weak var model: ScreenModel?
    private let feed: Feed
    let visit: Int

    init(model: ScreenModel, feed: Feed, visit: Int) {
        (self.model, self.feed, self.visit) = (model, feed, visit)
    }

    private func pass(_ work: @escaping @MainActor (ScreenModel) -> Void) {
        DispatchQueue.main.async { [self] in
            MainActor.assumeIsolated {
                if let model, model.isCurrent(visit) { work(model) }
            }
        }
    }

    func frame(frame: Frame) { feed.show(frame) }
    func news(news: News) { pass { $0.tell(news) } }
    func pointer(shape: Arrow) { pass { $0.arrow = shape } }
    func pointerShown(shown: Bool) { pass { $0.arrowShown = shown } }

    func clip(text: String) {
        pass { if $0.plan.clipboard { UIPasteboard.general.string = text } }
    }
}

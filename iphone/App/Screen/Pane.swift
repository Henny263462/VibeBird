import AVFoundation
import SwiftUI
import UIKit

struct PaneHost: UIViewRepresentable {
    let model: ScreenModel
    let tap: () -> Void

    func makeUIView(context: Context) -> Pane { Pane(model: model) }

    func updateUIView(_ pane: Pane, context: Context) {
        pane.touched = tap
        pane.take(picture: model.size, arrow: model.arrow, shown: model.arrowShown || !model.plan.gaming)
        pane.hands.finger = model.plan.touch == .finger
        pane.type(model.isTyping)
    }
}

final class Pane: UIView, UIKeyInput {
    let model: ScreenModel
    var hands = Hands()
    var fit = Fit()
    var touched: () -> Void = {}
    private let cursor = CALayer()
    private var arrow: Arrow?
    private var keyboard: CGFloat = 0
    private var fingers: [UITouch] = []
    private var patience: Timer?
    private var slide: CADisplayLink?
    private var speed = CGVector.zero
    private var rest = CGVector.zero
    private let knock = UIImpactFeedbackGenerator(style: .medium)

    var hasText: Bool { true }
    var autocorrectionType = UITextAutocorrectionType.no
    var autocapitalizationType = UITextAutocapitalizationType.none
    var spellCheckingType = UITextSpellCheckingType.no
    var smartQuotesType = UITextSmartQuotesType.no
    var smartDashesType = UITextSmartDashesType.no
    var smartInsertDeleteType = UITextSmartInsertDeleteType.no
    var keyboardAppearance = UIKeyboardAppearance.dark
    override var canBecomeFirstResponder: Bool { true }
    override var editingInteractionConfiguration: UIEditingInteractionConfiguration { .none }

    init(model: ScreenModel) {
        self.model = model
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        clipsToBounds = true
        isAccessibilityElement = true
        accessibilityIdentifier = "bild"
        accessibilityLabel = say("Bild von {}", model.title)
        layer.addSublayer(model.feed.layer)
        layer.addSublayer(cursor)
        cursor.magnificationFilter = .nearest
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(keys), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
    }

    required init?(coder: NSCoder) { nil }

    @objc private func keys(_ note: Notification) {
        guard let window, let end = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        let height = max(0, bounds.maxY - convert(end, from: window.screen.coordinateSpace).minY)
        guard height != keyboard else { return }
        keyboard = height
        setNeedsLayout()
        let time = note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double ?? 0.25
        UIView.animate(withDuration: time) { self.layoutIfNeeded() }
    }

    func type(_ wanted: Bool) {
        guard wanted != isFirstResponder else { return }
        DispatchQueue.main.async { [self] in _ = wanted ? becomeFirstResponder() : resignFirstResponder() }
    }

    override func resignFirstResponder() -> Bool {
        if model.isTyping { DispatchQueue.main.async { self.model.isTyping = false } }
        return super.resignFirstResponder()
    }

    func insertText(_ text: String) { model.write(text) }
    func deleteBackward() { model.strike(Key.back) }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) { send(presses, down: true) }
    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) { send(presses, down: false) }
    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) { send(presses, down: false) }

    private func send(_ presses: Set<UIPress>, down: Bool) {
        for press in presses {
            if let key = press.key { model.press(UInt16(key.keyCode.rawValue), down: down) }
        }
    }

    func take(picture: CGSize, arrow: Arrow?, shown: Bool) {
        if picture != fit.picture {
            fit.picture = picture
            fit.zoom = 1
            setNeedsLayout()
        }
        if arrow != self.arrow {
            self.arrow = arrow
            cursor.contents = arrow.flatMap(Pane.image)
        }
        cursor.isHidden = !shown || arrow == nil
        place()
    }

    private static func image(_ arrow: Arrow) -> CGImage? {
        guard let source = CGDataProvider(data: arrow.pixels as CFData) else { return nil }
        let order = CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.first.rawValue
        return CGImage(
            width: Int(arrow.width), height: Int(arrow.height), bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: Int(arrow.width) * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: order), provider: source, decode: nil,
            shouldInterpolate: false, intent: .defaultIntent
        )
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let bar: CGFloat = keyboard > 0 ? 56 : 0
        let top = bounds.height > bounds.width ? safeAreaInsets.top : 0
        fit.bounds = bounds.size
        fit.free = CGRect(x: 0, y: top, width: bounds.width, height: max(40, bounds.height - top - keyboard - bar))
        fit.settle()
        if keyboard > 0 || fit.zoom > 1 { fit.reveal(model.spot) }
        place()
    }

    private func place() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        model.feed.layer.frame = fit.frame
        if let arrow {
            let size = max(fit.scale, 0.5)
            let tip = fit.point(at: model.spot)
            cursor.frame = CGRect(
                x: tip.x - CGFloat(arrow.hotX) * size, y: tip.y - CGFloat(arrow.hotY) * size, width: CGFloat(arrow.width) * size,
                height: CGFloat(arrow.height) * size
            )
        }
        CATransaction.commit()
        hands.zoomed = fit.zoom > 1.01
    }

    private var places: [CGPoint] { fingers.map { $0.location(in: self) } }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        if fingers.isEmpty { touched() }
        stop()
        fingers += touches.filter { !fingers.contains($0) }
        run(hands.down(places, at: CACurrentMediaTime()))
        patience?.invalidate()
        patience = .scheduledTimer(withTimeInterval: Hands.patience + 0.01, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.run(self.hands.wait(CACurrentMediaTime()))
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        run(hands.move(places, at: CACurrentMediaTime()))
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { lift(touches, broken: false) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { lift(touches, broken: true) }

    private func lift(_ touches: Set<UITouch>, broken: Bool) {
        fingers.removeAll { touches.contains($0) }
        run(hands.up(places, at: CACurrentMediaTime(), broken: broken))
        if fingers.isEmpty { patience?.invalidate() }
    }

    private func run(_ deeds: [Hands.Deed]) {
        for deed in deeds {
            switch deed {
            case .glide(let step, let speed): glide(step, speed)
            case .place(let place): point(place)
            case .click(let which, let place):
                if hands.finger { point(place) }
                model.click(which)
            case .drag(let down, let place):
                if hands.finger { point(place) }
                model.button(0, down: down)
            case .grab(let place, let way):
                if hands.finger { point(place) }
                if !model.isPlaying { model.point(fit.beside(model.spot, along: way)) }
                model.button(0, down: true)
            case .scroll(let step): scroll(step)
            case .fling(let speed): fling(speed)
            case .pan(let step):
                fit.origin.x += step.dx
                fit.origin.y += step.dy
                fit.settle()
            case .zoom(let factor, let place): fit.zoom(to: fit.zoom * factor, around: place)
            case .held: knock.impactOccurred()
            case .keyboard: model.isTyping.toggle()
            }
        }
        if !deeds.isEmpty { place() }
    }

    private func glide(_ step: CGVector, _ speed: CGFloat) {
        let pace = model.plan.pace * (0.75 + min(1.5, speed / 700))
        if model.isPlaying {
            guard !model.onlyWatch else { return }
            rest = CGVector(dx: rest.dx + step.dx * pace * 2, dy: rest.dy + step.dy * pace * 2)
            let whole = CGVector(dx: rest.dx.rounded(.towardZero), dy: rest.dy.rounded(.towardZero))
            rest = CGVector(dx: rest.dx - whole.dx, dy: rest.dy - whole.dy)
            model.screen?.nudge(x: Int16(clamping: Int(whole.dx)), y: Int16(clamping: Int(whole.dy)))
            return
        }
        guard fit.size.width > 0, fit.size.height > 0 else { return }
        model.point(CGPoint(x: model.spot.x + step.dx * pace / fit.size.width, y: model.spot.y + step.dy * pace / fit.size.height))
        if fit.zoom > 1 || keyboard > 0 { fit.reveal(model.spot) }
    }

    private func point(_ place: CGPoint) { model.point(fit.spot(at: place)) }

    private func scroll(_ step: CGVector) {
        guard !model.onlyWatch else { return }
        let units = min(5, max(1.5, 1.2 / max(0.01, fit.scale)))
        rest = CGVector(dx: rest.dx - step.dx * units, dy: rest.dy + step.dy * units)
        let whole = CGVector(dx: rest.dx.rounded(.towardZero), dy: rest.dy.rounded(.towardZero))
        rest = CGVector(dx: rest.dx - whole.dx, dy: rest.dy - whole.dy)
        guard whole != .zero else { return }
        model.screen?.wheel(x: Int16(clamping: Int(whole.dx)), y: Int16(clamping: Int(whole.dy)))
    }

    private func fling(_ speed: CGVector) {
        self.speed = speed
        slide = CADisplayLink(target: self, selector: #selector(coast))
        slide?.add(to: .main, forMode: .common)
    }

    @objc private func coast(_ link: CADisplayLink) {
        let time = link.targetTimestamp - link.timestamp
        scroll(CGVector(dx: speed.dx * time, dy: speed.dy * time))
        let less = pow(0.045, time)
        speed = CGVector(dx: speed.dx * less, dy: speed.dy * less)
        if hypot(speed.dx, speed.dy) < 14 { stop() }
    }

    private func stop() {
        slide?.invalidate()
        slide = nil
        rest = .zero
    }

    override func willMove(toWindow window: UIWindow?) {
        if window == nil {
            stop()
            patience?.invalidate()
        }
        super.willMove(toWindow: window)
    }
}

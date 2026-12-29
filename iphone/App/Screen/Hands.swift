import CoreGraphics
import Foundation

struct Hands {
    enum Deed: Equatable {
        case glide(CGVector, speed: CGFloat)
        case place(CGPoint)
        case click(UInt8, at: CGPoint)
        case drag(down: Bool, at: CGPoint)
        case grab(CGPoint, along: CGVector)
        case scroll(CGVector)
        case fling(CGVector)
        case pan(CGVector)
        case zoom(CGFloat, at: CGPoint)
        case held
        case keyboard
    }

    private enum State { case idle, undecided, moving, scrolling, pinching, held, dragging, spent }

    static let patience = 0.42
    static let again = 0.3
    var finger = false
    var zoomed = false
    private var state = State.idle
    private var fingers = 0
    private var most = 0
    private var second = false
    private var began = 0.0
    private var start = CGPoint.zero
    private var last = CGPoint.zero
    private var gap: CGFloat = 0
    private var speed = CGVector.zero
    private var before = 0.0
    private var tapped = (time: 0.0, place: CGPoint.zero)
    private var loose: (speed: CGVector, time: Double)?

    init() {}

    private static func middle(_ places: [CGPoint]) -> CGPoint {
        let count = CGFloat(max(1, places.count))
        return CGPoint(x: places.map(\.x).reduce(0, +) / count, y: places.map(\.y).reduce(0, +) / count)
    }

    private static func gap(_ places: [CGPoint]) -> CGFloat {
        places.count > 1 ? places[0].far(from: places[1]) : 0
    }

    mutating func down(_ places: [CGPoint], at time: Double) -> [Deed] {
        var deeds: [Deed] = []
        if state == .dragging { deeds.append(.drag(down: false, at: last)) }
        if fingers == 0 {
            (state, began, most, loose) = (.undecided, time, 0, nil)
            second = time - tapped.time < Hands.again && Hands.middle(places).far(from: tapped.place) < (finger ? 26 : 40)
        }
        if places.count > 1 { second = false }
        if state == .dragging || state == .held { state = .spent }
        if state == .moving || state == .scrolling { state = fingers == 0 ? state : .undecided }
        rest(places, time)
        most = max(most, fingers)
        return deeds
    }

    private mutating func rest(_ places: [CGPoint], _ time: Double) {
        fingers = places.count
        (start, last, gap) = (Hands.middle(places), Hands.middle(places), Hands.gap(places))
        (speed, before) = (.zero, time)
    }

    mutating func move(_ places: [CGPoint], at time: Double) -> [Deed] {
        guard places.count == fingers, fingers > 0 else { return [] }
        let now = Hands.middle(places)
        let wide = Hands.gap(places)
        var deeds: [Deed] = []
        if second, state == .undecided || state == .held, now.far(from: start) > 6 {
            if state == .undecided { deeds.append(.held) }
            deeds.append(.grab(finger ? tapped.place : start, along: now - start))
            (state, last) = (.dragging, start)
        }
        if state == .undecided, !second {
            decide(now, wide)
            guard state != .undecided else { return [] }
            if state == .moving || state == .scrolling { last = start }
        }
        if state == .held, now.far(from: start) > 7 {
            state = .dragging
            deeds.append(.drag(down: true, at: start))
        }
        let step = now - last
        let passed = max(0.001, time - before)
        let quick = CGVector(dx: step.dx / passed, dy: step.dy / passed)
        speed = CGVector(dx: speed.dx * 0.6 + quick.dx * 0.4, dy: speed.dy * 0.6 + quick.dy * 0.4)
        switch state {
        case .moving: deeds.append(.glide(step, speed: hypot(quick.dx, quick.dy)))
        case .dragging: deeds.append(finger ? .place(now) : .glide(step, speed: hypot(quick.dx, quick.dy)))
        case .scrolling: deeds.append(finger && fingers == 2 && zoomed ? .pan(step) : .scroll(step))
        case .pinching:
            deeds.append(.pan(step))
            if gap > 1 { deeds.append(.zoom(wide / gap, at: now)) }
        case .idle, .undecided, .held, .spent: break
        }
        (last, gap, before) = (now, wide, time)
        return deeds
    }

    private mutating func decide(_ now: CGPoint, _ wide: CGFloat) {
        let far = now.far(from: start)
        switch fingers {
        case 1 where finger: if far > 9 { state = .scrolling }
        case 1: if far > 2.5 { state = .moving }
        case 2:
            let spread = abs(wide - gap)
            if spread > 16, spread > far { state = .pinching } else if far > 9 { state = .scrolling }
        default: if far > 24 { state = .spent }
        }
    }

    mutating func wait(_ time: Double) -> [Deed] {
        guard state == .undecided, fingers == 1, most == 1, time - began >= Hands.patience else { return [] }
        state = .held
        return finger && !second ? [.place(start), .held] : [.held]
    }

    mutating func up(_ places: [CGPoint], at time: Double, broken: Bool = false) -> [Deed] {
        let left = places.count
        var deeds: [Deed] = []
        if state == .dragging {
            deeds.append(.drag(down: false, at: last))
            state = .spent
        }
        if state == .scrolling, time - before < 0.05, hypot(speed.dx, speed.dy) > 120, !(finger && most == 2 && zoomed) {
            loose = (speed, time)
        }
        guard left == 0 else {
            if state != .undecided { state = .spent }
            fingers = left
            if state == .undecided, most > 1 { (start, last) = (Hands.middle(places), Hands.middle(places)) }
            return deeds
        }
        let was = state
        (state, fingers) = (.idle, 0)
        if was != .undecided || broken { tapped.time = 0 }
        guard !broken else { return deeds }
        switch was {
        case .undecided where time - began < 0.5: deeds += tap(time)
        case .held: deeds.append(.click(second ? 0 : 1, at: start))
        default: if let loose, time - loose.time < 0.12 { deeds.append(.fling(loose.speed)) }
        }
        return deeds
    }

    private mutating func tap(_ time: Double) -> [Deed] {
        switch most {
        case 1:
            if time - tapped.time < 0.4, start.far(from: tapped.place) < 26 { start = tapped.place }
            tapped = (time, start)
            return [.click(0, at: start)]
        case 2: return [.click(1, at: start)]
        case 3: return [.keyboard]
        default: return []
        }
    }
}

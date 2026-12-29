import XCTest

final class Fingers {
    private typealias Make = @convention(c) (AnyObject, Selector, CGPoint, Double) -> Unmanaged<AnyObject>
    private typealias Step = @convention(c) (AnyObject, Selector, CGPoint, Double) -> Void
    private typealias Lift = @convention(c) (AnyObject, Selector, Double) -> Void
    private typealias Send = @convention(c) (AnyObject, Selector, UnsafeMutablePointer<NSError?>?) -> Bool
    private var paths: [NSObject] = []

    private func method<T>(_ thing: NSObject, _ name: String, as type: T.Type) throws -> (T, Selector) {
        let selector = NSSelectorFromString(name)
        guard thing.responds(to: selector) else { throw XCTSkip("Fehlt in diesem Xcode: \(name)") }
        return (unsafeBitCast(thing.method(for: selector), to: type), selector)
    }

    func touch(_ places: [(CGPoint, Double)], until end: Double) throws {
        guard let kind = NSClassFromString("XCPointerEventPath") as? NSObject.Type else { throw XCTSkip("XCPointerEventPath fehlt") }
        let raw = kind.perform(NSSelectorFromString("alloc")).takeUnretainedValue() as! NSObject
        let (make, making) = try method(raw, "initForTouchAtPoint:offset:", as: Make.self)
        let path = make(raw, making, places[0].0, places[0].1).takeUnretainedValue() as! NSObject
        let (step, stepping) = try method(path, "moveToPoint:atOffset:", as: Step.self)
        for (place, time) in places.dropFirst() { step(path, stepping, place, time) }
        let (lift, lifting) = try method(path, "liftUpAtOffset:", as: Lift.self)
        lift(path, lifting, end)
        paths.append(path)
    }

    func play() throws {
        guard let kind = NSClassFromString("XCSynthesizedEventRecord") as? NSObject.Type else { throw XCTSkip("XCSynthesizedEventRecord fehlt") }
        let raw = kind.perform(NSSelectorFromString("alloc")).takeUnretainedValue() as! NSObject
        let record = raw.perform(NSSelectorFromString("initWithName:"), with: "Finger").takeUnretainedValue() as! NSObject
        for path in paths { record.perform(NSSelectorFromString("addPointerEventPath:"), with: path) }
        let (send, sending) = try method(record, "synthesizeWithError:", as: Send.self)
        var trouble: NSError?
        XCTAssertTrue(send(record, sending, &trouble), "\(String(describing: trouble))")
    }
}

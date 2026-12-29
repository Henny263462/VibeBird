import XCTest

final class HandsTests: XCTestCase {
    private var hands = Hands()
    private let spot = CGPoint(x: 200, y: 300)

    override func setUp() { hands = Hands() }

    private func tap(_ place: CGPoint, _ time: Double) -> [Hands.Deed] {
        hands.down([place], at: time) + hands.up([], at: time + 0.06)
    }

    private func right(_ far: CGFloat) -> CGPoint { CGPoint(x: spot.x + far, y: spot.y) }

    private func drags(_ deeds: [Hands.Deed]) -> Bool {
        deeds.contains { if case .grab = $0 { true } else { false } }
    }

    func testTapThenDrag() {
        XCTAssertEqual(tap(spot, 10), [.click(0, at: spot)])
        XCTAssertEqual(hands.down([spot], at: 10.2), [])
        XCTAssertEqual(hands.move([right(4)], at: 10.22), [])
        let deeds = hands.move([right(10)], at: 10.24)
        XCTAssertEqual(Array(deeds.prefix(2)), [.held, .grab(spot, along: CGVector(dx: 10, dy: 0))])
        guard case .glide(let step, _) = deeds.last else { return XCTFail("\(deeds)") }
        XCTAssertEqual(step.dx, 10)
        XCTAssertEqual(hands.wait(10.7), [])
        XCTAssertEqual(hands.move([right(40)], at: 10.8).count, 1)
        XCTAssertEqual(hands.up([], at: 11), [.drag(down: false, at: right(40))])
    }

    func testTapThenHoldThenDrag() {
        _ = tap(spot, 10)
        _ = hands.down([spot], at: 10.2)
        XCTAssertEqual(hands.wait(10.63), [.held])
        let deeds = hands.move([right(8)], at: 12)
        XCTAssertEqual(deeds.first, .grab(spot, along: CGVector(dx: 8, dy: 0)))
        XCTAssertFalse(deeds.contains(.held))
        XCTAssertEqual(hands.up([], at: 13), [.drag(down: false, at: right(8))])
    }

    func testDoubleTapStaysDoubleClick() {
        XCTAssertEqual(tap(spot, 10), [.click(0, at: spot)])
        _ = hands.down([right(9)], at: 10.2)
        XCTAssertEqual(hands.move([right(13)], at: 10.23), [])
        XCTAssertEqual(hands.up([], at: 10.27), [.click(0, at: spot)])
    }

    func testLateOrFarTouchOnlyMoves() {
        for (place, time) in [(spot, 10.5), (CGPoint(x: 300, y: 300), 10.2)] {
            hands = Hands()
            _ = tap(spot, 10)
            _ = hands.down([place], at: time)
            XCTAssertFalse(drags(hands.move([CGPoint(x: place.x + 20, y: place.y)], at: time + 0.03)))
            XCTAssertEqual(hands.up([], at: time + 0.1), [])
        }
    }

    func testSwipeInBetweenForgetsTheTap() {
        _ = tap(spot, 10)
        _ = hands.down([CGPoint(x: 300, y: 300)], at: 10.1)
        _ = hands.move([spot], at: 10.15)
        _ = hands.up([], at: 10.16)
        _ = hands.down([spot], at: 10.2)
        XCTAssertFalse(drags(hands.move([right(20)], at: 10.22)))
    }

    func testSecondFingerScrolls() {
        _ = tap(spot, 10)
        _ = hands.down([spot], at: 10.2)
        _ = hands.down([spot, right(60)], at: 10.22)
        let deeds = hands.move([spot, right(60)].map { CGPoint(x: $0.x, y: $0.y + 20) }, at: 10.25)
        XCTAssertEqual(deeds, [.scroll(CGVector(dx: 0, dy: 20))])
    }

    func testHoldStillMeansRightClick() {
        _ = hands.down([spot], at: 10)
        XCTAssertEqual(hands.wait(10.43), [.held])
        XCTAssertEqual(hands.up([], at: 10.6), [.click(1, at: spot)])
    }

    func testFingerGrabsWhereItTapped() {
        hands.finger = true
        _ = tap(spot, 10)
        _ = hands.down([right(12)], at: 10.2)
        let deeds = hands.move([right(30)], at: 10.25)
        XCTAssertEqual(deeds, [.held, .grab(spot, along: CGVector(dx: 18, dy: 0)), .place(right(30))])
    }

    func testGrabMissesTheDoubleClick() {
        let fit = Fit()
        let across = fit.beside(CGPoint(x: 0.5, y: 0), along: CGVector(dx: 9, dy: 2))
        XCTAssertEqual(across.x, 0.5)
        XCTAssertEqual(across.y * 1080, 5, accuracy: 0.001)
        let down = fit.beside(CGPoint(x: 1, y: 0.4), along: CGVector(dx: 1, dy: 9))
        XCTAssertEqual((1 - down.x) * 1920, 5, accuracy: 0.001)
        XCTAssertEqual(down.y, 0.4)
    }
}

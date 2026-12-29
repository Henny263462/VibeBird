import XCTest

final class ScreenTests: Walk {
    private func openScreen() -> XCUIElement {
        start()
        openDevice()
        app.buttons["Bildschirm"].tap()
        wait(app.buttons["Tastatur"], 30)
        rest(3)
        return app.descendants(matching: .any)["bild"].firstMatch
    }

    override func tearDown() {
        XCUIDevice.shared.orientation = .portrait
    }

    func testPictureAndGestures() {
        let picture = openScreen()
        snap("20-bildschirm")
        let middle = picture.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        middle.tap()
        rest(0.6)
        middle.press(forDuration: 0.05, thenDragTo: picture.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.6)))
        rest(0.6)
        middle.press(forDuration: 0.8)
        rest(0.6)
        middle.press(forDuration: 0.8, thenDragTo: picture.coordinate(withNormalizedOffset: CGVector(dx: 0.6, dy: 0.55)))
        rest(0.6)
        picture.twoFingerTap()
        rest(0.6)
        picture.pinch(withScale: 2.4, velocity: 2)
        rest(1)
        snap("21-vergroessert")
        app.buttons["bedienung"].tap()
        rest(0.4)
        middle.press(forDuration: 0.05, thenDragTo: picture.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)))
        rest(0.6)
    }

    func testTapAndDrag() throws {
        let frame = openScreen().frame
        let place = CGPoint(x: frame.midX, y: frame.midY)
        let way = (0...12).map { (CGPoint(x: place.x + CGFloat($0) * 6, y: place.y), 0.2 + Double($0) * 0.03) }
        let fingers = Fingers()
        try fingers.touch([(place, 0)], until: 0.06)
        try fingers.touch(way, until: 0.7)
        try fingers.play()
        rest(1)
    }

    func testKeyboard() {
        _ = openScreen()
        app.buttons["Tastatur"].tap()
        wait(app.buttons["Strg"])
        rest(1.5)
        app.typeText("grün")
        app.buttons["Esc"].tap()
        app.buttons["Strg"].tap()
        rest(0.5)
        snap("22-tastatur")
        app.typeText("a")
        rest(0.5)
        app.buttons["Tastatur schließen"].tap()
        wait(app.buttons["Schließen"])
    }

    func testOptions() {
        _ = openScreen()
        app.buttons["mehr-bild"].firstMatch.tap()
        rest(1)
        snap("23-kuerzel")
        app.buttons["Einstellungen"].firstMatch.tap()
        wait(app.staticTexts["Bilder pro Sekunde"])
        rest(1)
        snap("24-bildoptionen")
    }

    func testWideAndBack() {
        _ = openScreen()
        XCUIDevice.shared.orientation = .landscapeLeft
        rest(3)
        snap("25-quer")
        app.buttons["Tastatur"].tap()
        wait(app.buttons["Strg"])
        rest(1.5)
        snap("27-quer-tastatur")
        app.buttons["Tastatur schließen"].tap()
        wait(app.buttons["Schließen"])
        XCUIDevice.shared.press(.home)
        rest(4)
        app.activate()
        wait(app.buttons["Schließen"], 30)
        rest(2)
        snap("26-zurueck")
        app.buttons["Schließen"].tap()
        wait(app.buttons["Dateien"])
    }
}

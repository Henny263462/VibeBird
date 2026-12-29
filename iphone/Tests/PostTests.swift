import XCTest

final class PostTests: Walk {
    func testShareMenu() {
        start()
        openDevice()
        app.buttons["Dateien"].tap()
        wait(text("Notizen.txt")).press(forDuration: 1.2)
        wait(app.buttons["Teilen oder sichern"]).tap()
        let entry = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'VibeBird'")).firstMatch
        rest(4)
        snap("30-teilen")
        wait(entry, 20)
        entry.tap()
        wait(text("An welches Gerät?"), 25)
        rest(3)
        snap("31-teilen-geraet")
        let row = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Arbeitszimmer' AND label CONTAINS 'Windows'")).firstMatch
        wait(row).tap()
        rest(0.7)
        snap("32-teilen-gesendet")
        rest(3)
    }

    func testClipboard() {
        UIPasteboard.general.string = "https://netbird.io/docs"
        start()
        openDevice()
        rest(1)
        app.buttons["Senden"].firstMatch.tap()
        rest(1)
        snap("33-senden")
        wait(app.buttons["Zwischenablage"]).tap()
        let allow = XCUIApplication(bundleIdentifier: "com.apple.springboard").buttons
            .matching(NSPredicate(format: "label IN %@", ["Einsetzen erlauben", "Allow Paste"])).firstMatch
        if allow.waitForExistence(timeout: 6) { allow.tap() }
        wait(text("Gesendet"))
        snap("34-gesendet")
    }

    func testArrived() {
        start("-post")
        wait(text("Packliste.txt"), 30)
        wait(text("https://netbird.io"))
        rest(2)
        snap("35-angekommen")
        text("Packliste.txt").tap()
        rest(4)
        snap("36-angekommen-offen")
    }
}

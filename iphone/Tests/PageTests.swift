import XCTest

final class PageTests: Walk {
    func testWelcomeAndAdding() {
        start("-leer")
        wait(app.buttons["Gerät eintragen"])
        snap("01-willkommen")
        app.buttons["Gerät eintragen"].tap()
        wait(app.textFields["adresse"]).typeText("127.0.0.1")
        snap("02-eintragen")
        app.buttons["Suchen"].firstMatch.tap()
        wait(text("Laptop"), 25)
    }

    func testStartAndDevice() {
        start()
        wait(app.staticTexts["Laptop"], 25)
        rest(3)
        snap("03-start")
        openDevice()
        rest(1)
        snap("04-geraet")
    }

    func testSettings() {
        start()
        wait(app.buttons["Einstellungen"]).tap()
        wait(app.staticTexts["Aussehen"])
        rest(1)
        snap("05-einstellungen")
    }

    func testFiles() {
        start()
        openDevice()
        app.buttons["Dateien"].tap()
        wait(text("Notizen.txt"))
        rest(1)
        snap("06-dateien")
        text("Bilder").tap()
        wait(text("Leerer Ordner"))
        snap("07-ordner")
        app.buttons["Neu"].tap()
        app.buttons["Neuer Ordner"].tap()
        let name = "Urlaub \(Int.random(in: 100...999))"
        wait(app.alerts.textFields.firstMatch).typeText(name)
        app.alerts.buttons["Anlegen"].tap()
        wait(text(name))
        text(name).press(forDuration: 1.2)
        rest(1)
        snap("08-dateimenue")
        wait(app.buttons["Löschen"]).tap()
        wait(app.buttons["„\(name)“ löschen"]).tap()
        wait(text("Leerer Ordner"))
    }

    func testPreview() {
        start()
        openDevice()
        app.buttons["Dateien"].tap()
        wait(text("Notizen.txt")).tap()
        rest(5)
        snap("09-vorschau")
        XCTAssertFalse(app.buttons["Neu"].isHittable)
    }

    func testTerminal() {
        start()
        openDevice()
        app.buttons["Konsole"].tap()
        wait(app.buttons["Strg"], 20)
        rest(2)
        app.typeText("echo Hallo $((40+2))\n")
        app.typeText("ls -lh\n")
        rest(2)
        snap("10-konsole")
        app.buttons["Mehr"].firstMatch.tap()
        rest(1)
        snap("11-konsolenmenue")
    }
}

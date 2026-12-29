import XCTest

final class CareTests: Walk {
    private func openConsole() {
        app.buttons["Konsole"].firstMatch.tap()
        wait(app.buttons["Strg"], 20)
        rest(2)
    }

    private func openPower() {
        app.buttons["Mehr"].firstMatch.tap()
        wait(app.buttons["Ausschalten"])
        rest(1.5)
        app.buttons["Ausschalten"].firstMatch.tap()
        rest(1.5)
    }

    func testLastingConsole() {
        start()
        openDevice()
        openConsole()
        app.typeText("for n in 1 2 3; do echo Zeile $n; done; sleep 400\n")
        rest(3)
        snap("40-konsole-vorher")
        app.terminate()
        app.launch()
        openDevice()
        wait(text("Laufende Konsolen"), 20)
        rest(1)
        snap("41-laufende-konsolen")
        let row = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Läuft seit'")).firstMatch
        wait(row).tap()
        wait(app.buttons["Strg"], 20)
        rest(3)
        snap("42-konsole-wieder")
        app.buttons["Mehr"].firstMatch.tap()
        wait(app.buttons["Beenden"]).tap()
        wait(app.buttons["Dateien"])
    }

    func testPower() {
        start()
        openDevice()
        openPower()
        wait(app.buttons["Sperren"])
        rest(1)
        snap("43-ausschalten")
        app.buttons["Sperren"].tap()
        rest(3)
        openPower()
        wait(app.buttons["Neu starten"]).tap()
        wait(text("Wirklich neu starten?"))
        rest(1)
        snap("44-neustart")
        wait(app.buttons["Neu starten"].firstMatch).tap()
        rest(3)
    }

    func testWaking() {
        start()
        wait(app.staticTexts["Laptop"], 25)
        app.staticTexts["Wohnzimmer"].firstMatch.tap()
        wait(app.buttons["Einschalten"])
        rest(1)
        snap("45-einschalten")
        app.buttons["Einschalten"].tap()
        wait(text("im selben Netz"), 30)
        snap("46-niemand-da")
    }
}

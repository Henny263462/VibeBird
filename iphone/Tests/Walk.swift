import XCTest

class Walk: XCTestCase {
    let app = XCUIApplication()

    override func setUp() {
        continueAfterFailure = false
    }

    func start(_ more: String...) {
        app.launchArguments = ["-buehne", "-AppleLanguages", "(de)", "-AppleLocale", "de_DE"] + more
        app.launch()
    }

    func snap(_ name: String) {
        let look = ProcessInfo.processInfo.environment["LOOK"] ?? "hell"
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = "\(name)-\(look)"
        picture.lifetime = .keepAlways
        add(picture)
    }

    @discardableResult
    func wait(_ element: XCUIElement, _ seconds: Double = 15, file: StaticString = #filePath, line: UInt = #line) -> XCUIElement {
        if !element.waitForExistence(timeout: seconds) {
            snap("fehlt")
            XCTFail("Fehlt: \(element)", file: file, line: line)
        }
        return element
    }

    func rest(_ seconds: Double) {
        RunLoop.current.run(until: .now + seconds)
    }

    func openDevice() {
        wait(app.staticTexts["Laptop"], 25)
        app.staticTexts["Arbeitszimmer"].firstMatch.tap()
        wait(app.buttons["Dateien"])
    }

    func text(_ part: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", part)).firstMatch
    }
}

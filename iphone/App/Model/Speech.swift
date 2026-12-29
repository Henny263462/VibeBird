import Foundation

enum Speech {
    static let code = Bundle.main.preferredLocalizations.first ?? "en"
    static let begun: Void = speak(code: code)

    static var name: String {
        Locale(identifier: code).localizedString(forLanguageCode: code)?.localizedCapitalized ?? code
    }
}

func say(_ text: String, _ parts: Any...) -> String {
    Speech.begun
    return spoken(text: text, parts: parts.map { "\($0)" })
}

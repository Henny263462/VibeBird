import Foundation

extension Trouble {
    var words: String {
        switch self {
        case .Access(let wrong): wrong ? say("Benutzer oder Passwort stimmt nicht.") : say("Benutzer oder Passwort fehlt.")
        case .Changed: say("Das Gerät hat eine andere Kennung als beim letzten Mal.")
        case .Failed(let reason): reason
        }
    }
}

func words(_ error: Error) -> String {
    (error as? Trouble)?.words ?? error.localizedDescription
}

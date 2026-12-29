import Foundation

@MainActor @Observable
final class Transfer: Identifiable {
    let id = UUID()
    let name: String
    let up: Bool
    var part = 0.0
    var words = ""
    var isCancelled = false
    @ObservationIgnored let load = Load()

    init(name: String, up: Bool) {
        self.name = name
        self.up = up
    }

    func cancel() {
        isCancelled = true
        load.cancel()
    }

    func watch() async {
        while !Task.isCancelled {
            let (done, total) = (load.done(), load.total())
            part = total == 0 ? 0 : Double(done) / Double(total)
            words = total == 0 ? say("Wird vorbereitet …") : say("{} von {}", size(done), size(total))
            try? await Task.sleep(for: .milliseconds(150))
        }
    }
}

func size(_ bytes: UInt64) -> String {
    Int64(clamping: bytes).formatted(.byteCount(style: .file))
}

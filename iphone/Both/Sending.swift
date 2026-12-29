import SwiftUI

enum Things {
    case files([URL])
    case text(String)

    var label: String {
        switch self {
        case .files(let urls): urls.count == 1 ? urls[0].lastPathComponent : say("{} Dateien", urls.count)
        case .text(let text): String(text.split(whereSeparator: \.isWhitespace).joined(separator: " ").prefix(80))
        }
    }

    var mark: (String, Color) {
        switch self {
        case .files(let urls): urls.count == 1 ? fileMark(urls[0].lastPathComponent) : ("doc.on.doc", .secondary)
        case .text(let text): (isLink(text) ? "link" : "text.alignleft", .secondary)
        }
    }

    var bytes: UInt64 {
        guard case .files(let urls) = self else { return 0 }
        return urls.reduce(0) { $0 + UInt64((try? $1.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0) }
    }
}

func isLink(_ text: String) -> Bool {
    let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
    return ["https://", "http://"].contains(where: text.hasPrefix) && !text.contains(where: \.isWhitespace)
}

@MainActor @Observable
final class Sending: Identifiable {
    enum State: Equatable {
        case running, done
        case failed(String)
    }

    let address: String
    let transfer: Transfer
    var state = State.running
    var id: UUID { transfer.id }

    init(_ things: Things, to address: String) {
        self.address = address
        transfer = Transfer(name: things.label, up: true)
    }

    func run(_ things: Things, to device: Device) async {
        let watching = Task { await transfer.watch() }
        defer { watching.cancel() }
        do {
            let door = try await Door.open(target: device.target(stage: false, password: nil, key: nil))
            defer { Task { await door.close() } }
            switch things {
            case .text(let text):
                try await door.giveText(text: text)
            case .files(let urls):
                let opened = urls.filter { $0.startAccessingSecurityScopedResource() }
                defer { opened.forEach { $0.stopAccessingSecurityScopedResource() } }
                try await door.giveFiles(paths: urls.map { $0.path(percentEncoded: false) }, load: transfer.load)
            }
            state = .done
        } catch {
            state = .failed(words(error))
        }
    }
}

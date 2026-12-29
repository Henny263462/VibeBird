import PhotosUI
import SwiftUI

struct Snapshot: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .item) { received in
            let place = URL.temporaryDirectory.appending(path: "Geladen/\(UUID().uuidString)")
            let file = place.appending(path: received.file.lastPathComponent)
            try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: received.file, to: file)
            return Snapshot(url: file)
        }
    }
}

func files(of picked: [PhotosPickerItem]) async -> [URL] {
    var urls: [URL] = []
    for photo in picked {
        if let file = try? await photo.loadTransferable(type: Snapshot.self) { urls.append(file.url) }
    }
    return urls
}

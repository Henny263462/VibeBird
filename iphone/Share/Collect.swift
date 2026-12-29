import Foundation
import UniformTypeIdentifiers

enum Collect {
    static func things(from items: [NSExtensionItem]) async -> Things? {
        var (files, links, texts): ([URL], [String], [String]) = ([], [], [])
        for provider in items.flatMap({ $0.attachments ?? [] }) {
            switch await open(provider) {
            case .files(let urls): files += urls
            case .text(let text) where isLink(text): links.append(text)
            case .text(let text): texts.append(text)
            case nil: break
            }
        }
        if !files.isEmpty { return .files(files) }
        texts.removeAll { text in links.contains { text.contains($0) } }
        let all = (links + texts).filter { !$0.isEmpty }
        return all.isEmpty ? nil : .text(all.joined(separator: "\n"))
    }

    private static func open(_ provider: NSItemProvider) async -> Things? {
        let kinds = provider.registeredTypeIdentifiers.compactMap { UTType($0) }
        let isFile = kinds.contains { $0.conforms(to: .fileURL) }
        for wanted in isFile ? [] : [UTType.url, .plainText] {
            guard let kind = kinds.first(where: { $0.conforms(to: wanted) }),
                  let found = try? await provider.loadItem(forTypeIdentifier: kind.identifier) else { continue }
            switch found {
            case let url as URL where url.isFileURL: return copy(url).map { .files([$0]) }
            case let url as URL: return .text(url.absoluteString)
            case let text as String: return .text(text)
            case let data as Data where provider.suggestedName == nil: return String(data: data, encoding: .utf8).map { .text($0) }
            default: break
            }
        }
        if let solid = kinds.first(where: { $0.conforms(to: .data) && !$0.conforms(to: .url) }), let file = await file(solid, from: provider) {
            return .files([file])
        }
        let place = isFile ? try? await provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier) as? URL : nil
        return place.flatMap(copy).map { .files([$0]) }
    }

    private static func file(_ kind: UTType, from provider: NSItemProvider) async -> URL? {
        await withCheckedContinuation { ready in
            _ = provider.loadFileRepresentation(forTypeIdentifier: kind.identifier) { url, _ in ready.resume(returning: url.flatMap(copy)) }
        }
    }

    private static func copy(_ url: URL) -> URL? {
        let opened = url.startAccessingSecurityScopedResource()
        defer { if opened { url.stopAccessingSecurityScopedResource() } }
        let place = URL.temporaryDirectory.appending(path: "Teilen/\(UUID().uuidString)")
        let file = place.appending(path: url.lastPathComponent)
        do {
            try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: url, to: file)
            return file
        } catch {
            return nil
        }
    }

    static func sweep() {
        try? FileManager.default.removeItem(at: URL.temporaryDirectory.appending(path: "Teilen"))
    }
}

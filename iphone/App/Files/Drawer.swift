import Foundation

@MainActor @Observable
final class Drawer {
    let address: String
    let gate: Gate
    var home = ""
    var spots: [Spot] = []
    var folders: [String: [Item]] = [:]
    var problem: String?
    var loads: [Transfer] = []
    @ObservationIgnored private weak var hub: Hub?
    @ObservationIgnored private var files: Files?

    init(address: String, hub: Hub) {
        self.address = address
        self.hub = hub
        gate = Gate(address: address, hub: hub)
    }

    var isWindows: Bool { home.dropFirst(2).first == ":" }

    func open() {
        if let door = gate.door, !door.isClosed(), files != nil, gate.state == .open { return }
        gate.pass { [weak self] door in
            guard let self else { return }
            let files = try await door.files()
            home = try await files.start()
            self.files = files
            Task { self.spots = await files.spots() }
        }
    }

    func path(_ folder: String) -> String { folder.isEmpty ? home : folder }

    func load(_ folder: String) async {
        let place = path(folder)
        do {
            folders[place] = try await use { try await $0.list(folder: place) }
        } catch {
            if gate.door?.isClosed() ?? true { open() } else { problem = words(error) }
        }
    }

    private func use<T>(_ work: (Files) async throws -> T) async throws -> T {
        guard let files else { throw Trouble.Failed(reason: "Die Verbindung ist zu.") }
        return try await work(files)
    }

    func change(_ folder: String, _ work: @escaping (Files) async throws -> Void) {
        Task {
            do { try await use(work) } catch { problem = words(error) }
            await load(folder)
        }
    }

    func crumbs(_ folder: String) -> [Spot] {
        var crumbs: [Spot] = []
        var place: String? = path(folder)
        while let now = place, crumbs.count < 40 {
            let name = now.split(separator: "/").last.map(String.init) ?? (isWindows ? "Laufwerke" : "/")
            crumbs.insert(Spot(name: name, path: now), at: 0)
            place = now == "/" ? nil : files?.parent(folder: now)
        }
        return crumbs
    }

    func shown(_ folder: String, sort: Sort, falling: Bool, hidden: Bool, search: String) -> [Item] {
        let all = (folders[path(folder)] ?? []).filter {
            (hidden || !$0.hidden) && (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search))
        }
        return all.sorted { left, right in
            if left.folder != right.folder { return left.folder }
            let (first, second) = falling ? (right, left) : (left, right)
            switch sort {
            case .changed where first.changed != second.changed: return (first.changed ?? 0) < (second.changed ?? 0)
            case .size where first.size != second.size: return first.size < second.size
            default: return first.name.localizedStandardCompare(second.name) == .orderedAscending
            }
        }
    }

    func fetch(_ item: Item) async -> URL? {
        let place = URL.temporaryDirectory.appending(path: "Geladen/\(UUID().uuidString)")
        let local = place.appending(path: item.name.replacingOccurrences(of: "/", with: "_"))
        let done = await move(item.name, up: false) { files, load in
            try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
            try await files.download(path: item.path, local: local.path(percentEncoded: false), load: load)
        }
        return done ? local : nil
    }

    func send(_ urls: [URL], to folder: String) async {
        for url in urls {
            let opened = url.startAccessingSecurityScopedResource()
            defer { if opened { url.stopAccessingSecurityScopedResource() } }
            let place = await free(url.lastPathComponent, in: path(folder))
            _ = await move(url.lastPathComponent, up: true) { files, load in
                try await files.upload(local: url.path(percentEncoded: false), path: place, load: load)
            }
        }
        await load(folder)
    }

    private func free(_ name: String, in folder: String) async -> String {
        guard let files else { return name }
        let (stem, end) = ((name as NSString).deletingPathExtension, (name as NSString).pathExtension)
        for number in 1..<100 {
            let next = number == 1 ? name : "\(stem) \(number)" + (end.isEmpty ? "" : ".\(end)")
            let place = files.join(folder: folder, name: next)
            if await !files.exists(path: place) { return place }
        }
        return files.join(folder: folder, name: "\(UUID().uuidString) \(name)")
    }

    private func move(_ name: String, up: Bool, _ work: @escaping (Files, Load) async throws -> Void) async -> Bool {
        let transfer = Transfer(name: name, up: up)
        loads.append(transfer)
        let watching = Task { await transfer.watch() }
        defer {
            watching.cancel()
            loads.removeAll { $0.id == transfer.id }
        }
        do {
            try await use { try await work($0, transfer.load) }
            return true
        } catch {
            if !transfer.isCancelled { problem = words(error) }
            return false
        }
    }

    static func sweep() {
        try? FileManager.default.removeItem(at: URL.temporaryDirectory.appending(path: "Geladen"))
    }
}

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
            words = total == 0 ? "Wird vorbereitet …" : "\(size(done)) von \(size(total))"
            try? await Task.sleep(for: .milliseconds(150))
        }
    }
}

func size(_ bytes: UInt64) -> String {
    Int64(clamping: bytes).formatted(.byteCount(style: .file).locale(Locale(identifier: "de")))
}

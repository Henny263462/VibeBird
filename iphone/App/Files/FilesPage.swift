import PhotosUI
import QuickLook
import SwiftUI

struct FilesPage: View {
    let drawer: Drawer
    let folder: String
    @Environment(Hub.self) private var hub
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""
    @State private var preview: URL?
    @State private var sharing: Parcel?
    @State private var renaming: Item?
    @State private var removing: Item?
    @State private var making = false
    @State private var picking = false
    @State private var photographing = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var name = ""

    private var place: String { drawer.path(folder) }
    private var items: [Item] {
        drawer.shown(folder, sort: hub.saved.sort, falling: hub.saved.falling, hidden: hub.saved.hiddenFiles, search: search)
    }

    var body: some View {
        Group {
            if drawer.gate.state == .open {
                list
            } else {
                GateView(gate: drawer.gate, text: say("Die Dateien werden geholt …")) { dismiss() }
            }
        }
        .navigationTitle(drawer.crumbs(folder).last?.name ?? say("Dateien"))
        .toolbarTitleDisplayMode(.inline)
        .toolbar { if drawer.gate.state == .open { tools } }
        .onAppear { drawer.open() }
        .task(id: drawer.gate.state == .open) { if drawer.gate.state == .open { await drawer.load(folder) } }
        .quickLookPreview($preview)
        .sheet(item: $sharing) { ShareSheet(url: $0.url).presentationDetents([.medium, .large]) }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.item], allowsMultipleSelection: true) { picked in
            if case .success(let urls) = picked { Task { await drawer.send(urls, to: folder) } }
        }
        .photosPicker(isPresented: $photographing, selection: $photos, preferredItemEncoding: .current)
        .onChange(of: photos) { _, now in if !now.isEmpty { take(now) } }
        .modifier(Questions(drawer: drawer, folder: folder, renaming: $renaming, removing: $removing, making: $making, name: $name))
        .safeAreaInset(edge: .bottom) { ForEach(drawer.loads) { TransferBar(transfer: $0) } }
    }

    private var list: some View {
        List {
            Crumbs(drawer: drawer, folder: folder).listRowSeparator(.hidden).listRowInsets(.init(top: 4, leading: 0, bottom: 8, trailing: 0))
            ForEach(items, id: \.path) { item in
                FileRow(item: item) { open(item) }
                    .contextMenu { actions(item) }
                    .swipeActions(allowsFullSwipe: false) {
                        Button(say("Löschen"), systemImage: "trash", role: .destructive) { removing = item }
                        Button(say("Umbenennen"), systemImage: "pencil") { rename(item) }
                    }
            }
        }
        .listStyle(.plain)
        .searchable(text: $search, prompt: say("In diesem Ordner"))
        .refreshable { await drawer.load(folder) }
        .overlay {
            if drawer.folders[place] == nil {
                ProgressView()
            } else if items.isEmpty {
                ContentUnavailableView(search.isEmpty ? say("Leerer Ordner") : say("Nichts gefunden"), systemImage: "folder")
            }
        }
    }

    @ToolbarContentBuilder private var tools: some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            Menu(say("Neu"), systemImage: "plus") {
                Button(say("Neuer Ordner"), systemImage: "folder.badge.plus") {
                    name = ""
                    making = true
                }
                Button(say("Dateien senden"), systemImage: "arrow.up.doc") { picking = true }
                Button(say("Fotos senden"), systemImage: "photo") { photographing = true }
            }
            Menu(say("Ansicht"), systemImage: "ellipsis") {
                Picker(say("Sortieren"), selection: Bindable(hub).saved.sort) { ForEach(Sort.allCases) { Text($0.label).tag($0) } }
                Toggle(say("Absteigend"), isOn: Bindable(hub).saved.falling)
                Toggle(say("Versteckte zeigen"), isOn: Bindable(hub).saved.hiddenFiles)
                Section(say("Orte")) {
                    ForEach(drawer.spots, id: \.path) { spot in Button(spot.name) { hub.go(to: spot.path, in: drawer) } }
                }
            }
        }
    }

    @ViewBuilder private func actions(_ item: Item) -> some View {
        if !item.folder {
            Button(say("Ansehen"), systemImage: "eye") { open(item) }
        }
        Button(say("Teilen oder sichern"), systemImage: "square.and.arrow.up") {
            Task { if let url = await drawer.fetch(item) { sharing = Parcel(url: url) } }
        }
        Button(say("Umbenennen"), systemImage: "pencil") { rename(item) }
        Button(say("Pfad kopieren"), systemImage: "doc.on.doc") { UIPasteboard.general.string = item.path }
        Divider()
        Button(say("Löschen"), systemImage: "trash", role: .destructive) { removing = item }
    }

    private func open(_ item: Item) {
        if item.folder { return hub.openFiles(drawer.address, folder: item.path) }
        Task { preview = await drawer.fetch(item) }
    }

    private func rename(_ item: Item) {
        name = item.name
        renaming = item
    }

    private func take(_ picked: [PhotosPickerItem]) {
        photos = []
        Task {
            var urls: [URL] = []
            for photo in picked {
                if let file = try? await photo.loadTransferable(type: Snapshot.self) { urls.append(file.url) }
            }
            await drawer.send(urls, to: folder)
            for url in urls { try? FileManager.default.removeItem(at: url) }
        }
    }
}

extension Hub {
    func go(to folder: String, in drawer: Drawer) {
        let place = path.lastIndex { route in
            if case .files(drawer.address, let known) = route { return drawer.path(known) == folder }
            return false
        }
        if let place { path.removeSubrange((place + 1)...) } else { openFiles(drawer.address, folder: folder) }
    }
}

struct Parcel: Identifiable {
    let url: URL
    var id: URL { url }
}

struct Snapshot: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .item) { received in
            let place = URL.temporaryDirectory.appending(path: received.file.lastPathComponent)
            try? FileManager.default.removeItem(at: place)
            try FileManager.default.copyItem(at: received.file, to: place)
            return Snapshot(url: place)
        }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let url: URL

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

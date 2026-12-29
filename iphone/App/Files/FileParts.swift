import SwiftUI

struct FileRow: View {
    let item: Item
    let open: () -> Void

    private var about: String {
        let time = item.changed.map { Date(timeIntervalSince1970: $0) }.map(short)
        return [item.folder ? nil : size(item.size), time].compactMap(\.self).joined(separator: " · ")
    }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 14) {
                Image(systemName: look.0).font(.title3).foregroundStyle(look.1).frame(width: 28)
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.name).lineLimit(1).truncationMode(.middle)
                    if !about.isEmpty { Text(about).font(.footnote).foregroundStyle(.secondary) }
                }
                Spacer(minLength: 0)
                if item.folder { Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary) }
            }
            .opacity(item.hidden ? 0.55 : 1)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .padding(.vertical, 3)
    }

    private var look: (String, Color) {
        if item.folder { return (item.name.hasSuffix(":") ? "internaldrive" : "folder.fill", item.name.hasSuffix(":") ? .secondary : .accentColor) }
        switch item.name.split(separator: ".").last?.lowercased() ?? "" {
        case "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "heic", "psd": return ("photo", .purple)
        case "mp4", "mkv", "mov", "avi", "webm": return ("film", .pink)
        case "mp3", "wav", "flac", "ogg", "m4a": return ("music.note", .teal)
        case "zip", "rar", "7z", "gz", "xz", "tar", "iso": return ("archivebox", .brown)
        case "rs", "py", "js", "ts", "c", "cpp", "h", "cs", "java", "go", "sh", "ps1", "html", "css", "json", "toml", "yml", "yaml", "xml":
            return ("chevron.left.forwardslash.chevron.right", .blue)
        case "exe", "msi", "bat", "deb", "appimage": return ("app.dashed", .secondary)
        case "pdf": return ("doc.richtext", .red)
        default: return ("doc", .secondary)
        }
    }

    private func short(_ date: Date) -> String {
        if Calendar.current.isDateInToday(date) { return say("Heute {}", date.formatted(.dateTime.hour().minute())) }
        return date.formatted(.dateTime.day(.twoDigits).month(.twoDigits).year())
    }
}

struct Crumbs: View {
    let drawer: Drawer
    let folder: String
    @Environment(Hub.self) private var hub

    var body: some View {
        let crumbs = drawer.crumbs(folder)
        ScrollViewReader { reader in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 2) {
                    ForEach(Array(crumbs.enumerated()), id: \.offset) { index, crumb in
                        if index > 0 { Image(systemName: "chevron.compact.right").foregroundStyle(.tertiary) }
                        Button(crumb.name) { hub.go(to: crumb.path, in: drawer) }
                            .buttonStyle(.plain)
                            .foregroundStyle(index == crumbs.count - 1 ? AnyShapeStyle(.primary) : AnyShapeStyle(.secondary))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 8)
                            .allowsHitTesting(index < crumbs.count - 1)
                            .id(index)
                    }
                }
                .font(.subheadline)
                .padding(.horizontal, 14)
            }
            .defaultScrollAnchor(.trailing, for: .initialOffset)
            .task(id: crumbs.count) {
                try? await Task.sleep(for: .milliseconds(60))
                reader.scrollTo(crumbs.count - 1, anchor: .trailing)
            }
        }
    }
}

struct TransferBar: View {
    let transfer: Transfer

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: transfer.up ? "arrow.up.circle" : "arrow.down.circle").font(.title3).foregroundStyle(.tint)
            VStack(alignment: .leading, spacing: 5) {
                HStack {
                    Text(transfer.name).lineLimit(1).truncationMode(.middle)
                    Spacer()
                    Text(transfer.words).foregroundStyle(.secondary).monospacedDigit()
                }
                .font(.footnote)
                ProgressView(value: transfer.part)
            }
            Button(say("Abbrechen"), systemImage: "xmark") { transfer.cancel() }.labelStyle(.iconOnly).buttonStyle(.plain)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 13)
        .glassEffect()
        .padding(.horizontal, 12)
        .padding(.bottom, 6)
    }
}

struct Questions: ViewModifier {
    let drawer: Drawer
    let folder: String
    @Binding var renaming: Item?
    @Binding var removing: Item?
    @Binding var making: Bool
    @Binding var name: String
    @Environment(Hub.self) private var hub

    private var isTop: Bool { hub.path.last == .files(drawer.address, folder) }

    func body(content: Content) -> some View {
        content
            .alert(say("Neuer Ordner"), isPresented: $making) {
                TextField(say("Name"), text: $name)
                Button(say("Abbrechen"), role: .cancel) {}
                Button(say("Anlegen")) {
                    let (name, place) = (name, drawer.path(folder))
                    drawer.change(folder) { files in try await files.makeFolder(path: files.join(folder: place, name: name)) }
                }
            }
            .alert(say("Umbenennen"), isPresented: isOn($renaming), presenting: renaming) { item in
                TextField(say("Name"), text: $name)
                Button(say("Abbrechen"), role: .cancel) {}
                Button(say("Sichern")) {
                    let (name, place) = (name, drawer.path(folder))
                    drawer.change(folder) { files in try await files.rename(from: item.path, to: files.join(folder: place, name: name)) }
                }
            }
            .confirmationDialog(say("Löschen?"), isPresented: isOn($removing), titleVisibility: .visible, presenting: removing) { item in
                Button(say("„{}“ löschen", item.name), role: .destructive) {
                    drawer.change(folder) { try await $0.remove(path: item.path, folder: item.folder) }
                }
            } message: { item in
                Text(item.folder ? say("Das geht nur bei leeren Ordnern und lässt sich nicht rückgängig machen.") : say("Das lässt sich nicht rückgängig machen."))
            }
            .alert(say("Das ging nicht"), isPresented: Binding(get: { isTop && drawer.problem != nil }, set: { if !$0, isTop { drawer.problem = nil } })) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(drawer.problem ?? "")
            }
    }

    private func isOn<T>(_ value: Binding<T?>) -> Binding<Bool> {
        Binding(get: { value.wrappedValue != nil }, set: { if !$0 { value.wrappedValue = nil } })
    }
}

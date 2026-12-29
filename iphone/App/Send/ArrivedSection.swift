import QuickLook
import QuickLookThumbnailing
import SwiftUI

struct ArrivedSection: View {
    @Environment(Hub.self) private var hub
    @State private var preview: URL?
    @State private var files: [URL] = []
    @State private var copied: String?

    var body: some View {
        let arrived = hub.saved.arrived.filter(\.isThere)
        let inbox = hub.inbox
        if !arrived.isEmpty || !inbox.waiting.isEmpty || !inbox.loads.isEmpty {
            Section(say("Angekommen")) {
                ForEach(inbox.loads) { load in loading(load) }
                ForEach(inbox.waiting) { one in waiting(one) }
                ForEach(arrived) { one in row(one) }
            }
            .quickLookPreview($preview, in: files)
            .sensoryFeedback(.success, trigger: hub.saved.arrived.first?.id)
        }
    }

    private func loading(_ load: Transfer) -> some View {
        HStack(spacing: 14) {
            Image(systemName: "arrow.down.circle").font(.title3).foregroundStyle(.tint).frame(width: 34)
            VStack(alignment: .leading, spacing: 5) {
                Text(load.name).lineLimit(1).truncationMode(.middle)
                ProgressView(value: load.part)
                Text(load.words).font(.footnote).foregroundStyle(.secondary).monospacedDigit()
            }
            Button(say("Abbrechen"), systemImage: "xmark") { load.cancel() }.labelStyle(.iconOnly).buttonStyle(.plain)
        }
    }

    private func waiting(_ one: Waiting) -> some View {
        HStack(spacing: 14) {
            Image(systemName: "tray.and.arrow.down").font(.title3).foregroundStyle(.secondary).frame(width: 34)
            words(one.letter.label, "\(one.device.title) · \(size(one.letter.size))")
            Button(say("Laden")) { hub.inbox.want(one) }.buttonStyle(.glass)
        }
    }

    private func row(_ one: Arrival) -> some View {
        HStack(spacing: 14) {
            Button { open(one) } label: {
                HStack(spacing: 14) {
                    Face(arrival: one).frame(width: 34, height: 34)
                    words(one.label, "\(one.from) · \(ago(one.date))")
                }
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            if let text = one.text {
                Button(say("Kopieren"), systemImage: copied == one.id ? "checkmark" : "doc.on.doc") { copy(text, one.id) }
                    .contentTransition(.symbolEffect(.replace))
                    .modifier(Round())
            } else {
                ShareLink(items: one.files) { Label(say("Teilen oder sichern"), systemImage: "square.and.arrow.up") }.modifier(Round())
            }
        }
        .padding(.vertical, 3)
        .swipeActions {
            Button(say("Ausblenden"), systemImage: "eye.slash") { hub.saved.arrived.removeAll { $0.id == one.id } }
        }
    }

    private func words(_ title: String, _ about: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).lineLimit(1).truncationMode(.middle)
            Text(about).font(.footnote).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func open(_ one: Arrival) {
        if let text = one.text {
            guard isLink(text), let link = URL(string: text.trimmingCharacters(in: .whitespacesAndNewlines)) else { return copy(text, one.id) }
            return UIApplication.shared.open(link)
        }
        files = one.files
        guard let first = files.first else { return }
        guard first.hasDirectoryPath || isFolder(first) else { return preview = first }
        if let place = URL(string: "shareddocuments://" + first.path(percentEncoded: true)) { UIApplication.shared.open(place) }
    }

    private func copy(_ text: String, _ id: String) {
        UIPasteboard.general.string = text
        withAnimation { copied = id }
        Task {
            try? await Task.sleep(for: .seconds(2))
            withAnimation { if copied == id { copied = nil } }
        }
    }
}

private func isFolder(_ url: URL) -> Bool {
    (try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory ?? false
}

private struct Round: ViewModifier {
    func body(content: Content) -> some View {
        content.labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle)
    }
}

private struct Face: View {
    let arrival: Arrival
    @State private var picture: UIImage?
    @Environment(\.displayScale) private var scale

    var body: some View {
        Group {
            if let picture {
                Image(uiImage: picture).resizable().scaledToFill().clipShape(.rect(cornerRadius: 7))
            } else {
                Image(systemName: mark.0).font(.title3).foregroundStyle(mark.1)
            }
        }
        .task { await load() }
        .accessibilityHidden(true)
    }

    private var mark: (String, Color) {
        if let text = arrival.text { return Things.text(text).mark }
        guard let first = arrival.files.first else { return ("doc", .secondary) }
        return arrival.names.count == 1 && isFolder(first) ? ("folder.fill", .accentColor) : Things.files(arrival.files).mark
    }

    private func load() async {
        guard let first = arrival.files.first, ["photo", "film"].contains(fileMark(first.lastPathComponent).0) else { return }
        let wish = QLThumbnailGenerator.Request(fileAt: first, size: CGSize(width: 34, height: 34), scale: scale, representationTypes: .thumbnail)
        picture = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: wish).uiImage
    }
}

extension Arrival {
    var label: String {
        if let text { return Things.text(text).label }
        return names.count == 1 ? names[0] : say("{} Dateien", names.count)
    }
}

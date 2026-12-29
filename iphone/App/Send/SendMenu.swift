import PhotosUI
import SwiftUI

struct SendMenu<Face: View>: View {
    let address: String
    @ViewBuilder let face: Face
    @Environment(Hub.self) private var hub
    @State private var picking = false
    @State private var photographing = false
    @State private var empty = false
    @State private var photos: [PhotosPickerItem] = []

    var body: some View {
        Menu {
            Button(say("Fotos"), systemImage: "photo.on.rectangle") { photographing = true }
            Button(say("Dateien"), systemImage: "folder") { picking = true }
            Button(say("Zwischenablage"), systemImage: "doc.on.clipboard") { Task { await paste() } }
        } label: {
            face
        }
        .menuOrder(.fixed)
        .accessibilityLabel(say("Senden"))
        .fileImporter(isPresented: $picking, allowedContentTypes: [.item], allowsMultipleSelection: true) { picked in
            if case .success(let urls) = picked, !urls.isEmpty { hub.send(.files(urls), to: address) }
        }
        .photosPicker(isPresented: $photographing, selection: $photos, preferredItemEncoding: .current)
        .onChange(of: photos) { _, now in if !now.isEmpty { take(now) } }
        .alert(say("In der Zwischenablage ist nichts zum Senden."), isPresented: $empty) { Button("OK", role: .cancel) {} }
    }

    private func take(_ picked: [PhotosPickerItem]) {
        photos = []
        Task {
            let urls = await files(of: picked)
            if !urls.isEmpty { hub.send(.files(urls), to: address) }
        }
    }

    private func paste() async {
        let (text, data) = await Task.detached {
            let text = UIPasteboard.general.string ?? ""
            return (text, text.isEmpty ? UIPasteboard.general.image?.pngData() : nil)
        }.value
        if !text.isEmpty { return hub.send(.text(text), to: address) }
        guard let data else { return empty = true }
        let stamp = Date.now.formatted(.verbatim(
            "\(year: .defaultDigits)-\(month: .twoDigits)-\(day: .twoDigits) \(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)).\(minute: .twoDigits)",
            timeZone: .current, calendar: .current
        ))
        let place = URL.temporaryDirectory.appending(path: "Geladen/\(UUID().uuidString)")
        let file = place.appending(path: "\(stamp).png")
        try? FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
        try? data.write(to: file)
        hub.send(.files([file]), to: address)
    }
}

struct SendingBar: View {
    let sending: Sending
    @Environment(Hub.self) private var hub

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: symbol).font(.title3).foregroundStyle(color).contentTransition(.symbolEffect(.replace))
            VStack(alignment: .leading, spacing: 5) {
                Text(sending.transfer.name).lineLimit(1).truncationMode(.middle)
                switch sending.state {
                case .running:
                    ProgressView(value: sending.transfer.part)
                    Text(sending.transfer.words).foregroundStyle(.secondary).monospacedDigit()
                case .done:
                    Text(say("Gesendet")).foregroundStyle(.secondary)
                case .failed(let reason):
                    Text(reason).foregroundStyle(.secondary)
                }
            }
            .font(.footnote)
            Spacer(minLength: 0)
            Button(sending.state == .running ? say("Abbrechen") : say("Schließen"), systemImage: "xmark") { hub.drop(sending) }
                .labelStyle(.iconOnly)
                .buttonStyle(.plain)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 13)
        .glassEffect(in: .rect(cornerRadius: 24))
        .padding(.horizontal, 12)
        .padding(.bottom, 6)
    }

    private var symbol: String {
        switch sending.state {
        case .running: "paperplane"
        case .done: "checkmark.circle.fill"
        case .failed: "exclamationmark.circle"
        }
    }

    private var color: Color {
        switch sending.state {
        case .running: .accentColor
        case .done: .green
        case .failed: .red
        }
    }
}

extension Hub {
    func send(_ things: Things, to address: String) {
        guard let device = device(address) else { return }
        let sending = Sending(things, to: address)
        sendings.removeAll { $0.address == address && $0.state != .running }
        sendings.append(sending)
        Task {
            await sending.run(things, to: device)
            guard sending.state == .done else { return }
            try? await Task.sleep(for: .seconds(4))
            drop(sending)
        }
    }

    func drop(_ sending: Sending) {
        if sending.state == .running { sending.transfer.cancel() }
        withAnimation { sendings.removeAll { $0.id == sending.id } }
    }
}

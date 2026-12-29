import SwiftUI

struct ShareView: View {
    let items: [NSExtensionItem]
    @State var devices: [Device]
    let leave: () -> Void
    @State private var things: Things?
    @State private var isReady = false
    @State private var isAsked = false
    @State private var online: Set<String> = []
    @State private var sending: Sending?

    var body: some View {
        NavigationStack {
            List {
                head.listRowSeparator(.hidden)
                if devices.isEmpty {
                    note(say("Öffne einmal VibeBird, damit deine Geräte hier erscheinen."))
                } else if things != nil || !isReady {
                    Section(say("An welches Gerät?")) { ForEach(sorted) { row($0) } }
                    if isAsked, online.isEmpty { note(say("Gerade antwortet keins deiner Geräte. Ist NetBird verbunden?")) }
                }
            }
            .listStyle(.plain)
            .navigationTitle(say("Senden"))
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(say("Abbrechen"), systemImage: "xmark") {
                        sending?.transfer.cancel()
                        leave()
                    }
                }
            }
        }
        .tint(Color(hex: 0xD9501C))
        .sensoryFeedback(.success, trigger: sending?.state == .done) { _, done in done }
        .task {
            things = await Collect.things(from: items)
            isReady = true
        }
        .task { await look() }
    }

    private var sorted: [Device] {
        devices.sorted { left, right in
            let (first, second) = (online.contains(left.id), online.contains(right.id))
            return first == second ? left.title.localizedStandardCompare(right.title) == .orderedAscending : first
        }
    }

    @ViewBuilder private var head: some View {
        if let things {
            HStack(spacing: 14) {
                Image(systemName: things.mark.0).font(.title2).foregroundStyle(things.mark.1).frame(width: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(things.label).lineLimit(2).truncationMode(.middle)
                    if things.bytes > 0 { Text(size(things.bytes)).font(.footnote).foregroundStyle(.secondary) }
                }
            }
            .padding(.vertical, 6)
        } else if isReady {
            note(say("Das lässt sich nicht senden."))
        } else {
            HStack(spacing: 14) {
                ProgressView().frame(width: 30)
                Text(say("Wird vorbereitet …")).foregroundStyle(.secondary)
            }
            .padding(.vertical, 6)
        }
    }

    private func note(_ text: String) -> some View {
        Text(text).font(.callout).foregroundStyle(.secondary).listRowSeparator(.hidden)
    }

    private func row(_ device: Device) -> some View {
        let isOnline = online.contains(device.id)
        let own = sending?.address == device.address ? sending : nil
        return Button { send(to: device) } label: {
            HStack(spacing: 14) {
                SystemMark(device: device).opacity(isOnline ? 1 : 0.4)
                VStack(alignment: .leading, spacing: 2) {
                    Text(device.title).foregroundStyle(isOnline ? .primary : .secondary)
                    Text(about(device, own)).font(.footnote).foregroundStyle(.secondary).monospacedDigit()
                    if own?.state == .running { ProgressView(value: own?.transfer.part ?? 0).padding(.top, 3) }
                }
                Spacer(minLength: 8)
                switch own?.state {
                case .done: Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                case .failed: Image(systemName: "arrow.clockwise").foregroundStyle(.tint)
                case .running: EmptyView()
                case nil: if isOnline { Image(systemName: "paperplane").foregroundStyle(.tint) }
                }
            }
            .padding(.vertical, 5)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .disabled(!isOnline || things == nil || sending?.state == .running || sending?.state == .done)
    }

    private func about(_ device: Device, _ own: Sending?) -> String {
        switch own?.state {
        case .running: own?.transfer.words ?? ""
        case .done: say("Gesendet")
        case .failed(let reason): reason
        case nil: online.contains(device.id) ? device.systemName : isAsked ? say("Offline") : say("Wird gesucht …")
        }
    }

    private func look() async {
        await withTaskGroup(of: (String, Bool).self) { group in
            for device in devices {
                let address = device.address
                group.addTask { (address, ((try? await VibeBirdShare.look(address: address))?.kind ?? .silent) != .silent) }
            }
            for await (address, there) in group where there { withAnimation { _ = online.insert(address) } }
        }
        isAsked = true
    }

    private func send(to device: Device) {
        guard let things else { return }
        let sending = Sending(things, to: device.address)
        self.sending = sending
        Task {
            await sending.run(things, to: device)
            guard sending.state == .done else { return }
            try? await Task.sleep(for: .seconds(1.1))
            leave()
        }
    }
}

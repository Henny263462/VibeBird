import SwiftUI

struct StartView: View {
    @Environment(Hub.self) private var hub
    @State private var search = ""
    @State private var adding = false
    @State private var settings = false

    private var found: [Device] {
        guard !search.isEmpty else { return hub.devices }
        return hub.devices.filter {
            [$0.title, $0.name, $0.address, $0.system].contains { $0.localizedCaseInsensitiveContains(search) }
        }
    }

    var body: some View {
        @Bindable var hub = hub
        NavigationStack(path: $hub.path) {
            Group {
                if hub.saved.devices.isEmpty { WelcomeView(adding: $adding) } else { list }
            }
            .navigationTitle(say("Start"))
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(say("Einstellungen"), systemImage: "gearshape") { settings = true }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(say("Gerät hinzufügen"), systemImage: "plus") { adding = true }
                }
            }
            .navigationDestination(for: Route.self) { route in
                switch route {
                case .device(let address): DeviceView(address: address)
                case .terminal(let address, let id): TerminalPage(address: address, id: id)
                case .files(let address, let folder): FilesPage(drawer: hub.drawer(address), folder: folder)
                }
            }
        }
        .sheet(isPresented: $adding) { AddView().presentationDetents([.medium, .large]) }
        .sheet(isPresented: $settings) { SettingsView() }
        .fullScreenCover(item: $hub.visit) { visit in ScreenPage(address: visit.address, hub: hub) }
        .task { await keep() }
    }

    private var list: some View {
        List {
            Section {
                Net()
            }
            .listRowSeparator(.hidden)
            ArrivedSection()
            if !hub.terminals.all.isEmpty { OpenTerminals() }
            Section {
                ForEach(found) { device in DeviceRow(device: device) }
            } header: {
                HStack {
                    Text(say("Geräte"))
                    Spacer()
                    Text(say("{} online", hub.online.count)).monospacedDigit().fontWeight(.regular)
                }
            } footer: {
                if let source = hub.saved.source.flatMap(hub.device), let listed = hub.listed {
                    Text(say("Liste von {}, {}", source.title, ago(listed).lowercased()))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .listRowSeparator(.hidden)
                }
            }
        }
        .listStyle(.plain)
        .searchable(text: $search, prompt: say("Name oder Adresse"))
        .refreshable { await hub.refresh() }
        .overlay {
            if found.isEmpty, !search.isEmpty { ContentUnavailableView.search(text: search) }
        }
    }

    private func keep() async {
        while !Task.isCancelled {
            if hub.isActive, hub.visit == nil { await hub.refresh() }
            try? await Task.sleep(for: .seconds(25))
        }
    }
}

struct Net: View {
    @Environment(Hub.self) private var hub
    @Environment(\.openURL) private var openURL

    var body: some View {
        HStack(spacing: 10) {
            Circle().fill(hub.ownAddress == nil ? AnyShapeStyle(.orange) : AnyShapeStyle(.green)).frame(width: 9, height: 9)
            if let address = hub.ownAddress {
                Text(say("NetBird verbunden"))
                Spacer()
                Text(address).font(.footnote.monospaced()).foregroundStyle(.secondary).textSelection(.enabled)
            } else {
                Text(say("NetBird ist aus"))
                Spacer()
                Button(say("Öffnen")) { openURL(URL(string: "netbird://")!) }.buttonStyle(.glass)
            }
        }
        .font(.callout)
        .accessibilityElement(children: .contain)
    }
}

struct OpenTerminals: View {
    @Environment(Hub.self) private var hub

    var body: some View {
        Section(say("Offene Konsolen")) {
            ForEach(hub.terminals.all) { session in
                NavigationLink(value: Route.terminal(session.address, session.id)) {
                    Label {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(hub.device(session.address)?.title ?? session.address)
                            Text(session.line).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
                        }
                    } icon: {
                        Image(systemName: "terminal").foregroundStyle(.tint)
                    }
                }
                .swipeActions {
                    Button(say("Beenden"), systemImage: "xmark", role: .destructive) { hub.terminals.close(session.id) }
                }
            }
        }
    }
}

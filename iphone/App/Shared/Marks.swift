import SwiftUI

struct SystemMark: View {
    let device: Device
    var size: CGFloat = 26
    @Environment(\.colorScheme) private var scheme

    private var asset: String? {
        switch device.logo {
        case .windows: "win"
        case .unknown: nil
        default: device.logo.rawValue
        }
    }

    private var symbol: String {
        let name = device.name.lowercased()
        if device.isPhone { return "iphone" }
        if name.contains("laptop") || name.contains("notebook") { return "laptopcomputer" }
        return device.art == .plain || name.contains("server") ? "server.rack" : "desktopcomputer"
    }

    private var color: Color {
        switch device.logo {
        case .windows: Color(hex: scheme == .dark ? 0x4CB0F5 : 0x0078D4)
        case .ubuntu: Color(hex: 0xE95420)
        case .debian: Color(hex: 0xD70A53)
        case .android: Color(hex: 0x4FAE5C)
        case .unknown: .secondary
        default: .primary
        }
    }

    var body: some View {
        Group {
            if let asset {
                Image(asset).resizable().scaledToFit()
            } else {
                Image(systemName: symbol).resizable().scaledToFit()
            }
        }
        .foregroundStyle(color)
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

extension Color {
    init(hex: UInt32) {
        self.init(
            .sRGB, red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255
        )
    }
}

struct Fact: View {
    let label: String
    let text: String
    var mono = false

    var body: some View {
        LabeledContent(label) {
            Text(text)
                .font(mono ? .callout.monospaced() : .callout)
                .textSelection(.enabled)
        }
    }
}

func ago(_ date: Date?) -> String {
    guard let date else { return "Noch nie gesehen" }
    if Date.now.timeIntervalSince(date) < 90 { return "Gerade eben" }
    return date.formatted(.relative(presentation: .named, unitsStyle: .wide).locale(Locale(identifier: "de")))
}

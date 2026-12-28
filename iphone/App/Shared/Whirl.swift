import SwiftUI

struct Whirl: View {
    var width: CGFloat = 152
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let side = 19
    private static let step = 0.055
    private static let dark: [Color] = [0x2A201D, 0x5C2816, 0xA83E17, 0xF0692F, 0xFFC9A8].map { Color(hex: $0) }
    private static let light: [Color] = [0xF3E3DB, 0xF5C4AD, 0xEF9468, 0xD9501C, 0x8F3410].map { Color(hex: $0) }

    var body: some View {
        TimelineView(.animation(minimumInterval: Self.step, paused: calm)) { time in
            Canvas { canvas, size in
                let turn = Int(time.date.timeIntervalSinceReferenceDate / Self.step) % 200
                let colors = scheme == .dark ? Self.dark : Self.light
                let cell = (size.width * canvas.environment.displayScale / CGFloat(Self.side)).rounded(.down) / canvas.environment.displayScale
                for row in 0..<Self.side {
                    for column in 0..<Self.side {
                        guard let level = Self.shade(column, row, turn) else { continue }
                        let place = CGRect(x: cell * CGFloat(column), y: cell * CGFloat(row), width: cell, height: cell)
                        canvas.fill(Path(place), with: .color(colors[level]))
                    }
                }
            }
        }
        .frame(width: width, height: width)
        .accessibilityHidden(true)
    }

    static func shade(_ column: Int, _ row: Int, _ step: Int) -> Int? {
        let middle = (Double(side) - 1) / 2
        let (x, y) = (Double(column) - middle, Double(row) - middle)
        let far = hypot(x, y)
        if far > middle + 0.35 { return nil }
        if far < 1.1 { return 3 + step / 4 % 2 }
        let turn = atan2(y, x) / (2 * .pi)
        let whole = 2 * turn + far * 0.13 - Double(step) * 0.04
        let place = whole - whole.rounded(.down)
        let level =
            switch place {
            case ..<0.1: 1
            case ..<0.22: 2
            case ..<0.4: 3
            case ..<0.5: 4
            default: 0
            }
        if level == 0, far > middle - 2.2 { return nil }
        let worn = (far > middle - 1.2 ? 1 : 0) + (far > middle - 0.2 ? 1 : 0)
        return max(0, level - worn)
    }
}

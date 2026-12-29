import UIKit

struct Theme {
    let name: String
    let back: UInt32
    let front: UInt32
    let cursor: UInt32
    let mark: UInt32
    let colors: [UInt32]

    static let dark = Theme(
        name: "VibeBird", back: 0x121416, front: 0xD7DDE1, cursor: 0xD9501C, mark: 0x6B3320,
        colors: [
            0x2B2F33, 0xFF7B72, 0x31C48D, 0xE3B341, 0x76A9FA, 0xC58AF9, 0x56D4DD, 0xD7DDE1,
            0x7C8994, 0xFFA198, 0x5FE0AE, 0xF2CC60, 0xA4C8FF, 0xDAB4FF, 0x8AE9F0, 0xFFFFFF
        ]
    )

    static let light = Theme(
        name: "VibeBird", back: 0xFCFCFC, front: 0x25292D, cursor: 0xD9501C, mark: 0xF7C9B5,
        colors: [
            0x25292D, 0xC81E1E, 0x057A55, 0x8A6100, 0x1A56DB, 0x7E3AF2, 0x0E7490, 0x6C6C6C,
            0x5C5C5C, 0xE02424, 0x046C4E, 0x723B13, 0x1E429F, 0x6C2BD9, 0x155E75, 0x25292D
        ]
    )

    static let more = [
        Theme(
            name: "Tokyo Night", back: 0x1A1B26, front: 0xC0CAF5, cursor: 0xC0CAF5, mark: 0x33467C,
            colors: [
                0x15161E, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xA9B1D6,
                0x565F89, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xC0CAF5
            ]
        ),
        Theme(
            name: "Catppuccin", back: 0x1E1E2E, front: 0xCDD6F4, cursor: 0xF5E0DC, mark: 0x4A4B63,
            colors: [
                0x45475A, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xBAC2DE,
                0x7F849C, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xA6ADC8
            ]
        ),
        Theme(
            name: "Dracula", back: 0x282A36, front: 0xF8F8F2, cursor: 0xF8F8F2, mark: 0x4D5169,
            colors: [
                0x21222C, 0xFF5555, 0x50FA7B, 0xF1FA8C, 0xBD93F9, 0xFF79C6, 0x8BE9FD, 0xF8F8F2,
                0x7282B4, 0xFF6E6E, 0x69FF94, 0xFFFFA5, 0xD6ACFF, 0xFF92DF, 0xA4FFFF, 0xFFFFFF
            ]
        ),
        Theme(
            name: "Gruvbox", back: 0x282828, front: 0xEBDBB2, cursor: 0xEBDBB2, mark: 0x5A524C,
            colors: [
                0x3C3836, 0xFB4934, 0xB8BB26, 0xFABD2F, 0x83A598, 0xD3869B, 0x8EC07C, 0xD5C4A1,
                0xA89984, 0xFB4934, 0xB8BB26, 0xFABD2F, 0x83A598, 0xD3869B, 0x8EC07C, 0xFBF1C7
            ]
        ),
        Theme(
            name: "Nord", back: 0x2E3440, front: 0xD8DEE9, cursor: 0xD8DEE9, mark: 0x4F5B70,
            colors: [
                0x3B4252, 0xD5737D, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x88C0D0, 0xE5E9F0,
                0x7B88A1, 0xD5737D, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x8FBCBB, 0xECEFF4
            ]
        ),
        Theme(
            name: "Matrix", back: 0x050A06, front: 0x7CF29A, cursor: 0x3DFF6E, mark: 0x14532D,
            colors: [
                0x12301B, 0xFF6B6B, 0x3DFF6E, 0xD4F06A, 0x4FD1C5, 0xA3E635, 0x5EEAD4, 0xB7F7C6,
                0x4B8A5D, 0xFF8F8F, 0x86FFA5, 0xE6FF8F, 0x81E6D9, 0xC4F56B, 0x99F6E4, 0xE8FFEE
            ]
        ),
        Theme(
            name: say("Solarized Hell"), back: 0xFDF6E3, front: 0x4C6068, cursor: 0xCB4B16, mark: 0xE2DBC3,
            colors: [
                0x073642, 0xDC322F, 0x687500, 0x946F00, 0x1F76B5, 0xC02F79, 0x1F7D76, 0x657B83,
                0x657B83, 0xCB4B16, 0x586E75, 0x657B83, 0x5F737A, 0x6C71C4, 0x4C6068, 0x002B36
            ]
        )
    ]

    static func all(dark isDark: Bool) -> [Theme] { [isDark ? dark : light] + more }

    static func chosen(_ index: Int, dark: Bool) -> Theme {
        let all = all(dark: dark)
        return all.indices.contains(index) ? all[index] : all[0]
    }

    var isDark: Bool {
        let parts = [back >> 16 & 0xFF, back >> 8 & 0xFF, back & 0xFF]
        return parts.reduce(0, +) < 384
    }
}

extension UIColor {
    convenience init(hex: UInt32) {
        self.init(
            red: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1
        )
    }
}

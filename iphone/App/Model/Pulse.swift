import Foundation

@MainActor @Observable
final class Pulse {
    static let keep: TimeInterval = 600

    private var milliseconds: [String: Double] = [:]
    @ObservationIgnored private(set) var seen: [String: Date] = [:]

    func beat(_ address: String, _ time: Double) {
        seen[address] = .now
        if milliseconds[address] != time { milliseconds[address] = time }
    }

    func words(_ address: String) -> String {
        let time = milliseconds[address] ?? 0
        return time < 1 ? "< 1 ms" : "\(Int(time.rounded())) ms"
    }
}

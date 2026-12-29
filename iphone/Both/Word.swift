import Foundation

struct Word: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }

    init(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
}

extension KeyedDecodingContainer where Key == Word {
    func filled<T: Decodable>(_ name: String, _ usual: T) -> T {
        (try? decodeIfPresent(T.self, forKey: Word(stringValue: name))) ?? usual
    }
}

extension Device {
    init(from decoder: Decoder) throws {
        let all = try decoder.container(keyedBy: Word.self)
        self.init(address: all.filled("address", ""), name: all.filled("name", ""))
        nick = all.filled("nick", nick)
        manual = all.filled("manual", manual)
        art = all.filled("art", art)
        stage = all.filled("stage", stage)
        system = all.filled("system", system)
        version = all.filled("version", version)
        milliseconds = all.filled("milliseconds", milliseconds)
        last = all.filled("last", last)
        user = all.filled("user", user)
        identity = all.filled("identity", identity)
        stageIdentity = all.filled("stageIdentity", stageIdentity)
        wires = all.filled("wires", wires)
    }
}

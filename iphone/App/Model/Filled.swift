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

extension Saved {
    init(from decoder: Decoder) throws {
        let all = try decoder.container(keyedBy: Word.self)
        self.init()
        devices = all.filled("devices", devices)
        source = all.filled("source", source)
        look = all.filled("look", look)
        locked = all.filled("locked", locked)
        usual = all.filled("usual", usual)
        plans = all.filled("plans", plans)
        pen = all.filled("pen", pen)
        hiddenFiles = all.filled("hiddenFiles", hiddenFiles)
        sort = all.filled("sort", sort)
        falling = all.filled("falling", falling)
    }
}

extension ScreenPlan {
    init(from decoder: Decoder) throws {
        let all = try decoder.container(keyedBy: Word.self)
        self.init()
        gaming = all.filled("gaming", gaming)
        frames = all.filled("frames", frames)
        megabits = all.filled("megabits", megabits)
        percent = all.filled("percent", percent)
        sound = all.filled("sound", sound)
        clipboard = all.filled("clipboard", clipboard)
        stats = all.filled("stats", stats)
        touch = all.filled("touch", touch)
        pace = all.filled("pace", pace)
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
    }
}

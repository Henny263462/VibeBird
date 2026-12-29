import Foundation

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
        arrived = all.filled("arrived", arrived)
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

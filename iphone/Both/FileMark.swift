import SwiftUI

func fileMark(_ name: String) -> (String, Color) {
    switch name.split(separator: ".").last?.lowercased() ?? "" {
    case "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "heic", "psd": return ("photo", .purple)
    case "mp4", "mkv", "mov", "avi", "webm": return ("film", .pink)
    case "mp3", "wav", "flac", "ogg", "m4a": return ("music.note", .teal)
    case "zip", "rar", "7z", "gz", "xz", "tar", "iso": return ("archivebox", .brown)
    case "rs", "py", "js", "ts", "c", "cpp", "h", "cs", "java", "go", "sh", "ps1", "html", "css", "json", "toml", "yml", "yaml", "xml":
        return ("chevron.left.forwardslash.chevron.right", .blue)
    case "exe", "msi", "bat", "deb", "appimage": return ("app.dashed", .secondary)
    case "pdf": return ("doc.richtext", .red)
    default: return ("doc", .secondary)
    }
}

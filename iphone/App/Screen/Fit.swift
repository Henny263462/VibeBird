import CoreGraphics

struct Fit: Equatable {
    var bounds = CGSize.zero
    var free = CGRect.zero
    var picture = CGSize(width: 1920, height: 1080)
    var zoom: CGFloat = 1
    var origin = CGPoint.zero

    static let most: CGFloat = 8

    var scale: CGFloat {
        guard picture.width > 0, picture.height > 0 else { return 1 }
        return min(bounds.width / picture.width, bounds.height / picture.height) * zoom
    }

    var size: CGSize { CGSize(width: picture.width * scale, height: picture.height * scale) }
    var frame: CGRect { CGRect(origin: origin, size: size) }

    mutating func settle() {
        origin.x = Fit.hold(origin.x, size.width, free.minX, free.maxX)
        origin.y = Fit.hold(origin.y, size.height, free.minY, free.maxY)
    }

    private static func hold(_ place: CGFloat, _ length: CGFloat, _ low: CGFloat, _ high: CGFloat) -> CGFloat {
        guard length > high - low else { return low + (high - low - length) / 2 }
        return min(low, max(high - length, place))
    }

    mutating func zoom(to wanted: CGFloat, around place: CGPoint) {
        let before = spot(at: place)
        zoom = min(Fit.most, max(1, wanted))
        origin = CGPoint(x: place.x - before.x * size.width, y: place.y - before.y * size.height)
        settle()
    }

    mutating func reveal(_ spot: CGPoint) {
        let place = point(at: spot)
        let margin = CGPoint(x: min(70, free.width / 3), y: min(70, free.height / 3))
        let inside = free.insetBy(dx: margin.x, dy: margin.y)
        origin.x += min(max(place.x, inside.minX), inside.maxX) - place.x
        origin.y += min(max(place.y, inside.minY), inside.maxY) - place.y
        settle()
    }

    func spot(at place: CGPoint) -> CGPoint {
        guard size.width > 0, size.height > 0 else { return .zero }
        return CGPoint(x: (place.x - origin.x) / size.width, y: (place.y - origin.y) / size.height)
    }

    func beside(_ spot: CGPoint, along way: CGVector) -> CGPoint {
        guard picture.width > 0, picture.height > 0 else { return spot }
        if abs(way.dx) > abs(way.dy) {
            return CGPoint(x: spot.x, y: spot.y + (spot.y < 0.5 ? 5 : -5) / picture.height)
        }
        return CGPoint(x: spot.x + (spot.x < 0.5 ? 5 : -5) / picture.width, y: spot.y)
    }

    func point(at spot: CGPoint) -> CGPoint {
        CGPoint(x: origin.x + spot.x * size.width, y: origin.y + spot.y * size.height)
    }
}

extension CGPoint {
    var bounded: CGPoint { CGPoint(x: min(1, max(0, x)), y: min(1, max(0, y))) }
    func far(from other: CGPoint) -> CGFloat { hypot(x - other.x, y - other.y) }
    static func - (left: CGPoint, right: CGPoint) -> CGVector { CGVector(dx: left.x - right.x, dy: left.y - right.y) }
}

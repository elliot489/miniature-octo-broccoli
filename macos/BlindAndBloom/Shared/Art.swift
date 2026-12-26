import SwiftUI
#if canImport(AppKit)
import AppKit
typealias PlatformImage = NSImage
#else
import UIKit
typealias PlatformImage = UIImage
#endif

/// Pre-rendered card art (Art/*.png), one copy per theme so the colours match the table.
/// Made from the SVG concepts by docs/card-art/render_app.py.
enum Art {
    private static var cache: [String: PlatformImage] = [:]

    static func image(_ name: String) -> PlatformImage? {
        if let i = cache[name] { return i }
        let url = Bundle.main.url(forResource: name, withExtension: "png")
            ?? Bundle.main.url(forResource: name, withExtension: "png", subdirectory: "Art")
        guard let url, let img = PlatformImage(contentsOfFile: url.path) else { return nil }
        cache[name] = img
        return img
    }

    static func joker(_ id: String, _ theme: Theme) -> PlatformImage? { image("jk-\(id)-\(theme.id.rawValue)") }
    static func icon(_ key: String, _ theme: Theme) -> PlatformImage? { image("ic-\(key)-\(theme.id.rawValue)") }
    static func pack(_ kind: String, _ size: String, _ theme: Theme) -> PlatformImage? { image("pk-\(kind)-\(size)-\(theme.id.rawValue)") }

    /// Area pages in Almanac packs reuse the matching area joker's picture.
    static func area(_ name: String, _ theme: Theme) -> PlatformImage? {
        let map = ["health": "iron_body", "focus": "deep_focus", "home": "homebody",
                   "learning": "scholar", "work": "hustler", "social": "social_butterfly"]
        return joker(map[name.lowercased()] ?? "goal_getter", theme)
    }
}

extension Image {
    init(platformImage: PlatformImage) {
        #if canImport(AppKit)
        self.init(nsImage: platformImage)
        #else
        self.init(uiImage: platformImage)
        #endif
    }
}

struct ArtImage: View {
    var image: PlatformImage?
    var body: some View {
        if let image {
            Image(platformImage: image).resizable().interpolation(.high).aspectRatio(contentMode: .fit)
        } else {
            Color.clear
        }
    }
}

// MARK: - Wrappers

enum Wrappers {
    static func enhancementName(_ e: String) -> String { e.prefix(1).uppercased() + e.dropFirst() }

    static func enhancementBuff(_ e: String) -> String {
        switch e {
        case "steel": return "+N Mult on set N"
        case "gold": return "+$2 when played"
        case "glass": return "x2 Mult, breaks if late"
        case "stone": return "Flat 50 Chips"
        case "lucky": return "1 in 4: +10 Mult"
        case "wild": return "Counts as every area"
        case "bonus": return "+30 Chips"
        case "heat": return "+4 Mult, heats up"
        default: return ""
        }
    }

    static func enhancementRule(_ e: String) -> String {
        switch e {
        case "steel": return "For tasks done in sets. Stays in your hand until every set is logged. Set N adds +N Mult; every set on the same day pays +$1."
        case "gold": return "+$2 every time you play it."
        case "glass": return "x2 Mult. Played after its due date it shatters and the bonus is lost."
        case "stone": return "Always a flat 50 Chips, whatever the effort. No jokers trigger on it."
        case "lucky": return "1 in 4 chance of +10 Mult, 1 in 8 chance of +$5."
        case "wild": return "Counts as every area, so every area joker triggers on it."
        case "bonus": return "+30 Chips on top of its score."
        case "heat": return "+4 Mult, plus +1 per day of your blind streak (up to +8)."
        default: return ""
        }
    }

    static func editionBuff(_ e: String) -> String {
        switch e {
        case "foil": return "+50 Chips"
        case "holo": return "+10 Mult"
        case "prism": return "x1.5 Mult"
        case "ghost": return "Takes no slot"
        default: return ""
        }
    }

    static func stripColor(_ key: String, _ t: Theme) -> Color {
        switch key {
        case "steel", "ghost": return t.cardInk
        case "gold": return Color(hex: "#b07a12")
        case "glass", "bonus": return t.chips
        case "stone": return Color(hex: "#5e5951")
        case "lucky": return Color(hex: t.id == .nights ? "#3fbf6a" : "#3fae6a")
        case "heat", "holo": return t.mult
        case "foil": return Color(hex: "#7f93b3")
        default: return t.accent
        }
    }

    static let prism: [Color] = [Color(hex: "#5b8cff"), Color(hex: "#3fd6b0"), Color(hex: "#ffcf4a"), Color(hex: "#ff7a45"), Color(hex: "#ff4f9a")]

    /// Steel colours per theme: light steel on Felt, gunmetal on Vice Nights, chrome on Vice Day.
    static func steel(_ t: Theme) -> (top: Color, mid: Color, low: Color, edge: Color, ink: Color, muted: Color) {
        switch t.id {
        case .nights: return (Color(hex: "#6c6488"), Color(hex: "#3d3658"), Color(hex: "#57507a"), Color(hex: "#a99fd0"), Color(hex: "#fff4f0"), Color(hex: "#cfc4ea"))
        case .day: return (Color(hex: "#f4f7fb"), Color(hex: "#c3ccd8"), Color(hex: "#e9eef5"), Color(hex: "#8090a6"), Color(hex: "#2a1b3d"), Color(hex: "#5d6b80"))
        case .felt: return (Color(hex: "#e4e7ec"), Color(hex: "#aab2be"), Color(hex: "#d3d8df"), Color(hex: "#6b7482"), Color(hex: "#1f2630"), Color(hex: "#4a5361"))
        }
    }

    /// Ink colours a card's text should use on top of its enhancement.
    static func inks(_ enh: String?, _ t: Theme) -> (ink: Color, muted: Color, chips: Color) {
        switch enh ?? "" {
        case "steel": let s = steel(t); return (s.ink, s.muted, t.id == .nights ? t.chips : t.chips)
        case "gold": return (Color(hex: "#3a2600"), Color(hex: "#6b4a0c"), Color(hex: "#7a4d00"))
        case "stone": return (Color(hex: "#24211c"), Color(hex: "#3d3a34"), Color(hex: "#24211c"))
        default: return (t.cardInk, t.muted, t.chips)
        }
    }
}

/// The card face under the text: paper, or the enhancement's material.
struct CardFace: View {
    @Environment(\.theme) private var theme
    var enhancement: String?
    var radius: CGFloat

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        ZStack {
            switch enhancement ?? "" {
            case "steel":
                let s = Wrappers.steel(theme)
                shape.fill(LinearGradient(colors: [s.top, s.mid, s.low], startPoint: .topLeading, endPoint: .bottomTrailing))
                BrushedLines().stroke(Color.white.opacity(0.14), lineWidth: 0.6).clipShape(shape)
                shape.strokeBorder(s.edge, lineWidth: 1.5)
                Rivets(color: s.low, edge: s.edge, inset: radius * 0.6)
            case "gold":
                shape.fill(LinearGradient(colors: [Color(hex: "#fde9a8"), Color(hex: "#e8b443"), Color(hex: "#c48a22")], startPoint: .topLeading, endPoint: .bottomTrailing))
                shape.strokeBorder(Color(hex: "#9a6b12"), lineWidth: 1.5)
                shape.inset(by: 6).stroke(Color(hex: "#fff3c4").opacity(0.8), lineWidth: 1)
            case "glass":
                shape.fill(LinearGradient(colors: [theme.paper1.opacity(0.72), theme.paper2.opacity(0.6)], startPoint: .top, endPoint: .bottom))
                GlassGlints().fill(Color.white.opacity(0.25)).clipShape(shape)
                shape.strokeBorder(theme.cardInk.opacity(0.35), lineWidth: 1.4)
            case "stone":
                shape.fill(LinearGradient(colors: [Color(hex: "#b4afa5"), Color(hex: "#77726a")], startPoint: .topLeading, endPoint: .bottomTrailing))
                Speckles().fill(Color(hex: "#5e5951").opacity(0.6)).clipShape(shape)
                shape.strokeBorder(Color(hex: "#4e4a44"), lineWidth: 1.5)
            case "heat":
                shape.fill(LinearGradient(stops: [.init(color: theme.paper1, location: 0.35), .init(color: theme.mult.opacity(0.55), location: 1)], startPoint: .top, endPoint: .bottom))
                shape.strokeBorder(theme.mult, lineWidth: 1.5)
            default:
                shape.fill(LinearGradient(colors: [theme.paper1, theme.paper2], startPoint: .top, endPoint: .bottom))
                if enhancement == "lucky" {
                    shape.inset(by: 4).stroke(Wrappers.stripColor("lucky", theme), style: StrokeStyle(lineWidth: 2.5, dash: [6, 4]))
                }
                if enhancement == "wild" { WildCorners(radius: radius) }
                if enhancement == "bonus" {
                    GeometryReader { g in
                        Rectangle().fill(theme.chips).frame(width: 12).frame(maxHeight: .infinity).position(x: g.size.width - 6, y: g.size.height / 2)
                    }
                    .clipShape(shape)
                }
            }
        }
    }
}

/// The edition finish over a card (foil, holo, prism). Ghost is handled by inverting the card.
struct EditionOverlay: View {
    var edition: String?
    var radius: CGFloat

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        switch edition ?? "" {
        case "foil":
            ZStack {
                DiagonalStripes().fill(Color(hex: "#cfe1ff").opacity(0.35)).clipShape(shape)
                shape.fill(LinearGradient(stops: [.init(color: .white.opacity(0), location: 0), .init(color: .white.opacity(0.55), location: 0.45),
                                                  .init(color: Color(hex: "#9fc0ff").opacity(0.45), location: 0.55), .init(color: .white.opacity(0), location: 1)],
                                          startPoint: .topLeading, endPoint: .bottomTrailing))
                shape.strokeBorder(Color(hex: "#b9c8e0"), lineWidth: 3)
            }
            .allowsHitTesting(false)
        case "holo":
            ZStack {
                shape.fill(RadialGradient(colors: [Color(hex: "#ff9ad0").opacity(0.5), Color(hex: "#ff4f7a").opacity(0.15), Color(hex: "#ff9ad0").opacity(0.4)],
                                          center: UnitPoint(x: 0.3, y: 0.25), startRadius: 0, endRadius: 260))
                DotGrid().fill(Color(hex: "#ff7ab8").opacity(0.3)).clipShape(shape)
                shape.strokeBorder(Color(hex: "#ff6fae"), lineWidth: 3)
            }
            .allowsHitTesting(false)
        case "prism":
            ZStack {
                shape.fill(LinearGradient(colors: Wrappers.prism, startPoint: .topLeading, endPoint: .bottomTrailing)).opacity(0.32)
                shape.strokeBorder(LinearGradient(colors: Wrappers.prism, startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 3.5)
            }
            .allowsHitTesting(false)
        case "ghost":
            shape.strokeBorder(Color.white.opacity(0.8), style: StrokeStyle(lineWidth: 2, dash: [5, 4])).allowsHitTesting(false)
        default:
            EmptyView()
        }
    }
}

/// A small coloured tag naming the wrapper and its buff, at the foot of a card.
struct WrapperStrip: View {
    @Environment(\.theme) private var theme
    var key: String
    var text: String
    var scale: CGFloat = 1

    var body: some View {
        Text(text.uppercased())
            .font(.system(size: max(8, 10 * scale), weight: .bold))
            .tracking(0.3)
            .lineLimit(1)
            .minimumScaleFactor(0.7)
            .foregroundStyle(key == "steel" ? theme.paper1 : .white)
            .padding(.horizontal, 8 * scale).padding(.vertical, 5 * scale)
            .frame(maxWidth: .infinity)
            .background(RoundedRectangle(cornerRadius: 7 * scale).fill(Wrappers.stripColor(key, theme)))
    }
}

struct SetPips: View {
    @Environment(\.theme) private var theme
    var done: Int
    var total: Int
    var ink: Color
    var size: CGFloat = 9

    var body: some View {
        HStack(spacing: size * 0.45) {
            ForEach(0..<total, id: \.self) { i in
                Circle()
                    .fill(i < done ? theme.mult : Color.clear)
                    .overlay(Circle().strokeBorder(ink.opacity(0.8), lineWidth: 1.2))
                    .frame(width: size, height: size)
            }
        }
    }
}

// MARK: - Little shapes

struct BrushedLines: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        var y = r.minY + 6
        while y < r.maxY - 4 { p.move(to: CGPoint(x: r.minX + 6, y: y)); p.addLine(to: CGPoint(x: r.maxX - 6, y: y)); y += 4 }
        return p
    }
}

struct Rivets: View {
    var color: Color
    var edge: Color
    var inset: CGFloat
    var body: some View {
        GeometryReader { g in
            ForEach(0..<4, id: \.self) { i in
                Circle().fill(color).overlay(Circle().strokeBorder(edge, lineWidth: 1))
                    .frame(width: 6, height: 6)
                    .position(x: i % 2 == 0 ? inset + 3 : g.size.width - inset - 3, y: i < 2 ? inset + 3 : g.size.height - inset - 3)
            }
        }
    }
}

struct GlassGlints: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: r.width * 0.12, y: 0)); p.addLine(to: CGPoint(x: r.width * 0.34, y: 0))
        p.addLine(to: CGPoint(x: 0, y: r.height * 0.42)); p.addLine(to: CGPoint(x: 0, y: r.height * 0.18)); p.closeSubpath()
        p.move(to: CGPoint(x: r.width * 0.44, y: 0)); p.addLine(to: CGPoint(x: r.width * 0.5, y: 0))
        p.addLine(to: CGPoint(x: r.width * 0.15, y: r.height * 0.6)); p.addLine(to: CGPoint(x: r.width * 0.08, y: r.height * 0.6)); p.closeSubpath()
        return p
    }
}

struct Speckles: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        var seed: UInt64 = 4
        func rnd() -> CGFloat { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return CGFloat(seed >> 33) / CGFloat(UInt32.max >> 1) }
        for _ in 0..<70 {
            let d = 1 + rnd() * 3
            p.addEllipse(in: CGRect(x: rnd() * r.width, y: rnd() * r.height, width: d, height: d))
        }
        return p
    }
}

struct DiagonalStripes: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        var x = -r.height
        while x < r.width {
            p.move(to: CGPoint(x: x, y: r.height)); p.addLine(to: CGPoint(x: x + 9, y: r.height))
            p.addLine(to: CGPoint(x: x + 9 + r.height * 0.7, y: 0)); p.addLine(to: CGPoint(x: x + r.height * 0.7, y: 0)); p.closeSubpath()
            x += 18
        }
        return p
    }
}

struct DotGrid: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        var y: CGFloat = 3
        while y < r.height { var x: CGFloat = 3; while x < r.width { p.addEllipse(in: CGRect(x: x, y: y, width: 2.6, height: 2.6)); x += 7 }; y += 7 }
        return p
    }
}

struct WildCorners: View {
    @Environment(\.theme) private var theme
    var radius: CGFloat
    var body: some View {
        GeometryReader { g in
            let w = g.size.width, h = g.size.height, c: CGFloat = 34
            Path { p in p.move(to: .zero); p.addLine(to: CGPoint(x: c, y: 0)); p.addLine(to: CGPoint(x: 0, y: c)) }.fill(theme.chips)
            Path { p in p.move(to: CGPoint(x: w, y: 0)); p.addLine(to: CGPoint(x: w - c, y: 0)); p.addLine(to: CGPoint(x: w, y: c)) }.fill(theme.mult)
            Path { p in p.move(to: CGPoint(x: w, y: h)); p.addLine(to: CGPoint(x: w - c, y: h)); p.addLine(to: CGPoint(x: w, y: h - c)) }.fill(theme.gold)
            Path { p in p.move(to: CGPoint(x: 0, y: h)); p.addLine(to: CGPoint(x: c, y: h)); p.addLine(to: CGPoint(x: 0, y: h - c)) }.fill(Color(hex: "#3fae6a"))
        }
        .clipShape(RoundedRectangle(cornerRadius: radius))
    }
}

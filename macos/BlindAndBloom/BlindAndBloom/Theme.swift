import SwiftUI
import CoreText

extension Color {
    /// "#rrggbb" or "#rrggbbaa".
    init(hex: String) {
        var s = hex.trimmingCharacters(in: .whitespaces)
        if s.hasPrefix("#") { s.removeFirst() }
        var v: UInt64 = 0
        Scanner(string: s).scanHexInt64(&v)
        let r, g, b, a: Double
        if s.count == 8 {
            r = Double((v >> 24) & 0xff) / 255; g = Double((v >> 16) & 0xff) / 255
            b = Double((v >> 8) & 0xff) / 255; a = Double(v & 0xff) / 255
        } else {
            r = Double((v >> 16) & 0xff) / 255; g = Double((v >> 8) & 0xff) / 255
            b = Double(v & 0xff) / 255; a = 1
        }
        self.init(.sRGB, red: r, green: g, blue: b, opacity: a)
    }
}

enum ThemeID: String, CaseIterable, Identifiable {
    case felt, nights, day
    var id: String { rawValue }
}

/// One palette per table style. Layout, sizes and the meaning of chips (cool), mult (hot) and
/// coins (gold) are the same in every theme; only colours and the display face change.
struct Theme: Equatable {
    var id: ThemeID
    var name: String
    var subtitle: String
    var feltTop: Color, feltBottom: Color, rail: Color
    var ink: Color, dim: Color, gold: Color, track: Color
    var bar: [Color]
    var paper1: Color, paper2: Color, cardInk: Color, muted: Color
    var chips: Color, chipsLight: Color, mult: Color, multLight: Color
    var chipsBg: Color, multBg: Color
    var accent: Color, accentInk: Color, secondary: Color, dash: Color
    var deck: Color, deck2: Color
    var displayFont: String
    var headingFont: String
    var isLight: Bool
    var sunset: Bool = false

    var colorScheme: ColorScheme { isLight ? .light : .dark }

    /// Numbers and big headings. Felt uses Fraunces; both Vice themes use Anton.
    func display(_ size: CGFloat) -> Font { .custom(displayFont, fixedSize: size) }
    /// Card titles and section headings.
    func heading(_ size: CGFloat) -> Font { .custom(headingFont, fixedSize: size) }

    static let felt = Theme(
        id: .felt, name: "Felt", subtitle: "Card-room green, cream cards",
        feltTop: Color(hex: "#1f5a45"), feltBottom: Color(hex: "#0f3328"), rail: Color(hex: "#0c241c"),
        ink: Color(hex: "#efe8d6"), dim: Color(hex: "#a9bfb3"), gold: Color(hex: "#e8b443"), track: Color(hex: "#ffffff14"),
        bar: [Color(hex: "#ef4a3c"), Color(hex: "#e8b443")],
        paper1: Color(hex: "#f6f0e1"), paper2: Color(hex: "#ebe2cc"), cardInk: Color(hex: "#1d1a14"), muted: Color(hex: "#7a7260"),
        chips: Color(hex: "#3f8cff"), chipsLight: Color(hex: "#8ab8ff"), mult: Color(hex: "#ef4a3c"), multLight: Color(hex: "#ff8a80"),
        chipsBg: Color(hex: "#3f8cff26"), multBg: Color(hex: "#ef4a3c26"),
        accent: Color(hex: "#e8b443"), accentInk: Color(hex: "#2a1d00"), secondary: Color(hex: "#ffffff14"), dash: Color(hex: "#ffffff22"),
        deck: Color(hex: "#8f3329"), deck2: Color(hex: "#5a1d17"),
        displayFont: "FrauncesDisplay-ExtraBold", headingFont: "FrauncesText-SemiBold", isLight: false)

    static let nights = Theme(
        id: .nights, name: "Vice Nights", subtitle: "GTA VI sunset neon",
        feltTop: Color(hex: "#3a1450"), feltBottom: Color(hex: "#120a26"), rail: Color(hex: "#0d0720"),
        ink: Color(hex: "#fff4f0"), dim: Color(hex: "#b8a6cf"), gold: Color(hex: "#ffc05c"), track: Color(hex: "#ffffff14"),
        bar: [Color(hex: "#8b5cf6"), Color(hex: "#ff3ea5"), Color(hex: "#ff7a45"), Color(hex: "#ffc05c")],
        paper1: Color(hex: "#2e1a52"), paper2: Color(hex: "#21123f"), cardInk: Color(hex: "#fff4f0"), muted: Color(hex: "#a08cbd"),
        chips: Color(hex: "#22d8c8"), chipsLight: Color(hex: "#22d8c8"), mult: Color(hex: "#ff3ea5"), multLight: Color(hex: "#ff3ea5"),
        chipsBg: Color(hex: "#22d8c81f"), multBg: Color(hex: "#ff3ea51f"),
        accent: Color(hex: "#ff3ea5"), accentInk: .white, secondary: Color(hex: "#ffffff14"), dash: Color(hex: "#ffffff22"),
        deck: Color(hex: "#ff3ea5"), deck2: Color(hex: "#8b2a6b"),
        displayFont: "Anton-Regular", headingFont: "DMSansCard-SemiBold", isLight: false, sunset: true)

    static let day = Theme(
        id: .day, name: "Vice Day", subtitle: "Heat \u{201C}Vice\u{201D} pink and blue",
        feltTop: Color(hex: "#ffe7ee"), feltBottom: Color(hex: "#ffd7c2"), rail: Color(hex: "#fff6ee"),
        ink: Color(hex: "#2a1b3d"), dim: Color(hex: "#7b6c86"), gold: Color(hex: "#e0762f"), track: Color(hex: "#2a1b3d14"),
        bar: [Color(hex: "#2fa9dc"), Color(hex: "#e8318a"), Color(hex: "#ff8a5b")],
        paper1: .white, paper2: Color(hex: "#fff6ee"), cardInk: Color(hex: "#2a1b3d"), muted: Color(hex: "#9a8ca4"),
        chips: Color(hex: "#2fa9dc"), chipsLight: Color(hex: "#1d8dbd"), mult: Color(hex: "#e8318a"), multLight: Color(hex: "#e8318a"),
        chipsBg: Color(hex: "#2fa9dc1f"), multBg: Color(hex: "#e8318a1a"),
        accent: Color(hex: "#e8318a"), accentInk: .white, secondary: Color(hex: "#2a1b3d0f"), dash: Color(hex: "#2a1b3d22"),
        deck: Color(hex: "#2fa9dc"), deck2: Color(hex: "#1a6f94"),
        // Vice Day uses Anton for numbers, the same as Vice Nights.
        displayFont: "Anton-Regular", headingFont: "DMSansCard-SemiBold", isLight: true)

    static func named(_ id: ThemeID) -> Theme {
        switch id {
        case .felt: return .felt
        case .nights: return .nights
        case .day: return .day
        }
    }
}

private struct ThemeKey: EnvironmentKey {
    static let defaultValue = Theme.felt
}

extension EnvironmentValues {
    var theme: Theme {
        get { self[ThemeKey.self] }
        set { self[ThemeKey.self] = newValue }
    }
}

enum Fonts {
    /// Registers the bundled .ttf files (Fraunces, Anton, DM Sans; SIL Open Font License) for this process.
    static func register() {
        let urls = Bundle.main.urls(forResourcesWithExtension: "ttf", subdirectory: nil) ?? []
        let fonts = urls + (Bundle.main.urls(forResourcesWithExtension: "ttf", subdirectory: "Fonts") ?? [])
        for url in fonts {
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
        }
    }
}

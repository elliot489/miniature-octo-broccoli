import Foundation

// Shapes returned by the balatro-todo JSON API (/api/v1). Keys arrive in snake_case and are
// decoded with .convertFromSnakeCase. Most fields are optional so that server additions or
// endpoint differences never break decoding.

struct TaskItem: Codable, Identifiable, Hashable {
    var id: Int
    var title: String
    var status: String
    var effort: Int
    var area: String?
    var areaId: Int?
    var parentId: Int?
    var projectId: Int?
    var project: String?
    var goalId: Int?
    var dueDate: String?
    var scheduledDate: String?
    var doneAt: String?
    var measurePrompt: Int?
    var notes: String?
    var children: Int?
    var openChildren: Int?
    var path: [String]?
    var step: Int?
    var unlocked: Bool?
    var ready: Bool?
    var overdue: Bool?
    /// Waiting in the returned pile, out of the deck.
    var returned: Bool?
    var returnedAt: String?
    var anchorEdge: String?
    /// steel, gold, glass, stone, lucky, wild, bonus, heat
    var enhancement: String?
    /// foil, holo, prism, ghost
    var edition: String?
    var setsTotal: Int?
    var setsDone: Int?
    var createdAt: String?

    var isDone: Bool { status == "done" }
    var needsMeasurement: Bool { (measurePrompt ?? 0) != 0 }
    var baseChips: Int { enhancement == "stone" ? 50 : Scoring.baseChips(effort) }
    var sets: Int { max(1, setsTotal ?? 1) }
    var hasSets: Bool { sets > 1 }
    /// The set the next play will log (1-based).
    var nextSet: Int { min(sets, (setsDone ?? 0) + 1) }
}

struct Project: Codable, Identifiable, Hashable {
    var id: Int
    var title: String
    var area: String?
    var status: String
    var dueDate: String?
    var inOrder: Int?
    var notes: String?
    var steps: [TaskItem]?
    var stepsDone: Int?
    var stepsTotal: Int?
    var nextStep: TaskItem?
    var reward: Int?
}

struct GoalProgress: Codable, Hashable {
    var tasksDone: Int
    var tasksTotal: Int
}

struct Measurement: Codable, Hashable {
    var at: String
    var value: Double
    var label: String?
    var taskId: Int?
}

struct Goal: Codable, Identifiable, Hashable {
    var id: Int
    var title: String
    var area: String?
    var startDate: String
    var endDate: String
    var status: String
    var notes: String?
    var metricName: String?
    var metricUnit: String?
    var targetValue: Double?
    var daysLeft: Int?
    var timeElapsedPct: Double?
    var progress: GoalProgress?
    var tasks: [TaskItem]?
    var measurements: [Measurement]?

    var cadence: String?
    var cadenceTarget: Int?
    var habitEffort: Int?
    var habit: HabitInfo?

    var isNumberBased: Bool { metricName != nil && !(metricName ?? "").isEmpty }
    var isHabit: Bool { cadence != nil }
}

/// Progress for a goal that tracks a habit ("run 2x per week", "an apple every day").
struct HabitInfo: Codable, Hashable {
    var cadence: String
    var target: Int
    var count: Int
    var done: Bool
    var streak: Int
    var today: Int
    var canCheckIn: Bool
    var last7: [Int]
    var period: String

    var summary: String {
        cadence == "weekly" ? "\(count)/\(target) this week" : (target > 1 ? "\(count)/\(target) today" : (done ? "Done today" : "Not yet today"))
    }
}

struct Blind: Codable, Hashable {
    var ante: Int?
    var beaten: Bool
    var justBeaten: Bool?
    var reward: Int
    var streak: Int?
    var target: Int
}

struct TraceStep: Codable, Hashable {
    var chips: Double
    var mult: Double
    var label: String
    var name: String
    var jokerId: String?

    /// "x3 Mult", "Prism x1.5 Mult", "x7 Mult (12 day streak)"
    var isXMult: Bool { label.range(of: #"(^|\s)x[\d.]+ Mult"#, options: .regularExpression) != nil }
}

struct Play: Codable, Identifiable, Hashable {
    var id: Int
    var label: String
    var score: Int
    var chips: Double
    var mult: Double
    var baseChips: Double?
    var coins: Int
    var at: String?
    var kind: String?
    var refId: Int?
    var trace: [TraceStep]?
    var steps: [TraceStep]?

    var jokerSteps: [TraceStep] { trace ?? steps ?? [] }
}

struct Score: Codable, Hashable {
    var date: String
    var total: Int
    var coins: Int
    var blind: Blind
    var plays: [Play]
}

struct Joker: Codable, Hashable {
    var id: String
    var name: String
    var description: String
    var rarity: String
    var price: Int?
    var slot: Int?
    var sellValue: Int?
    var sold: Int?
    var edition: String?
}

struct Meter: Codable, Hashable, Identifiable {
    var id: Int
    var name: String
    var color: String
    var level: Int
    var levelProgress: Double
    var meter: Double
    var xp: Double?
    var pointsToNext: Double?
}

struct Stats: Codable, Hashable {
    var health: Meter
    var focus: Meter
    var areas: [Meter]
}

struct RadarAxis: Codable, Hashable {
    var name: String
    var color: String
    var value: Double
    var points: Double?
}

struct Radar: Codable, Hashable {
    var axes: [RadarAxis]
    var days: Int
}

struct Badge: Codable, Hashable, Identifiable {
    var id: String
    var name: String
    var description: String?
    var rarity: String
    var earned: Bool?
    var earnedAt: String?
}

struct HistoryDay: Codable, Hashable {
    var date: String
    var score: Int
    var target: Int
    var plays: Int
    var beaten: Int
}

struct Area: Codable, Hashable, Identifiable {
    var id: Int
    var name: String
    var color: String
    var archived: Int?
}

struct TodayView: Codable {
    var date: String
    var score: Score
    var handSize: Int
    var hand: [TaskItem]
    /// Cards that can be drawn from the deck (not in hand, not returned, not scheduled later).
    var deckCount: Int?
    /// The returned pile, oldest first.
    var returned: [TaskItem]?
    var projects: [Project]
    var jokers: [Joker]
    var stats: Stats
    var queuePreview: [TaskItem]?
}

struct ShopState: Codable {
    var coins: Int
    var items: [Joker]
    var rerollCost: Int
    var jokers: [Joker]
    var slots: Int?
    var packs: [ShopPack]?
    var openPack: OpenPack?
    var demo: Bool?
}

struct ShopPack: Codable, Hashable, Identifiable {
    var slot: Int
    var kind: String
    var size: String
    var price: Int
    var sold: Int
    var id: Int { slot }

    var name: String { Packs.name(kind) }
}

struct OpenPack: Codable, Hashable {
    var kind: String
    var size: String
    var picksLeft: Int
    var options: [PackOption]
}

/// One card inside an open booster pack. `type` is joker, tool, area, wrapped or spectral.
struct PackOption: Codable, Hashable {
    var type: String
    var name: String?
    var description: String?
    // joker
    var id: String?
    var rarity: String?
    var price: Int?
    var edition: String?
    // tool and wrapped
    var enhancement: String?
    var needsTask: Bool?
    var taskId: Int?
    var title: String?
    // area
    var area: String?
    var level: Int?
    // spectral: ghost, echo, letgo, double
    var card: String?
    var taken: Bool?

    var asJoker: Joker? {
        guard type == "joker", let id else { return nil }
        return Joker(id: id, name: name ?? id, description: description ?? "", rarity: rarity ?? "common", price: price, edition: edition)
    }
}

struct PackChoice: Codable {
    var message: String
    var openPack: OpenPack?
    var coins: Int
}

enum Packs {
    static func name(_ kind: String) -> String {
        switch kind {
        case "jester": return "Jester Pack"
        case "tuneup": return "Tune-Up Pack"
        case "almanac": return "Almanac Pack"
        case "wrapped": return "Wrapped Pack"
        default: return "After Hours"
        }
    }
    static func blurb(_ kind: String) -> String {
        switch kind {
        case "jester": return "Pick a joker."
        case "tuneup": return "Pick a tool, then the task card it upgrades."
        case "almanac": return "Level up an area: +10 Chips and +1 Mult per level on every task there."
        case "wrapped": return "Your own tasks, each already wearing a buff. Keep one."
        default: return "Rare and risky cards. Only stocks after 9pm."
        }
    }
}

struct SetInfo: Codable, Hashable {
    var done: Int
    var total: Int
}

struct JokersState: Codable {
    var owned: [Joker]
    var catalog: [Joker]
    var coins: Int
    var slots: Int
}

struct ProjectCleared: Codable, Hashable {
    var id: Int
    var title: String?
    var reward: Int
}

struct CompleteResult: Codable {
    var blind: Blind
    var coinsTotal: Int
    var dayTotal: Int
    var newBadges: [Badge]?
    var play: Play
    var projectCleared: ProjectCleared?
    var set: SetInfo?
    var steelBonus: Int?
}

/// Reply to a habit check-in: a play plus the goal's new state.
struct CheckinResult: Codable {
    var blind: Blind
    var coinsTotal: Int
    var dayTotal: Int
    var newBadges: [Badge]?
    var play: Play
    var goal: Goal
}

enum Scoring {
    /// Mirrors scoring::base_chips on the server.
    static func baseChips(_ effort: Int) -> Int {
        [10, 20, 35, 55, 80][max(1, min(5, effort)) - 1]
    }
}

enum Dates {
    static let iso: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f
    }()

    static func parse(_ s: String?) -> Date? {
        guard let s, s.count >= 10 else { return nil }
        return iso.date(from: String(s.prefix(10)))
    }

    static func string(_ d: Date) -> String { iso.string(from: d) }

    /// "Today", "Tomorrow", "Friday", or "12 Jan".
    static func friendly(_ s: String?) -> String? {
        guard let d = parse(s) else { return nil }
        let cal = Calendar.current
        if cal.isDateInToday(d) { return "today" }
        if cal.isDateInTomorrow(d) { return "tomorrow" }
        if cal.isDateInYesterday(d) { return "yesterday" }
        let days = cal.dateComponents([.day], from: cal.startOfDay(for: Date()), to: d).day ?? 0
        let f = DateFormatter()
        f.dateFormat = (days > 0 && days < 7) ? "EEEE" : "d MMM"
        return f.string(from: d)
    }

    /// Monday-start weeks, whatever the system locale says.
    static var calendar: Calendar {
        var c = Calendar.current
        c.firstWeekday = 2
        return c
    }

    /// The next Monday after today.
    static var nextMonday: Date {
        let cal = calendar
        let today = cal.startOfDay(for: Date())
        let start = cal.dateInterval(of: .weekOfYear, for: today)?.start ?? today
        return cal.date(byAdding: .day, value: 7, to: start) ?? today
    }

    static func weekday(_ s: String?) -> String {
        guard let d = parse(s) else { return "" }
        let f = DateFormatter()
        f.dateFormat = "EEEE"
        return f.string(from: d)
    }
}

enum Num {
    /// Scores: plain below 1,000, scientific from 1,000 up (1735 -> "1.735e3", 2000 -> "2e3").
    /// Never uses thousands separators, so the number stays one compact token.
    static func score(_ n: Int) -> String {
        let a = abs(n)
        guard a >= 1000 else { return String(n) }
        var e = Int(floor(log10(Double(a))))
        var m = (Double(a) / pow(10, Double(e)) * 1000).rounded() / 1000
        if m >= 10 { m /= 10; e += 1 }
        var s = String(format: "%.3f", m)
        while s.hasSuffix("0") { s.removeLast() }
        if s.hasSuffix(".") { s.removeLast() }
        return (n < 0 ? "-" : "") + s + "e" + String(e)
    }

    /// Chips and mult: one decimal below 1,000 (7.5), scientific from 1,000 up like scores.
    static func big(_ v: Double) -> String {
        guard v.isFinite else { return "∞" }
        if abs(v) >= 1000 {
            if abs(v) < 9e18 { return score(Int(v.rounded())) }
            let e = Int(floor(log10(abs(v))))
            var s = String(format: "%.3f", abs(v) / pow(10, Double(e)))
            while s.hasSuffix("0") { s.removeLast() }
            if s.hasSuffix(".") { s.removeLast() }
            return (v < 0 ? "-" : "") + s + "e" + String(e)
        }
        return v == v.rounded() ? String(Int(v)) : String(format: "%.1f", v)
    }
}

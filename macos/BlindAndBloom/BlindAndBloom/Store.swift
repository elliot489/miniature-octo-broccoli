import SwiftUI
import Observation

enum Tab: String, CaseIterable, Identifiable {
    case table = "Table", plan = "Plan", shop = "Shop", you = "You"
    var id: String { rawValue }
}

struct ScorePopData: Equatable {
    let id = UUID()
    var chips: Double?
    var mult: Double?
    var score: Int
    var label: String
    var coins: Int
    /// The play's trace (area level, wrappers, jokers), revealed one by one in time with the joker notes.
    var steps: [TraceStep] = []
    var baseChips: Double?
}

struct Toast: Identifiable {
    let id = UUID()
    var text: String
    var isError = false
    var undo: (() async -> Void)? = nil
}

/// Features revealed progressively (see the UX review's discovery plan). Goals are open from the
/// start. Once a feature opens it stays open.
enum Feature: String, CaseIterable {
    case scoring, shop, projects, stats, badges
}

@Observable
@MainActor
final class AppStore {
    // Connection
    var baseURL: String { didSet { UserDefaults.standard.set(baseURL, forKey: "baseURL") } }
    var apiKey: String
    var connected = false
    var connectionError: String?
    var loading = false
    var attempted = false

    // Data
    var today: TodayView?
    var queue: [TaskItem] = []
    var goals: [Goal] = []
    var projects: [Project] = []
    var shop: ShopState?
    var radar: Radar?
    var badges: [Badge] = []
    var history: [HistoryDay] = []
    var areas: [Area] = []

    // UI state
    var tab: Tab = .table
    /// Cards picked in the hand. Several can be played or returned together.
    var selectedCards: Set<Int> = []
    var lastPlay: Play?
    var scorePop: ScorePopData?
    var toast: Toast?
    var measuring: TaskItem?
    /// Picking a task for a pack card (a Tune-Up tool, Echo or Let Go).
    var packTarget: (index: Int, option: PackOption)?

    // Demo table
    var demoMode: Bool { didSet { UserDefaults.standard.set(demoMode, forKey: "demoMode") } }

    // Theme
    var themeChoice: ThemeID { didSet { UserDefaults.standard.set(themeChoice.rawValue, forKey: "theme") } }
    var autoDayNight: Bool { didSet { UserDefaults.standard.set(autoDayNight, forKey: "autoDayNight") } }
    var clock = Date()

    // Progressive discovery
    var unlocked: Set<Feature>
    var showEverything: Bool { didSet { UserDefaults.standard.set(showEverything, forKey: "showEverything") } }
    var firstPlayDate: Date?

    private var api: APIClient

    init() {
        let d = UserDefaults.standard
        let url = d.string(forKey: "baseURL") ?? "http://127.0.0.1:8787"
        let key = KeyStore.read() ?? ""
        baseURL = url
        apiKey = key
        api = APIClient(baseURL: url, key: key)
        themeChoice = ThemeID(rawValue: d.string(forKey: "theme") ?? "") ?? .felt
        autoDayNight = d.bool(forKey: "autoDayNight")
        showEverything = d.bool(forKey: "showEverything")
        soundsOn = d.object(forKey: "sounds") as? Bool ?? true
        unlocked = Set((d.stringArray(forKey: "unlocked") ?? []).compactMap(Feature.init(rawValue:)))
        demoMode = d.bool(forKey: "demoMode")
        api.demo = demoMode
    }

    var theme: Theme {
        if autoDayNight {
            let h = Calendar.current.component(.hour, from: clock)
            return (7..<19).contains(h) ? .day : .nights
        }
        return Theme.named(themeChoice)
    }

    /// The demo table shows every feature straight away.
    func isOpen(_ f: Feature) -> Bool { showEverything || demoMode || unlocked.contains(f) }

    var hasKey: Bool { !apiKey.trimmingCharacters(in: .whitespaces).isEmpty }

    // MARK: - Connection

    func saveConnection(url: String, key: String) async {
        baseURL = url
        apiKey = key
        KeyStore.write(key)
        api = APIClient(baseURL: url, key: key)
        api.demo = demoMode
        await refreshAll()
    }

    // MARK: - Demo table

    func setDemo(_ on: Bool) async {
        demoMode = on
        api.demo = on
        selectedCards = []
        shop = nil
        lastPlay = nil
        await refreshAll()
        if on && (today?.hand.isEmpty ?? true) && queue.isEmpty { await dealDemo(12) }
        toast = Toast(text: on ? "Demo table: random tasks, limitless money. Your real table is untouched." : "Back to your real table")
    }

    func dealDemo(_ count: Int) async {
        await run {
            try await self.api.call("POST", "/deal", body: ["count": count])
            SoundBoard.shared.draw()
            await self.refreshCore()
        }
    }

    func resetDemo() async {
        guard demoMode else { return }
        await run {
            try await self.api.call("POST", "/reset")
            self.shop = nil
            self.selectedCards = []
            await self.refreshAll()
            self.toast = Toast(text: "Demo table wiped")
        }
    }

    func refreshAll() async {
        guard hasKey else { connected = false; return }
        loading = true
        defer { loading = false; attempted = true }
        do {
            async let t: TodayView = api.get("/today")
            async let q: [TaskItem] = api.get("/queue")
            async let g: [Goal] = api.get("/goals")
            async let p: [Project] = api.get("/projects")
            async let h: [HistoryDay] = api.get("/score/history?days=60")
            async let b: [Badge] = api.get("/badges")
            async let a: [Area] = api.get("/areas")
            today = try await t
            queue = try await q
            goals = try await g
            projects = try await p
            history = try await h
            badges = try await b
            areas = try await a
            connected = true
            connectionError = nil
            evaluateUnlocks()
        } catch {
            connected = false
            connectionError = error.localizedDescription
            if today != nil { show(error) }
        }
    }

    func refreshShop() async {
        await run { self.shop = try await self.api.get("/shop") }
    }

    func refreshRadar() async {
        await run { self.radar = try await self.api.get("/stats/radar?days=30") }
    }

    private func refreshCore() async {
        do {
            async let t: TodayView = api.get("/today")
            async let q: [TaskItem] = api.get("/queue")
            async let p: [Project] = api.get("/projects")
            async let g: [Goal] = api.get("/goals")
            today = try await t
            queue = try await q
            projects = try await p
            goals = try await g
            evaluateUnlocks()
        } catch {
            show(error)
        }
    }

    // MARK: - Unlocks

    func evaluateUnlocks() {
        var u = unlocked
        let plays = (today?.score.plays.count ?? 0) + history.reduce(0) { $0 + $1.plays }
        if plays > 0 { u.insert(.scoring) }
        let anyBeaten = history.contains { $0.beaten != 0 } || (today?.score.blind.beaten ?? false)
        if anyBeaten || !(today?.jokers.isEmpty ?? true) { u.insert(.shop) }
        let bigTask = queue.contains { ($0.children ?? 0) >= 3 }
        if !projects.isEmpty || queue.count >= 10 || bigTask { u.insert(.projects) }
        firstPlayDate = history.filter { $0.plays > 0 }.compactMap { Dates.parse($0.date) }.min()
        if let first = firstPlayDate,
           let days = Calendar.current.dateComponents([.day], from: first, to: Date()).day, days >= 6 {
            u.insert(.stats)
        }
        if badges.contains(where: { $0.earned == true }) { u.insert(.badges) }
        if u != unlocked {
            unlocked = u
            UserDefaults.standard.set(u.map(\.rawValue), forKey: "unlocked")
        }
    }

    /// One quiet line about the next feature to open, or nil when everything is open.
    var nextUnlockHint: (lead: String, rest: String)? {
        if !isOpen(.scoring) { return ("Play a card", " to see how it scores.") }
        if !isOpen(.shop) {
            let left = max(0, (today?.score.blind.target ?? 0) - (today?.score.total ?? 0))
            return ("The Shop opens", " when you beat a blind. \(left) to go today.")
        }
        if !isOpen(.projects) { return ("Projects open", " when your queue holds 10 cards (now \(queue.count)).") }
        if !isOpen(.stats) {
            let days: Int
            if let f = firstPlayDate {
                days = max(1, 6 - (Calendar.current.dateComponents([.day], from: f, to: Date()).day ?? 0))
            } else { days = 7 }
            return ("Stats open in \(days) day\(days == 1 ? "" : "s").", " A week of play gives the radar something to show.")
        }
        if !isOpen(.badges) { return ("Badges appear", " in You when you earn the first one.") }
        return nil
    }

    // MARK: - Helpers

    func show(_ error: Error) {
        toast = Toast(text: error.localizedDescription, isError: true)
    }

    func run(_ op: @escaping () async throws -> Void) async {
        do { try await op() } catch { show(error) }
    }

    /// The player's own order for the hand, set by dragging. Cards not in it keep the server's
    /// order after the ones that are.
    var handOrder: [Int] = (UserDefaults.standard.array(forKey: "handOrder") as? [Int]) ?? [] {
        didSet { UserDefaults.standard.set(handOrder, forKey: "handOrder") }
    }
    var openHand: [TaskItem] {
        let cards = (today?.hand ?? []).filter { !$0.isDone }
        let rank = Dictionary(handOrder.enumerated().map { ($1, $0) }, uniquingKeysWith: { a, _ in a })
        return cards.enumerated()
            .sorted { (rank[$0.element.id] ?? Int.max, $0.offset) < (rank[$1.element.id] ?? Int.max, $1.offset) }
            .map(\.element)
    }
    /// The hand as laid out on the table: selected cards bunched on the left, then the rest.
    var tableHand: [TaskItem] {
        openHand.filter { selectedCards.contains($0.id) } + openHand.filter { !selectedCards.contains($0.id) }
    }
    /// Drag a card to a new place in the table layout.
    func moveCard(_ id: Int, to index: Int) {
        var ids = tableHand.map(\.id)
        guard let from = ids.firstIndex(of: id) else { return }
        ids.remove(at: from)
        ids.insert(id, at: max(0, min(ids.count, index)))
        handOrder = ids
    }
    var queueCount: Int { queue.filter { $0.ready ?? true }.count }
    /// Cards left to draw: ready, not in hand, not in the returned pile.
    var deckCount: Int {
        if let n = today?.deckCount { return n }
        let inHand = Set((today?.hand ?? []).map(\.id))
        return queue.filter { ($0.ready ?? true) && $0.returned != true && !inHand.contains($0.id) }.count
    }
    var returnedPile: [TaskItem] { today?.returned ?? [] }

    // MARK: - Tasks

    func addTask(title: String, effort: Int, area: String?, dueDate: Date? = nil, scheduled: Date? = nil, goalId: Int? = nil, top: Bool = false, sets: Int = 1) async -> Bool {
        var body: [String: Any] = ["title": title, "effort": effort]
        if let scheduled { body["scheduled_date"] = Dates.string(scheduled) }
        if sets > 1 { body["sets"] = sets }
        if let area, !area.isEmpty { body["area"] = area }
        if let dueDate { body["due_date"] = Dates.string(dueDate) }
        if let goalId { body["goal_id"] = goalId }
        if top { body["position"] = "top" }
        do {
            try await api.call("POST", "/tasks", body: body)
            await refreshCore()
            return true
        } catch {
            show(error)
            return false
        }
    }

    func patchTask(_ id: Int, _ body: [String: Any]) async {
        await run {
            try await self.api.call("PATCH", "/tasks/\(id)", body: body)
            await self.refreshCore()
        }
    }

    /// Fill the hand up to the hand size.
    func draw() async {
        await run {
            try await self.api.call("POST", "/hand/draw", body: [:])
            SoundBoard.shared.draw()
            await self.refreshCore()
        }
    }

    /// One card off the top of the deck, however full the hand is.
    func drawOne() async {
        await run {
            try await self.api.call("POST", "/hand/draw", body: ["count": 1, "force": true])
            SoundBoard.shared.draw()
            await self.refreshCore()
        }
    }

    /// Shuffle the returned pile back into the bottom of the deck.
    func returnPileToDeck() async {
        let n = returnedPile.count
        guard n > 0 else { return }
        await run {
            try await self.api.call("POST", "/returned/to-deck")
            await self.refreshCore()
            self.toast = Toast(text: n == 1 ? "1 card back in the deck, at the bottom" : "\(n) cards back in the deck, at the bottom")
        }
    }

    /// Set (or clear) the day a task is scheduled for.
    func schedule(_ id: Int, _ day: Date?) async {
        await patchTask(id, ["scheduled_date": day.map { Dates.string($0) as Any } ?? NSNull()])
    }

    func drawTask(_ id: Int) async {
        await run {
            try await self.api.call("POST", "/hand/draw", body: ["task_ids": [id], "force": true])
            await self.refreshCore()
            self.toast = Toast(text: "Added to today's hand")
        }
    }

    func returnCard(_ id: Int) async {
        await run {
            try await self.api.call("POST", "/hand/\(id)/return")
            self.selectedCards.remove(id)
            await self.refreshCore()
        }
    }

    func toggleSelected(_ id: Int) {
        if selectedCards.contains(id) { selectedCards.remove(id) } else { selectedCards.insert(id); SoundBoard.shared.select() }
    }

    var soundsOn: Bool {
        didSet { UserDefaults.standard.set(soundsOn, forKey: "sounds") }
    }

    /// Selected cards that are still open, in hand order.
    var selectedOpen: [TaskItem] { tableHand.filter { selectedCards.contains($0.id) } }

    func selectAll() { selectedCards = Set(openHand.map(\.id)) }

    func returnSelected() async {
        let cards = selectedOpen
        guard !cards.isEmpty else { return }
        await run {
            for t in cards {
                try await self.api.call("POST", "/hand/\(t.id)/return")
                self.selectedCards.remove(t.id)
            }
            await self.refreshCore()
            if cards.count > 1 { self.toast = Toast(text: "Returned \(cards.count) cards to the pile") }
        }
    }

    /// Plays every selected card, left to right, as one hand. Cards that record a goal
    /// measurement are skipped here and asked for one at a time afterwards.
    func playSelected() async {
        let cards = selectedOpen
        if cards.count == 1 { await play(cards[0]); return }
        let plain = cards.filter { !$0.needsMeasurement }
        var results: [CompleteResult] = []
        for t in plain {
            do {
                results.append(try await complete(t, value: nil))
                selectedCards.remove(t.id)
            } catch {
                show(error)
                break
            }
        }
        if !results.isEmpty {
            let pop = ScorePopData(chips: nil, mult: nil,
                                   score: results.reduce(0) { $0 + $1.play.score },
                                   label: results.count == 1 ? results[0].play.label : "\(results.count) cards",
                                   coins: results.reduce(0) { $0 + $1.play.coins })
            await finishPlays(results, pop: pop)
        }
        if let m = cards.first(where: { $0.needsMeasurement && selectedCards.contains($0.id) }) {
            measuring = m
        }
    }

    func play(_ task: TaskItem, value: Double? = nil) async {
        if task.needsMeasurement && value == nil {
            measuring = task
            return
        }
        do {
            let r = try await complete(task, value: value)
            selectedCards.remove(task.id)
            let pop = ScorePopData(chips: r.play.chips, mult: r.play.mult, score: r.play.score,
                                   label: r.play.label, coins: r.play.coins,
                                   steps: r.play.jokerSteps, baseChips: r.play.baseChips)
            await finishPlays([r], pop: pop)
            // A measured card picked with others: ask for the next one.
            if let m = selectedOpen.first(where: { $0.needsMeasurement && $0.id != task.id }) { measuring = m }
        } catch {
            show(error)
        }
    }

    private func complete(_ task: TaskItem, value: Double?) async throws -> CompleteResult {
        var body: [String: Any] = [:]
        if let value { body["value"] = value }
        let r: CompleteResult = try await api.send("POST", "/tasks/\(task.id)/complete", body: body)
        lastPlay = r.play
        return r
    }

    private func finishPlays(_ results: [CompleteResult], pop: ScorePopData) async {
        SoundBoard.shared.playHand(jokerTriggers: results.reduce(0) { $0 + $1.play.jokerSteps.count },
                                   xMult: Set(pop.steps.indices.filter { pop.steps[$0].isXMult }),
                                   streak: today?.score.blind.streak ?? 0,
                                   blindBeaten: results.contains { $0.blind.justBeaten == true })
        withAnimation(.spring(response: 0.4, dampingFraction: 0.7)) { scorePop = pop }
        var notes: [String] = []
        if let b = results.first(where: { $0.blind.justBeaten == true })?.blind { notes.append("Blind beaten! +$\(b.reward)") }
        for r in results {
            if let st = r.set, st.done < st.total { notes.append("Set \(st.done) of \(st.total) logged") }
            if (r.steelBonus ?? 0) > 0 { notes.append("Every set today: +$1") }
        }
        for r in results {
            if let pc = r.projectCleared { notes.append("Cleared \(pc.title ?? "project"): +$\(pc.reward)") }
            for b in r.newBadges ?? [] { notes.append("Badge: \(b.name)") }
        }
        if !notes.isEmpty { toast = Toast(text: notes.joined(separator: " · ")) }
        await refreshCore()
        history = (try? await api.get("/score/history?days=60")) ?? history
        if results.contains(where: { !($0.newBadges ?? []).isEmpty }) { badges = (try? await api.get("/badges")) ?? badges }
        evaluateUnlocks()
        // keep the pop up until its last trigger has landed
        try? await Task.sleep(for: .seconds(1.8 + SoundBoard.stepGap * Double(min(pop.steps.count, 12))))
        withAnimation(.easeOut(duration: 0.3)) { if scorePop?.id == pop.id { scorePop = nil } }
    }

    func reopen(_ taskId: Int) async {
        await run {
            try await self.api.call("POST", "/tasks/\(taskId)/reopen")
            await self.refreshCore()
            self.toast = Toast(text: "Undone. Coins refunded.")
        }
    }

    func moveToTop(_ id: Int) async {
        await run {
            try await self.api.call("POST", "/queue/move", body: ["id": id, "position": "top"])
            await self.refreshCore()
        }
    }

    func reorderQueue(_ ids: [Int]) async {
        await run {
            try await self.api.call("POST", "/queue/reorder", body: ["ids": ids])
            self.queue = try await self.api.get("/queue")
        }
    }

    func drop(_ task: TaskItem) async {
        await run { [weak self] in
            guard let self else { return }
            try await self.api.call("POST", "/tasks/\(task.id)/drop")
            await self.refreshCore()
            self.toast = Toast(text: "Dropped \u{201C}\(task.title)\u{201D}", undo: { [weak self] in
                await self?.restore(task.id)
            })
        }
    }

    func restore(_ id: Int) async {
        await run {
            try await self.api.call("POST", "/tasks/\(id)/restore")
            await self.refreshCore()
        }
    }

    func split(_ id: Int, titles: [String]) async {
        await run {
            try await self.api.call("POST", "/tasks/\(id)/split", body: ["titles": titles])
            await self.refreshCore()
        }
    }

    // MARK: - Projects

    func createProject(title: String, area: String?, due: Date?, inOrder: Bool, effort: Int, steps: [String]) async -> String? {
        var body: [String: Any] = ["title": title, "in_order": inOrder, "effort": effort, "steps": steps]
        if let area, !area.isEmpty { body["area"] = area }
        if let due { body["due_date"] = Dates.string(due) }
        do {
            try await api.call("POST", "/projects", body: body)
            await refreshCore()
            return nil
        } catch { return error.localizedDescription }
    }

    func addSteps(_ projectId: Int, steps: [String]) async {
        await run {
            try await self.api.call("POST", "/projects/\(projectId)/steps", body: ["steps": steps])
            await self.refreshCore()
        }
    }

    func reorderSteps(_ projectId: Int, ids: [Int]) async {
        await run {
            try await self.api.call("POST", "/projects/\(projectId)/steps/reorder", body: ["ids": ids])
            await self.refreshCore()
        }
    }

    func setProjectStatus(_ projectId: Int, _ status: String) async {
        await run {
            try await self.api.call("PATCH", "/projects/\(projectId)", body: ["status": status])
            await self.refreshCore()
        }
    }

    // MARK: - Goals

    func createGoal(title: String, weeks: Int, area: String?, metric: (name: String, unit: String, target: Double?)?, tests: Bool, tasks: [String],
                    habit: (cadence: String, target: Int, effort: Int)? = nil) async -> String? {
        var body: [String: Any] = ["title": title, "weeks": weeks]
        if let h = habit {
            body["cadence"] = h.cadence
            body["cadence_target"] = h.target
            body["habit_effort"] = h.effort
        }
        if let area, !area.isEmpty { body["area"] = area }
        if let m = metric {
            body["metric_name"] = m.name
            if !m.unit.isEmpty { body["metric_unit"] = m.unit }
            if let t = m.target { body["target_value"] = t }
            body["tests"] = tests
        }
        if !tasks.isEmpty { body["tasks"] = tasks }
        do {
            try await api.call("POST", "/goals/template", body: body)
            await refreshCore()
            return nil
        } catch { return error.localizedDescription }
    }

    func patchGoal(_ id: Int, _ body: [String: Any]) async {
        await run {
            try await self.api.call("PATCH", "/goals/\(id)", body: body)
            await self.refreshCore()
        }
    }

    func logMeasurement(_ goalId: Int, value: Double, label: String) async {
        await run {
            var body: [String: Any] = ["value": value]
            if !label.isEmpty { body["label"] = label }
            try await self.api.call("POST", "/goals/\(goalId)/measurements", body: body)
            await self.refreshCore()
        }
    }

    func checkIn(_ goal: Goal) async {
        do {
            let r: CheckinResult = try await api.send("POST", "/goals/\(goal.id)/checkin")
            lastPlay = r.play
            if let i = goals.firstIndex(where: { $0.id == goal.id }) { goals[i] = r.goal }
            let pop = ScorePopData(chips: r.play.chips, mult: r.play.mult, score: r.play.score, label: r.play.label, coins: r.play.coins,
                                   steps: r.play.jokerSteps, baseChips: r.play.baseChips)
            let asComplete = CompleteResult(blind: r.blind, coinsTotal: r.coinsTotal, dayTotal: r.dayTotal, newBadges: r.newBadges, play: r.play)
            await finishPlays([asComplete], pop: pop)
        } catch {
            show(error)
        }
    }

    func undoCheckIn(_ goal: Goal) async {
        await run {
            try await self.api.call("POST", "/goals/\(goal.id)/checkin/undo")
            await self.refreshCore()
            self.toast = Toast(text: "Check-in undone")
        }
    }

    // MARK: - Booster packs

    func buyPack(_ slot: Int) async {
        await run {
            try await self.api.call("POST", "/shop/packs/buy", body: ["slot": slot])
            self.shop = try await self.api.get("/shop")
            SoundBoard.shared.draw()
        }
    }

    /// Take a card from the open pack. Cards that need a task ask for one first.
    func choosePack(_ index: Int, _ option: PackOption, taskId: Int? = nil, sourceId: Int? = nil) async {
        if (option.needsTask ?? false) && taskId == nil {
            packTarget = (index, option)
            return
        }
        var body: [String: Any] = ["index": index]
        if let taskId { body["task_id"] = taskId }
        if let sourceId { body["source_id"] = sourceId }
        do {
            let r: PackChoice = try await api.send("POST", "/shop/pack/choose", body: body)
            packTarget = nil
            SoundBoard.shared.select()
            toast = Toast(text: r.message)
            shop = try await api.get("/shop")
            await refreshCore()
        } catch {
            show(error)
        }
    }

    func skipPack() async {
        await run {
            try await self.api.call("POST", "/shop/pack/skip")
            self.packTarget = nil
            self.shop = try await self.api.get("/shop")
        }
    }

    // MARK: - Shop and jokers

    func buy(_ slot: Int) async {
        await run {
            try await self.api.call("POST", "/shop/buy", body: ["slot": slot])
            self.shop = try await self.api.get("/shop")
            await self.refreshCore()
        }
    }

    func sell(_ slot: Int) async {
        await run {
            try await self.api.call("POST", "/shop/sell", body: ["slot": slot])
            self.shop = try await self.api.get("/shop")
            await self.refreshCore()
        }
    }

    func reroll() async {
        await run {
            try await self.api.call("POST", "/shop/reroll")
            self.shop = try await self.api.get("/shop")
        }
    }

    func reorderJokers(_ ids: [String]) async {
        await run {
            try await self.api.call("POST", "/jokers/reorder", body: ["order": ids])
            self.shop = try await self.api.get("/shop")
            await self.refreshCore()
        }
    }

    func setHandSize(_ n: Int) async {
        await run {
            try await self.api.call("POST", "/settings", body: ["hand_size": n])
            await self.refreshCore()
        }
    }
}

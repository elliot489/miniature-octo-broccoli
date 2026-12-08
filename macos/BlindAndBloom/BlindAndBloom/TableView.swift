import SwiftUI

struct TableView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            FeltBackground()

            GeometryReader { geo in
                ZStack(alignment: .topLeading) {
                    // Top left: jokers, once the shop has opened.
                    if store.isOpen(.shop) {
                        JokerStrip()
                            .padding(.leading, 56).padding(.top, 36)
                    }

                    // Hand, centred.
                    let top: CGFloat = store.isOpen(.shop) ? 240 : 130
                    VStack(spacing: 0) {
                        Spacer(minLength: top)
                        if store.openHand.isEmpty {
                            EmptyHand()
                        } else {
                            HandFan(width: geo.size.width, maxCardHeight: geo.size.height - top - 250)
                            HandActions().padding(.top, 28)
                        }
                        Spacer(minLength: 150)
                    }
                    .frame(width: geo.size.width, height: geo.size.height)

                    // Quick add: one line, bottom centre, between the played pile and the deck.
                    // Centred when there's room; at narrow widths it slides right so it never
                    // touches the played pile (56 + 230) and stays clear of the deck.
                    let qaLeft: CGFloat = 56 + 230 + 24
                    let qaRight: CGFloat = geo.size.width - 56 - 120 - 24
                    let qaWidth = max(200, min(340, qaRight - qaLeft))
                    QuickAdd(compact: true)
                        .frame(width: qaWidth)
                        .position(x: min(max(geo.size.width / 2, qaLeft + qaWidth / 2), qaRight - qaWidth / 2),
                                  y: geo.size.height - 52)

                    PlayedToday()
                        .frame(width: 230)
                        .position(x: 56 + 115, y: geo.size.height - 120)

                    Deck()
                        .position(x: geo.size.width - 56 - 60, y: geo.size.height - 110)

                    if let pop = store.scorePop {
                        ScorePop(result: pop)
                            .position(x: geo.size.width / 2, y: geo.size.height * 0.42)
                            .transition(.scale(scale: 0.6).combined(with: .opacity))
                            .allowsHitTesting(false)
                    }
                }
            }
        }
    }
}

// MARK: - Hand

struct HandFan: View {
    @Environment(AppStore.self) private var store
    var width: CGFloat
    var maxCardHeight: CGFloat

    var body: some View {
        let cards = store.openHand
        let n = cards.count
        let cardW = min(212, max(120, (width - 200) / CGFloat(max(n, 1)) + 14), max(120, (maxCardHeight - 40) / 1.38))
        HStack(spacing: -12) {
            ForEach(Array(cards.enumerated()), id: \.element.id) { i, task in
                let off = Double(i) - Double(n - 1) / 2
                let isSel = store.selectedCards.contains(task.id)
                PlayingCard(task: task, width: cardW, selected: isSel)
                    .rotationEffect(.degrees(off * 5.5), anchor: UnitPoint(x: 0.5, y: 1.2))
                    .offset(y: CGFloat(off * off) * 6)
                    .zIndex(isSel ? 10 + Double(i) : Double(i))
                    .onTapGesture(count: 2) { Task { await store.play(task) } }
                    .onTapGesture {
                        withAnimation(.spring(response: 0.3, dampingFraction: 0.7)) { store.toggleSelected(task.id) }
                    }
                    .accessibilityAddTraits(.isButton)
                    .accessibilityAddTraits(isSel ? .isSelected : [])
                    .accessibilityAction { store.toggleSelected(task.id) }
                    .accessibilityAction(named: "Play card") { Task { await store.play(task) } }
                    .contextMenu {
                        Button("Play card") { Task { await store.play(task) } }
                        Button("Return to queue") { Task { await store.returnCard(task.id) } }
                        Button("Select all cards") { store.selectAll() }
                        Divider()
                        Button("Drop") { Task { await store.drop(task) } }
                    }
            }
        }
        .frame(height: cardW * 1.38 + 60)
    }
}

struct PlayingCard: View {
    @Environment(\.theme) private var theme
    var task: TaskItem
    var width: CGFloat = 212
    var selected = false
    @State private var hover = false

    var subtitle: String? {
        var parts: [String] = []
        if let p = task.project {
            let short = p.split(separator: " ").first.map(String.init) ?? p
            parts.append(task.step != nil ? "\(short) · step \(task.step!)" : short)
        } else if let path = task.path, let last = path.last {
            parts.append(last)
        }
        if let due = Dates.friendly(task.dueDate) { parts.append("Due \(due)") }
        if task.needsMeasurement { parts.append("Records a measurement") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    var body: some View {
        let s = width / 212
        let inks = Wrappers.inks(task.enhancement, theme)
        let shape = RoundedRectangle(cornerRadius: 16 * s)
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4 * s) {
                    Text("\(task.baseChips)").font(theme.display(34 * s)).foregroundStyle(inks.chips)
                    Text(task.enhancement == "bonus" ? "CHIPS +30" : "CHIPS").font(.system(size: max(9, 11 * s), weight: .medium)).tracking(0.9).foregroundStyle(inks.muted)
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 4 * s) {
                    if let e = task.enhancement {
                        ArtImage(image: Art.icon(e, theme)).frame(width: 26 * s, height: 26 * s)
                            .help("\(Wrappers.enhancementName(e)): \(Wrappers.enhancementRule(e))")
                    }
                    if let a = task.area {
                        Text(a).font(.system(size: max(10, 12 * s))).foregroundStyle(inks.muted)
                    }
                }
                .padding(.trailing, task.enhancement == "bonus" ? 10 * s : 0)
            }
            Spacer(minLength: 8)
            if task.hasSets {
                VStack(alignment: .leading, spacing: 5 * s) {
                    Text("SET \(task.nextSet) OF \(task.sets)" + (task.enhancement == "steel" ? " · +\(task.nextSet) MULT" : ""))
                        .font(.system(size: max(8, 10 * s), weight: .bold)).tracking(1).foregroundStyle(inks.muted)
                    SetPips(done: task.setsDone ?? 0, total: task.sets, ink: inks.ink, size: 11 * s)
                }
                .padding(.bottom, 10 * s)
            }
            Text(task.title)
                .font(theme.heading(22 * s))
                .foregroundStyle(inks.ink)
                .lineLimit(4)
                .minimumScaleFactor(0.7)
                .fixedSize(horizontal: false, vertical: true)
            if let sub = subtitle {
                Text(sub).font(.system(size: max(10, 12 * s))).foregroundStyle(inks.muted).padding(.top, 6).lineLimit(2)
            }
            if let e = task.enhancement {
                WrapperStrip(key: e, text: "\(Wrappers.enhancementName(e)) · \(Wrappers.enhancementBuff(e))", scale: s).padding(.top, 10 * s)
            } else if let e = task.edition {
                WrapperStrip(key: e, text: "\(Wrappers.enhancementName(e)) · \(Wrappers.editionBuff(e))", scale: s).padding(.top, 10 * s)
            }
        }
        .padding(18 * s)
        .frame(width: width, height: width * 1.38)
        .background(
            CardFace(enhancement: task.enhancement, radius: 16 * s)
                .shadow(color: .black.opacity(0.45), radius: 18, y: 16)
        )
        .overlay(EditionOverlay(edition: task.edition == "ghost" ? nil : task.edition, radius: 16 * s))
        .colorInvertIf(task.edition == "ghost")
        .overlay(EditionOverlay(edition: task.edition == "ghost" ? "ghost" : nil, radius: 16 * s))
        .overlay(
            shape.strokeBorder(selected ? theme.accent : Color.black.opacity(0.06), lineWidth: selected ? 3 : 1)
        )
        .help(helpText)
        .offset(y: selected ? -34 : (hover ? -10 : 0))
        .onHover { h in withAnimation(.easeOut(duration: 0.15)) { hover = h } }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityHint("Click to select, double-click to play")
    }

    var helpText: String {
        var parts: [String] = []
        if let e = task.enhancement { parts.append("\(Wrappers.enhancementName(e)): \(Wrappers.enhancementRule(e))") }
        if let e = task.edition { parts.append("\(Wrappers.enhancementName(e)) edition: \(Wrappers.editionBuff(e))") }
        return parts.joined(separator: "\n")
    }
}

struct HandActions: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let n = store.selectedOpen.count
        let all = n == store.openHand.count && n > 0
        HStack(spacing: 12) {
            Button {
                if all { store.selectedCards = [] } else { store.selectAll() }
            } label: {
                Text(all ? "Clear" : "Select all").font(.system(size: 13, weight: .medium))
                    .foregroundStyle(theme.dim)
                    .padding(.horizontal, 14).padding(.vertical, 14)
            }
            .buttonStyle(.plain)
            .keyboardShortcut("a", modifiers: [.command, .shift])
            .help("Select every card in the hand (Shift-Command-A)")

            Button {
                Task { await store.returnSelected() }
            } label: {
                Text(n > 1 ? "Return \(n)" : "Return").font(.system(size: 15, weight: .semibold))
                    .padding(.horizontal, 34).padding(.vertical, 14)
                    .background(RoundedRectangle(cornerRadius: 12).fill(theme.secondary))
            }
            .buttonStyle(.plain)
            .disabled(n == 0)
            .opacity(n == 0 ? 0.5 : 1)

            Button {
                Task { await store.playSelected() }
            } label: {
                Text(n > 1 ? "Play \(n) cards" : "Play card").font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(theme.accentInk)
                    .padding(.horizontal, 34).padding(.vertical, 14)
                    .background(RoundedRectangle(cornerRadius: 12).fill(theme.accent))
            }
            .buttonStyle(.plain)
            .keyboardShortcut(.return, modifiers: [])
            .disabled(n == 0)
            .opacity(n == 0 ? 0.5 : 1)
        }
    }
}

struct EmptyHand: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(spacing: 16) {
            Text(store.today?.hand.isEmpty == false ? "Hand cleared" : "Draw your hand")
                .font(theme.heading(34))
            Text(store.queueCount == 0
                 ? "Your queue is empty. Add a task above, then draw."
                 : "\(store.queueCount) in the queue. Draw up to \(store.today?.handSize ?? 5) cards for today.")
                .foregroundStyle(theme.dim)
            if store.queueCount > 0 {
                Button { Task { await store.draw() } } label: {
                    Text("Draw a hand").font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(theme.accentInk)
                        .padding(.horizontal, 34).padding(.vertical, 14)
                        .background(RoundedRectangle(cornerRadius: 12).fill(theme.accent))
                }
                .buttonStyle(.plain)
            }
        }
        .frame(height: 380)
    }
}

// MARK: - Around the table

struct JokerStrip: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let jokers = store.today?.jokers ?? []
        VStack(alignment: .leading, spacing: 12) {
            Label2(jokers.count > 1 ? "Jokers · fire left to right" : "Jokers")
            HStack(alignment: .bottom, spacing: 18) {
                ForEach(jokers, id: \.self) { j in
                    JokerCard(joker: j)
                }
                if jokers.count < 5 {
                    Text(store.today?.score.blind.beaten == true
                         ? "Spend your coins in the Shop"
                         : "Shop restocks after you beat today's blind")
                        .font(.system(size: 12))
                        .multilineTextAlignment(.center)
                        .foregroundStyle(theme.dim.opacity(0.7))
                        .padding(12)
                        .frame(width: 130, height: 176)
                        .background(RoundedRectangle(cornerRadius: 14).strokeBorder(theme.dash, style: StrokeStyle(lineWidth: 1.5, dash: [5, 4])))
                        .onTapGesture { store.tab = .shop }
                }
            }
        }
    }
}

struct JokerCard: View {
    @Environment(\.theme) private var theme
    var joker: Joker
    var width: CGFloat = 130

    var rarityColor: Color {
        switch joker.rarity {
        case "uncommon": return Color(hex: "#3fae6a")
        case "rare": return theme.mult
        case "legendary": return theme.gold
        default: return theme.chips
        }
    }

    var body: some View {
        let s = width / 130
        let shape = RoundedRectangle(cornerRadius: 14 * s)
        VStack(spacing: 0) {
            ArtImage(image: Art.joker(joker.id, theme))
                .padding(6 * s)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(RoundedRectangle(cornerRadius: 8 * s).fill(theme.paper2.opacity(0.9))
                    .overlay(RoundedRectangle(cornerRadius: 8 * s).fill(rarityColor.opacity(0.10))))
            Text(joker.name).font(theme.heading(15 * s)).lineLimit(1).minimumScaleFactor(0.6)
                .padding(.top, 6 * s)
            Text(joker.description).font(.system(size: max(8, 10 * s))).foregroundStyle(theme.muted)
                .multilineTextAlignment(.center)
                .lineLimit(2)
                .minimumScaleFactor(0.75)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 2 * s)
            if let e = joker.edition {
                WrapperStrip(key: e, text: "\(Wrappers.enhancementName(e)) · \(Wrappers.editionBuff(e))", scale: s * 0.8)
                    .padding(.top, 4 * s)
            }
        }
        .foregroundStyle(theme.cardInk)
        .padding(8 * s)
        .frame(width: width, height: width * 1.35)
        .background(shape
            .fill(LinearGradient(colors: [theme.paper1, theme.paper2], startPoint: .top, endPoint: .bottom))
            .shadow(color: .black.opacity(0.5), radius: 12, y: 10))
        .overlay(shape.inset(by: 3 * s).stroke(rarityColor, lineWidth: 1.5))
        .overlay(EditionOverlay(edition: joker.edition == "ghost" ? nil : joker.edition, radius: 14 * s))
        .colorInvertIf(joker.edition == "ghost")
        .overlay(EditionOverlay(edition: joker.edition == "ghost" ? "ghost" : nil, radius: 14 * s))
        .help("\(joker.name) (\(joker.rarity)): \(joker.description)" + (joker.edition.map { " · \(Wrappers.enhancementName($0)): \(Wrappers.editionBuff($0))" } ?? ""))
    }
}

extension View {
    /// Ghost edition: the card's colours invert.
    @ViewBuilder func colorInvertIf(_ on: Bool) -> some View {
        if on { self.colorInvert() } else { self }
    }
}

struct TableSidePanel: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            let active = store.today?.projects ?? []
            if store.isOpen(.projects) && !active.isEmpty {
                Label2("Projects").padding(.bottom, 4)
                ForEach(active.prefix(4)) { p in
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(p.title).font(.system(size: 14)).lineLimit(1)
                            Spacer()
                            Text("\(p.stepsDone ?? 0)/\(p.stepsTotal ?? 0)").font(.system(size: 14)).foregroundStyle(theme.dim)
                        }
                        StepPips(done: p.stepsDone ?? 0, total: p.stepsTotal ?? 0)
                    }
                    .padding(.top, 10)
                    .contentShape(Rectangle())
                    .onTapGesture { store.tab = .plan }
                }
            }

            let goals = store.goals.filter { $0.status == "active" }
            if !goals.isEmpty {
                Label2("Goals").padding(.top, active.isEmpty || !store.isOpen(.projects) ? 0 : 26).padding(.bottom, 4)
                ForEach(goals.sorted { ($0.isHabit ? 0 : 1) < ($1.isHabit ? 0 : 1) }.prefix(4)) { g in
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(g.title).font(.system(size: 14)).lineLimit(1)
                            Spacer()
                            Text(g.daysLeft.map { "\($0)d left" } ?? "").font(.system(size: 14)).foregroundStyle(theme.dim)
                        }
                        if let h = g.habit {
                            HabitRow(goal: g, habit: h, compact: true)
                        } else {
                            ProgressBar(value: Double(g.progress?.tasksDone ?? 0) / Double(max(1, g.progress?.tasksTotal ?? 0)),
                                        color: theme.gold)
                        }
                    }
                    .padding(.top, 10)
                    .contentShape(Rectangle())
                    .onTapGesture { store.tab = .plan }
                }
            }

            if let hint = store.nextUnlockHint {
                (Text(hint.lead).foregroundColor(theme.gold) + Text(hint.rest).foregroundColor(theme.dim))
                    .font(.system(size: 13))
                    .padding(.top, 22)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

struct StepPips: View {
    @Environment(\.theme) private var theme
    var done: Int
    var total: Int
    var body: some View {
        HStack(spacing: 4) {
            ForEach(0..<max(total, 1), id: \.self) { i in
                Capsule()
                    .fill(i < done ? theme.gold : (i == done ? theme.gold.opacity(0.45) : theme.ink.opacity(0.12)))
                    .frame(height: 4)
            }
        }
    }
}

struct ProgressBar: View {
    @Environment(\.theme) private var theme
    var value: Double
    var color: Color
    var height: CGFloat = 4
    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(theme.ink.opacity(0.12))
                Capsule().fill(color).frame(width: max(0, geo.size.width * min(1, max(0, value))))
            }
        }
        .frame(height: height)
    }
}

struct PlayedToday: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var hovered: Int?

    var body: some View {
        let plays = Array((store.today?.score.plays ?? []).suffix(5).reversed())
        VStack(alignment: .leading, spacing: 8) {
            if !plays.isEmpty {
                Label2("Played today")
                ForEach(plays) { p in
                    HStack {
                        Text(p.label).strikethrough(color: theme.dim.opacity(0.5)).foregroundStyle(theme.dim).lineLimit(1)
                        Spacer()
                        if hovered == p.id, p.kind == "task", let ref = p.refId {
                            Button("Undo") { Task { await store.reopen(ref) } }
                                .buttonStyle(.plain).foregroundStyle(theme.accent)
                        } else {
                            Text(Num.score(p.score)).font(theme.heading(15))
                        }
                    }
                    .font(.system(size: 14))
                    .onHover { h in hovered = h ? p.id : (hovered == p.id ? nil : hovered) }
                }
            }
        }
        .frame(maxHeight: 180, alignment: .bottom)
    }
}

struct Deck: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let n = store.queueCount
        let room = (store.today?.handSize ?? 5) - store.openHand.count
        VStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 12).fill(theme.deck2).offset(x: 8, y: 8)
                RoundedRectangle(cornerRadius: 12).fill(theme.deck2.opacity(0.8)).offset(x: 4, y: 4)
                RoundedRectangle(cornerRadius: 12)
                    .fill(theme.deck)
                    .overlay(
                        Stripes().stroke(Color.black.opacity(0.12), lineWidth: 6).clipShape(RoundedRectangle(cornerRadius: 12))
                    )
                Text("\(n)").font(theme.display(36)).foregroundStyle(.white.opacity(0.3))
            }
            .frame(width: 96, height: 132)
            .shadow(color: .black.opacity(0.5), radius: 14, y: 10)
            // The stacked layers and shadow sit outside the frame; keep the label clear of them.
            .padding(.bottom, 14)
            Text(n == 0 ? "Queue empty" : (room > 0 ? "Draw · \(n) in queue" : "\(n) in queue"))
                .font(.system(size: 13)).foregroundStyle(theme.dim)
        }
        .contentShape(Rectangle())
        .onTapGesture { if n > 0 && room > 0 { Task { await store.draw() } } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { if n > 0 && room > 0 { Task { await store.draw() } } }
        .help(room > 0 ? "Draw up to \(room) card\(room == 1 ? "" : "s") from the top of the queue" : "Your hand is full")
    }
}

struct Stripes: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        var x: CGFloat = -rect.height
        while x < rect.width {
            p.move(to: CGPoint(x: x, y: rect.height))
            p.addLine(to: CGPoint(x: x + rect.height, y: 0))
            x += 12
        }
        return p
    }
}

struct ScorePop: View {
    @Environment(\.theme) private var theme
    var result: ScorePopData

    func fmt(_ v: Double) -> String { v == v.rounded() ? String(Int(v)) : String(format: "%.1f", v) }

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 14) {
                if let chips = result.chips, let mult = result.mult {
                    Text(fmt(chips)).foregroundStyle(theme.chipsLight)
                    Text("×").foregroundStyle(theme.dim)
                    Text(fmt(mult)).foregroundStyle(theme.multLight)
                    Text("=").foregroundStyle(theme.dim)
                }
                Text("+" + Num.score(result.score))
            }
            .font(theme.display(64))
            .lineLimit(1)
            Text(result.label).font(.system(size: 15)).foregroundStyle(theme.dim)
            if result.coins > 0 {
                Text("+$\(result.coins)").font(theme.display(24)).foregroundStyle(theme.gold)
            }
        }
        .padding(.horizontal, 40).padding(.vertical, 26)
        .background(RoundedRectangle(cornerRadius: 24).fill(theme.rail.opacity(0.92)).shadow(radius: 30, y: 16))
    }
}

// MARK: - Quick add

/// One-line add: title, effort pips (labelled by chips) and an optional area.
struct QuickAdd: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var compact = false
    @State private var title = ""
    @State private var effort = 2
    @State private var area = ""
    @State private var busy = false
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "plus").foregroundStyle(theme.dim)
            TextField("Add to the queue…", text: $title)
                .textFieldStyle(.plain)
                .font(.system(size: 14))
                .focused($focused)
                .onSubmit(submit)
            if focused || !title.isEmpty || !compact {
                EffortPips(effort: $effort)
                if !store.areas.isEmpty {
                    Menu(area.isEmpty ? "Area" : area) {
                        Button("None") { area = "" }
                        ForEach(store.areas.filter { ($0.archived ?? 0) == 0 }) { a in
                            Button(a.name) { area = a.name }
                        }
                    }
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                    .font(.system(size: 12))
                }
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 10)
        .background(RoundedRectangle(cornerRadius: 12).fill(theme.secondary))
        .disabled(busy)
    }

    func submit() {
        let t = title.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return }
        busy = true
        Task {
            if await store.addTask(title: t, effort: effort, area: area) {
                title = ""
                store.toast = Toast(text: "Added to the end of the queue")
            }
            busy = false
            focused = true
        }
    }
}

struct EffortPips: View {
    @Environment(\.theme) private var theme
    @Binding var effort: Int

    var body: some View {
        HStack(spacing: 3) {
            ForEach(1...5, id: \.self) { i in
                Circle()
                    .fill(i <= effort ? theme.chips : theme.ink.opacity(0.2))
                    .frame(width: 9, height: 9)
                    .contentShape(Rectangle().inset(by: -3))
                    .onTapGesture { effort = i }
            }
            Text("\(Scoring.baseChips(effort))").font(.system(size: 11, weight: .semibold)).foregroundStyle(theme.chipsLight)
                .frame(width: 20, alignment: .leading)
        }
        .help("Effort \(effort): \(Scoring.baseChips(effort)) chips")
        .accessibilityElement()
        .accessibilityLabel("Effort")
        .accessibilityValue("\(effort), \(Scoring.baseChips(effort)) chips")
        .accessibilityAdjustableAction { dir in
            switch dir {
            case .increment: effort = min(5, effort + 1)
            case .decrement: effort = max(1, effort - 1)
            @unknown default: break
            }
        }
    }
}

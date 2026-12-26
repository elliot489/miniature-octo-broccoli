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
                    let qaRight: CGFloat = geo.size.width - 56 - 120 - 24 - 110 - 24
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

                    ReturnedPile()
                        .position(x: geo.size.width - 56 - 120 - 24 - 55, y: geo.size.height - 110)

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

    @State private var hovered: Int?

    /// Card width, gap between neighbours (negative once they overlap) and tilt per card.
    /// Up to about seven cards sit side by side; past that they bunch up to stay on the table,
    /// and the fan flattens so twenty cards still fit.
    static func layout(n: Int, width: CGFloat, maxCardHeight: CGFloat) -> (cardW: CGFloat, spacing: CGFloat, tilt: Double, room: CGFloat) {
        let half = max(1, Double(n - 1) / 2)
        let tilt = min(5.5, 16 / half)
        let byHeight = max(120, (maxCardHeight - 40) / 1.38)
        var cardW = min(212, byHeight, max(150, (width - 160) / CGFloat(max(n, 1)) + 12))
        // rotating about a point below the card swings the outer cards out by about this much
        let swing = { (w: CGFloat) in 0.75 * w * 1.38 * CGFloat(sin(tilt * half * .pi / 180)) }
        var room = max(320, width - 120 - 2 * swing(cardW))
        cardW = min(cardW, max(150, room / CGFloat(max(n, 1)) + 12))
        room = max(320, width - 120 - 2 * swing(cardW))
        guard n > 1 else { return (cardW, 0, tilt, room) }
        let fits = (room - cardW) / CGFloat(n - 1) - cardW
        return (cardW, min(-12, fits), tilt, room)
    }

    @State private var dragging: Int?
    @State private var dragX: CGFloat = 0

    var body: some View {
        let cards = store.tableHand
        let n = cards.count
        let (cardW, spacing, tilt, _) = Self.layout(n: n, width: width, maxCardHeight: maxCardHeight)
        let step = cardW + spacing
        let half = max(1, Double(n - 1) / 2)
        let drop = min(6, 48 / (half * half))
        HStack(spacing: spacing) {
            ForEach(Array(cards.enumerated()), id: \.element.id) { i, task in
                let off = Double(i) - Double(n - 1) / 2
                let isSel = store.selectedCards.contains(task.id)
                let isDragged = dragging == task.id
                // Hover only changes stacking, never the card's shape or place: moving a hovered
                // card can slide it out from under the pointer, which ends the hover and
                // flickers at the ends of the fan. Only a dragged card straightens.
                let angle = isDragged ? 0 : off * tilt
                PlayingCard(task: task, width: cardW, selected: isSel, liftOnHover: false)
                    .rotationEffect(.degrees(angle), anchor: UnitPoint(x: 0.5, y: 1.2))
                    // the click area is the card as drawn: lifted if selected, then tilted about
                    // the same point, so its edges match what the pointer sees across the fan
                    .contentShape(CardHitShape(lift: isSel ? 34 : 0, radians: angle * .pi / 180))
                    .offset(x: isDragged ? dragX : 0, y: isDragged ? -20 : CGFloat(off * off * drop))
                    // cards stack left to right; the hovered one comes to the front. Hover is
                    // worked out from the left-to-right stack (below), so the card to the
                    // right of a raised one still takes over as soon as the pointer reaches
                    // its strip, and what you see in front is what a click picks
                    .zIndex(isDragged ? 9000 : (hovered == task.id ? 5000 : Double(i)))
                    .gesture(
                        DragGesture(minimumDistance: 6)
                            .onChanged { v in
                                dragging = task.id
                                dragX = v.translation.width
                            }
                            .onEnded { v in
                                let target = i + Int((v.translation.width / max(step, 8)).rounded())
                                withAnimation(.spring(response: 0.3, dampingFraction: 0.8)) {
                                    store.moveCard(task.id, to: target)
                                    dragging = nil
                                    dragX = 0
                                }
                            }
                    )
                    .onTapGesture(count: 2) { Task { await store.play(task) } }
                    .onTapGesture {
                        withAnimation(.spring(response: 0.3, dampingFraction: 0.7)) { store.toggleSelected(task.id) }
                    }
                    .accessibilityAddTraits(.isButton)
                    .accessibilityAddTraits(isSel ? .isSelected : [])
                    .accessibilityAction { store.toggleSelected(task.id) }
                    .accessibilityAction(named: "Play card") { Task { await store.play(task) } }
                    .accessibilityAction(named: "Move left") { store.moveCard(task.id, to: i - 1) }
                    .accessibilityAction(named: "Move right") { store.moveCard(task.id, to: i + 1) }
                    .contextMenu {
                        Button("Play card") { Task { await store.play(task) } }
                        Button("Return to pile") { Task { await store.returnCard(task.id) } }
                        Button("Select all cards") { store.selectAll() }
                        Divider()
                        Button("Drop") { Task { await store.drop(task) } }
                    }
            }
        }
        // Hover is worked out here from each card's drawn outline. A per-card onHover uses
        // the card's untilted layout box, which at the steeply tilted ends of the fan sits
        // well left of the card you see. The padding covers the tilted ends.
        .padding(.horizontal, 120).padding(.vertical, 60)
        .contentShape(Rectangle())
        .onContinuousHover(coordinateSpace: .local) { phase in
            var hit: Int?
            if case .active(let local) = phase, dragging == nil {
                // local is measured from the padded box; the cards start 120 in and 60 down
                let p = CGPoint(x: local.x - 120, y: local.y - 60)
                let h = cardW * 1.38
                for i in stride(from: n - 1, through: 0, by: -1) {
                    let off = Double(i) - Double(n - 1) / 2
                    let rect = CGRect(x: CGFloat(i) * step, y: 0, width: cardW, height: h)
                    let lift: CGFloat = store.selectedCards.contains(cards[i].id) ? 34 : 0
                    let path = CardHitShape(lift: lift, radians: off * tilt * .pi / 180).path(in: rect)
                        .offsetBy(dx: 0, dy: CGFloat(off * off * drop))
                    if path.contains(p) { hit = cards[i].id; break }
                }
            }
            if hit != hovered { withAnimation(.easeOut(duration: 0.12)) { hovered = hit } }
        }
        .padding(.horizontal, -120).padding(.vertical, -60)
        .frame(height: cardW * 1.38 + 60 + CGFloat(half * half * drop) * 0.5)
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
            Text(store.deckCount == 0
                 ? "Your deck is empty. Add a task below, or draw a scheduled one from Plan."
                 : "\(store.deckCount) in the deck. Draw a hand of \(store.today?.handSize ?? 5), or click the deck for one card at a time.")
                .foregroundStyle(theme.dim)
            if store.deckCount > 0 {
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
        let n = store.deckCount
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
            Text(n == 0 ? "Deck empty" : "Draw · \(n) in deck")
                .font(.system(size: 13)).foregroundStyle(theme.dim)
        }
        .contentShape(Rectangle())
        .onTapGesture { if n > 0 { Task { await store.drawOne() } } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityLabel("Deck, \(n) cards")
        .accessibilityAction { if n > 0 { Task { await store.drawOne() } } }
        .help(n > 0 ? "Draw one card from the top of the deck" : "Nothing left to draw. Scheduled tasks wait on the Plan page.")
    }
}

/// Cards sent back from the hand. They stay out of the deck until this pile is clicked,
/// which shuffles them back in at the bottom.
struct ReturnedPile: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let pile = store.returnedPile
        let n = pile.count
        VStack(spacing: 12) {
            ZStack {
                if n == 0 {
                    RoundedRectangle(cornerRadius: 12)
                        .strokeBorder(theme.dash, style: StrokeStyle(lineWidth: 1.5, dash: [5, 4]))
                } else {
                    ForEach(0..<min(n, 3), id: \.self) { k in
                        RoundedRectangle(cornerRadius: 12)
                            .fill(LinearGradient(colors: [theme.paper1, theme.paper2], startPoint: .top, endPoint: .bottom))
                            .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.black.opacity(0.08)))
                            .rotationEffect(.degrees(Double(k) * -4 + 4))
                            .offset(x: CGFloat(k) * 3, y: CGFloat(k) * 3)
                    }
                    if let top = pile.last {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("\(top.baseChips)").font(theme.display(20)).foregroundStyle(theme.chips)
                            Spacer(minLength: 0)
                            Text(top.title).font(theme.heading(12)).foregroundStyle(theme.cardInk)
                                .lineLimit(4).minimumScaleFactor(0.7)
                        }
                        .padding(9)
                        .frame(width: 86, height: 118, alignment: .topLeading)
                    }
                }
            }
            .frame(width: 86, height: 118)
            .shadow(color: .black.opacity(n == 0 ? 0 : 0.4), radius: 10, y: 8)
            .padding(.bottom, 14)
            Text(n == 0 ? "Returned" : "Returned · \(n)")
                .font(.system(size: 13)).foregroundStyle(theme.dim)
        }
        .contentShape(Rectangle())
        .onTapGesture { Task { await store.returnPileToDeck() } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityLabel("Returned pile, \(n) cards")
        .accessibilityAction { Task { await store.returnPileToDeck() } }
        .help(n == 0 ? "Cards you return from the hand wait here, out of the deck"
                     : "Shuffle \(n) returned card\(n == 1 ? "" : "s") back into the bottom of the deck")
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
    @State private var when: Date?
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
                WhenMenu(date: $when)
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
            if await store.addTask(title: t, effort: effort, area: area, scheduled: when) {
                title = ""
                if let when, Calendar.current.isDateInToday(when) {
                    store.toast = Toast(text: "Scheduled for today: dealt into your hand")
                } else if let when {
                    store.toast = Toast(text: "Scheduled for \(Dates.friendly(Dates.string(when)) ?? Dates.string(when)). Find it on the Plan page")
                } else {
                    store.toast = Toast(text: "Added to the bottom of the deck")
                }
                when = nil
            }
            busy = false
            focused = true
        }
    }
}

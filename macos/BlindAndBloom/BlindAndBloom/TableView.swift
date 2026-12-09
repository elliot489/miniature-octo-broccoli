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
                    // cards stack left to right, so every card's left strip stays clickable;
                    // the hovered card is drawn again on top by the overlay below, which
                    // takes no clicks, so it never blocks the card to its right
                    .zIndex(isDragged ? 9000 : Double(i))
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
        .coordinateSpace(name: "fan")
        .overlay {
            // The hovered card, drawn in front so it can be read. Hit testing ignores it, so
            // the pointer still reaches the strip of the card on its right.
            if let h = hovered, dragging == nil, let i = cards.firstIndex(where: { $0.id == h }) {
                let off = Double(i) - Double(n - 1) / 2
                let hStackW = CGFloat(n) * cardW + CGFloat(max(0, n - 1)) * spacing
                PlayingCard(task: cards[i], width: cardW, selected: store.selectedCards.contains(h), liftOnHover: false)
                    .rotationEffect(.degrees(off * tilt), anchor: UnitPoint(x: 0.5, y: 1.2))
                    .offset(x: CGFloat(i) * step + cardW / 2 - hStackW / 2, y: CGFloat(off * off * drop))
                    .allowsHitTesting(false)
            }
        }
        // Hover is worked out here from each card's drawn outline. A per-card onHover uses
        // the card's untilted layout box, which at the steeply tilted ends of the fan sits
        // well left of the card you see. The padding covers the tilted ends.
        .padding(.horizontal, 120).padding(.vertical, 60)
        .contentShape(Rectangle())
        .onContinuousHover(coordinateSpace: .named("fan")) { phase in
            var hit: Int?
            if case .active(let p) = phase, dragging == nil {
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

/// A card's face in the hand: its frame raised by `lift`, then turned by `radians` about the
/// point the fan turns cards around (centre, 1.2 card heights down).
struct CardHitShape: Shape {
    var lift: CGFloat
    var radians: Double

    func path(in rect: CGRect) -> Path {
        let anchor = CGPoint(x: rect.midX, y: rect.minY + rect.height * 1.2)
        let t = CGAffineTransform(translationX: anchor.x, y: anchor.y)
            .rotated(by: radians)
            .translatedBy(x: -anchor.x, y: -anchor.y)
        return Path(roundedRect: rect.offsetBy(dx: 0, dy: -lift), cornerRadius: rect.width * 16 / 212)
            .applying(t)
    }
}

struct PlayingCard: View {
    @Environment(\.theme) private var theme
    var task: TaskItem
    var width: CGFloat = 212
    var selected = false
    /// Rise a little under the pointer. Off in the fanned hand, where it would flicker.
    var liftOnHover = true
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
                // in the fan the shadow stays tight, so a card in front doesn't seem to
                // spread over its neighbours
                .shadow(color: .black.opacity(liftOnHover ? 0.45 : 0.35), radius: liftOnHover ? 18 : 8, y: liftOnHover ? 16 : 5)
        )
        .overlay(EditionOverlay(edition: task.edition == "ghost" ? nil : task.edition, radius: 16 * s))
        .colorInvertIf(task.edition == "ghost")
        .overlay(EditionOverlay(edition: task.edition == "ghost" ? "ghost" : nil, radius: 16 * s))
        .overlay(
            shape.strokeBorder(selected ? theme.accent : Color.black.opacity(0.06), lineWidth: selected ? 3 : 1)
        )
        .help(helpText)
        // the click area is the card's face, set before the lift so it moves with the card;
        // after .offset it would stay at the resting spot and catch clicks meant for the
        // cards below a lifted one
        .contentShape(RoundedRectangle(cornerRadius: 16 * s))
        .offset(y: selected ? -34 : (hover && liftOnHover ? -10 : 0))
        .onHover { h in withAnimation(.easeOut(duration: 0.15)) { hover = h } }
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
    /// How many trace steps have landed so far (each lands on its joker note).
    @State private var shown = 0
    @State private var punch = false
    @State private var done = false

    private var steps: [TraceStep] { Array(result.steps.prefix(12)) }
    private var finished: Bool { done || steps.isEmpty || result.chips == nil }
    private var chipsNow: Double? {
        guard result.chips != nil else { return nil }
        if finished { return result.chips }
        return shown == 0 ? (result.baseChips ?? steps[0].chips) : steps[shown - 1].chips
    }
    private var multNow: Double? {
        guard result.mult != nil else { return nil }
        if finished { return result.mult }
        return shown == 0 ? 1 : steps[shown - 1].mult
    }
    private var current: TraceStep? { shown > 0 && shown <= steps.count ? steps[shown - 1] : nil }

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 14) {
                if let chips = chipsNow, let mult = multNow {
                    Text(Num.big(chips)).foregroundStyle(theme.chipsLight)
                        .contentTransition(.numericText())
                    Text("×").foregroundStyle(theme.dim)
                    Text(Num.big(mult)).foregroundStyle(theme.multLight)
                        .contentTransition(.numericText())
                        .scaleEffect(punch ? 1.35 : 1)
                    if finished { Text("=").foregroundStyle(theme.dim) }
                }
                if finished {
                    Text("+" + Num.score(result.score))
                        .transition(.scale(scale: 0.5).combined(with: .opacity))
                }
            }
            .font(theme.display(64))
            .lineLimit(1)
            .minimumScaleFactor(0.4)
            if let st = current, !finished {
                trigger(st).id(shown).transition(.scale(scale: 0.7).combined(with: .opacity))
            } else {
                Text(result.label).font(.system(size: 15)).foregroundStyle(theme.dim)
            }
            if result.coins > 0 && finished {
                Text("+$\(result.coins)").font(theme.display(24)).foregroundStyle(theme.gold)
            }
        }
        .padding(.horizontal, 40).padding(.vertical, 26)
        .background(RoundedRectangle(cornerRadius: 24).fill(theme.rail.opacity(0.92)).shadow(radius: 30, y: 16))
        .task(id: result.id) { await reveal() }
    }

    /// One trigger: the joker's name and what it did. xMult gets the Balatro treatment: a solid
    /// mult-coloured tag and a punch on the mult number.
    @ViewBuilder func trigger(_ st: TraceStep) -> some View {
        HStack(spacing: 8) {
            Text(st.name).font(.system(size: 15, weight: .semibold))
            if st.isXMult {
                Text(st.label.uppercased())
                    .font(theme.display(20))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 10).padding(.vertical, 3)
                    .background(Capsule().fill(theme.mult))
            } else {
                Text(st.label).font(.system(size: 15))
                    .foregroundStyle(st.label.contains("Chips") ? theme.chipsLight : st.label.contains("Mult") ? theme.multLight : theme.gold)
            }
        }
        .foregroundStyle(theme.dim)
    }

    private func reveal() async {
        guard result.chips != nil, !steps.isEmpty else { done = true; return }
        shown = 0
        done = false
        try? await Task.sleep(for: .seconds(SoundBoard.firstStep))
        for i in steps.indices {
            if Task.isCancelled { return }
            withAnimation(.spring(response: 0.18, dampingFraction: 0.6)) {
                shown = i + 1
                punch = steps[i].isXMult
            }
            if steps[i].isXMult {
                try? await Task.sleep(for: .seconds(0.08))
                withAnimation(.spring(response: 0.25, dampingFraction: 0.5)) { punch = false }
                try? await Task.sleep(for: .seconds(SoundBoard.stepGap - 0.08))
            } else {
                try? await Task.sleep(for: .seconds(SoundBoard.stepGap))
            }
        }
        withAnimation(.spring(response: 0.3, dampingFraction: 0.6)) { done = true }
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

/// Pick the day a task is for: anytime (in the deck), today (dealt now), tomorrow, next week,
/// or a date from a calendar.
struct WhenMenu: View {
    @Environment(\.theme) private var theme
    @Binding var date: Date?
    @State private var picking = false
    @State private var picked = Date()

    var label: String {
        guard let date else { return "Anytime" }
        let s = Dates.friendly(Dates.string(date)) ?? Dates.string(date)
        return s.prefix(1).uppercased() + s.dropFirst()
    }

    var body: some View {
        Menu {
            Button("Anytime (in the deck)") { date = nil }
            Divider()
            Button("Today") { date = Calendar.current.startOfDay(for: Date()) }
            Button("Tomorrow") { date = Calendar.current.date(byAdding: .day, value: 1, to: Calendar.current.startOfDay(for: Date())) }
            Button("Next week") { date = Dates.nextMonday }
            Button("Pick a date…") { picked = date ?? Date(); picking = true }
        } label: {
            Label(label, systemImage: "calendar")
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .font(.system(size: 12))
        .help("When is it for? Today's tasks are dealt into the hand; later ones wait on the Plan page.")
        .popover(isPresented: $picking) {
            VStack(alignment: .trailing, spacing: 10) {
                DatePicker("", selection: $picked, in: Calendar.current.startOfDay(for: Date())..., displayedComponents: .date)
                    .datePickerStyle(.graphical)
                    .labelsHidden()
                Button("Schedule") { date = Calendar.current.startOfDay(for: picked); picking = false }
                    .keyboardShortcut(.defaultAction)
            }
            .padding(14)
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

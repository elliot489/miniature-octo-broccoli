import SwiftUI

/// The Felt Table on a phone: blind on top, jokers, the hand in the middle, and everything
/// you press within reach of a thumb.
struct PhoneTable: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var adding = false
    @State private var showingPlays = false

    var body: some View {
        ZStack {
            FeltBackground()
            GeometryReader { geo in
                let short = geo.size.height < 640
                VStack(spacing: short ? 8 : 14) {
                    PhoneBlind(short: short, onAdd: { adding = true }).padding(.horizontal, 22)
                    if store.isOpen(.shop) { PhoneJokers(short: short) }
                    PhoneHabits()
                    Group {
                        if store.openHand.isEmpty { PhoneEmptyHand(onAdd: { adding = true }) } else { PhoneHand() }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    PhonePiles(onPlays: { showingPlays = true }).padding(.horizontal, 22)
                    if store.isOpen(.scoring) && !short { PhoneEquation().padding(.horizontal, 22) }
                    PhoneActions().padding(.horizontal, 22)
                }
                .padding(.top, 8).padding(.bottom, 14)

                if let pop = store.scorePop {
                    ScorePop(result: pop)
                        .padding(.horizontal, 16)
                        .position(x: geo.size.width / 2, y: geo.size.height * 0.45)
                        .transition(.scale(scale: 0.6).combined(with: .opacity))
                        .allowsHitTesting(false)
                }
            }
        }
        .sheet(isPresented: $adding) { AddTaskSheet().environment(\.theme, theme).presentationDetents([.medium, .large]) }
        .sheet(isPresented: $showingPlays) { PlaysSheet().environment(\.theme, theme).presentationDetents([.medium, .large]) }
    }
}

struct PhoneBlind: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var short: Bool
    var onAdd: () -> Void

    var body: some View {
        let score = store.today?.score
        let total = score?.total ?? 0
        let target = max(1, score?.blind.target ?? 100)
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Text("\(Dates.weekday(store.today?.date)) · Small blind · Ante \(score?.blind.ante ?? 1)")
                    .font(.system(size: 14)).foregroundStyle(theme.dim).lineLimit(1).minimumScaleFactor(0.8)
                if store.demoMode {
                    Button { store.tab = .you } label: {
                        Text("DEMO").font(.system(size: 10, weight: .heavy)).tracking(1.2)
                            .foregroundStyle(theme.accentInk)
                            .padding(.horizontal, 7).padding(.vertical, 3)
                            .background(Capsule().fill(theme.accent))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Demo table. Opens You, where you can turn it off")
                }
                Spacer(minLength: 0)
                if store.isOpen(.shop) {
                    Text(store.demoMode ? "$\u{221E}" : "$\(score?.coins ?? 0)")
                        .font(theme.display(22)).foregroundStyle(theme.gold)
                }
                Button(action: onAdd) {
                    Image(systemName: "plus").font(.system(size: 16, weight: .semibold))
                        .frame(width: 38, height: 38)
                        .background(Circle().fill(theme.secondary))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Add a task")
            }
            HStack(alignment: .lastTextBaseline, spacing: 6) {
                Text(Num.score(total)).font(theme.display(short ? 52 : 72)).contentTransition(.numericText())
                    .lineLimit(1).minimumScaleFactor(0.4).layoutPriority(1)
                Text("/ " + Num.score(target)).font(theme.display(24)).foregroundStyle(theme.dim)
                    .lineLimit(1).fixedSize()
                Spacer(minLength: 8)
                caption(total: total, target: target, blind: score?.blind)
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
                    .multilineTextAlignment(.trailing).fixedSize()
            }
            .animation(.spring, value: total)
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule().fill(theme.track)
                    Capsule()
                        .fill(LinearGradient(colors: theme.bar, startPoint: .leading, endPoint: .trailing))
                        .frame(width: max(7, geo.size.width * min(1, Double(total) / Double(target))))
                        .animation(.spring(response: 0.6), value: total)
                }
            }
            .frame(height: 7)
            .padding(.top, 6)
        }
    }

    func caption(total: Int, target: Int, blind: Blind?) -> Text {
        let reward = store.isOpen(.shop) ? "$\(blind?.reward ?? 0)" : nil
        if blind?.beaten == true {
            return Text("Blind beaten") + (reward.map { Text("\n+" + $0).foregroundColor(theme.gold).bold() } ?? Text(""))
        }
        return Text(Num.score(target - total) + " to go")
            + (reward.map { Text("\nreward ") + Text($0).foregroundColor(theme.gold).bold() } ?? Text(""))
    }
}

/// Jokers as small tiles. Tap one to read it.
struct PhoneJokers: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var short: Bool
    @State private var reading: Joker?

    var body: some View {
        let jokers = store.today?.jokers ?? []
        let w: CGFloat = short ? 44 : 58
        ScrollView(.horizontal) {
            HStack(spacing: 10) {
                ForEach(jokers, id: \.self) { j in
                    Button { reading = j } label: { tile(j, w) }
                        .buttonStyle(.plain)
                        .accessibilityLabel("\(j.name): \(j.description)")
                }
                if jokers.count < 5 {
                    Button { store.tab = .shop } label: {
                        HStack(spacing: 12) {
                            RoundedRectangle(cornerRadius: 9)
                                .strokeBorder(theme.dash, style: StrokeStyle(lineWidth: 1.5, dash: [4, 3]))
                                .frame(width: w, height: w * 1.35)
                                .overlay(Image(systemName: "plus").foregroundStyle(theme.dim))
                            if jokers.count < 3 {
                                Text(store.today?.score.blind.beaten == true ? "Spend your coins\nin the Shop" : "Shop restocks after\nyou beat the blind")
                                    .font(.system(size: 13)).foregroundStyle(theme.dim).multilineTextAlignment(.leading)
                            }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Open the Shop")
                }
            }
            .padding(.horizontal, 22)
        }
        .scrollIndicators(.never)
        .scrollClipDisabled()
        .fixedSize(horizontal: false, vertical: true)
        .sheet(isPresented: Binding(get: { reading != nil }, set: { if !$0 { reading = nil } })) {
            if let j = reading {
                ZStack {
                    theme.rail.ignoresSafeArea()
                    JokerCard(joker: j, width: 220)
                }
                .environment(\.theme, theme)
                .presentationDetents([.height(380)])
                .presentationDragIndicator(.visible)
            }
        }
    }

    func tile(_ j: Joker, _ w: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: 9)
        return VStack(spacing: 2) {
            ArtImage(image: Art.joker(j.id, theme)).frame(maxHeight: .infinity)
            Text(j.name).font(.system(size: 8, weight: .semibold)).foregroundStyle(theme.cardInk).lineLimit(1).minimumScaleFactor(0.6)
        }
        .padding(4)
        .frame(width: w, height: w * 1.35)
        .background(shape.fill(LinearGradient(colors: [theme.paper1, theme.paper2], startPoint: .top, endPoint: .bottom))
            .shadow(color: .black.opacity(0.4), radius: 6, y: 5))
        .overlay(EditionOverlay(edition: j.edition, radius: 9))
        .colorInvertIf(j.edition == "ghost")
    }
}

/// Habit goals you can still tick today, one tap each.
struct PhoneHabits: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let due = store.goals.filter { $0.status == "active" && $0.habit?.canCheckIn == true && $0.habit?.done == false }
        if !due.isEmpty {
            ScrollView(.horizontal) {
                HStack(spacing: 8) {
                    ForEach(due) { g in
                        Button { Task { await store.checkIn(g) } } label: {
                            HStack(spacing: 7) {
                                Image(systemName: "circle").foregroundStyle(theme.gold)
                                Text(g.title).lineLimit(1)
                                if let h = g.habit, h.target > 1 { Text("\(h.count)/\(h.target)").foregroundStyle(theme.dim) }
                            }
                            .font(.system(size: 13, weight: .medium))
                            .padding(.horizontal, 12).frame(height: 36)
                            .background(Capsule().fill(theme.secondary))
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Tick off \(g.title), \(g.habit?.summary ?? "")")
                    }
                }
                .padding(.horizontal, 22)
            }
            .scrollIndicators(.never)
            .fixedSize(horizontal: false, vertical: true)
        }
    }
}

// MARK: - Hand

/// The hand as a tight fan. Up to about five cards fit; past that the fan scrolls sideways
/// so every card still shows enough of its title to read.
struct PhoneHand: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    private static let minStep: CGFloat = 66

    var body: some View {
        GeometryReader { geo in
            let cards = store.openHand
            let n = cards.count
            let half = max(1, Double(n - 1) / 2)
            let tilt = min(3.5, 9 / half)
            let dip = min(5, 18 / (half * half))
            // room for a selected card's 34 pt lift and the outer cards' dip
            let byHeight = max(80, (geo.size.height - 34 - 22) / 1.38)
            // the outer cards swing out past their resting place by about this much
            let swing = 1.0 * 130 * CGFloat(sin(tilt * half * .pi / 180))
            let room = geo.size.width - 36 - 2 * (n > 1 ? swing : 0)
            let snug = room - CGFloat(n - 1) * Self.minStep
            // when they can't all fit the fan scrolls anyway, so use larger cards
            let cardW = min(snug >= 112 ? min(150, snug) : 138, byHeight)
            let step = n > 1 ? min(cardW * 0.86, snug >= 112 ? (room - cardW) / CGFloat(n - 1) : 80) : 0
            let total = cardW + step * CGFloat(max(0, n - 1))
            let top = 34 + max(0, (geo.size.height - 34 - cardW * 1.38 - CGFloat(half * half * dip)) / 2)

            ScrollView(.horizontal) {
                ZStack(alignment: .topLeading) {
                    ForEach(Array(cards.enumerated()), id: \.element.id) { i, task in
                        let off = Double(i) - Double(n - 1) / 2
                        let selected = store.selectedCards.contains(task.id)
                        let covered = i < n - 1 && !selected
                        PlayingCard(task: task, width: cardW, selected: selected, liftOnHover: false,
                                    textWidth: covered ? step - 18 * cardW / 212 - 3 : nil)
                            .rotationEffect(.degrees(off * tilt), anchor: UnitPoint(x: 0.5, y: 1.2))
                            .contentShape(CardHitShape(lift: selected ? 34 : 0, radians: off * tilt * .pi / 180))
                            .onTapGesture {
                                withAnimation(.spring(response: 0.3, dampingFraction: 0.7)) { store.toggleSelected(task.id) }
                            }
                            .contextMenu { menu(task, i, n) } preview: {
                                PlayingCard(task: task, width: 260).environment(\.theme, theme)
                            }
                            .offset(x: CGFloat(i) * step, y: top + CGFloat(off * off * dip))
                            .zIndex(selected ? 100 + Double(i) : Double(i))
                            .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
                            .accessibilityAction { store.toggleSelected(task.id) }
                            .accessibilityAction(named: "Play card") { Task { await store.play(task) } }
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                }
                .frame(width: total, height: geo.size.height, alignment: .topLeading)
                .padding(.horizontal, max(20 + swing, (geo.size.width - total) / 2))
                .animation(.spring(response: 0.35, dampingFraction: 0.8), value: cards.map(\.id))
            }
            .scrollIndicators(.never)
            .scrollClipDisabled()
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        }
    }

    @ViewBuilder func menu(_ task: TaskItem, _ i: Int, _ n: Int) -> some View {
        Button("Play card", systemImage: "play.fill") { Task { await store.play(task) } }
        Button("Return to pile", systemImage: "arrow.uturn.down") { Task { await store.returnCard(task.id) } }
        Button("Select all cards", systemImage: "checkmark.circle") { store.selectAll() }
        Divider()
        if i > 0 { Button("Move left", systemImage: "arrow.left") { move(i, -1) } }
        if i < n - 1 { Button("Move right", systemImage: "arrow.right") { move(i, 1) } }
        Divider()
        Button("Drop", systemImage: "trash", role: .destructive) { Task { await store.drop(task) } }
    }

    func move(_ i: Int, _ d: Int) {
        var ids = store.openHand.map(\.id)
        guard ids.indices.contains(i), ids.indices.contains(i + d) else { return }
        ids.swapAt(i, i + d)
        store.handOrder = ids
    }
}

struct PhoneEmptyHand: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var onAdd: () -> Void

    var body: some View {
        VStack(spacing: 14) {
            Text(store.today?.hand.isEmpty == false ? "Hand cleared" : "Draw your hand").font(theme.heading(28))
            Text(store.deckCount == 0
                 ? "Your deck is empty. Add a task, or draw a scheduled one from Plan."
                 : "\(store.deckCount) in the deck. Draw a hand of \(store.today?.handSize ?? 5), or tap the deck for one card at a time.")
                .font(.system(size: 15)).foregroundStyle(theme.dim).multilineTextAlignment(.center)
            if store.deckCount > 0 {
                PrimaryButton("Draw a hand") { Task { await store.draw() } }
            } else {
                PrimaryButton("Add a task", action: onAdd)
            }
        }
        .padding(.horizontal, 36)
    }
}

// MARK: - Below the hand

/// Played today (tap for the list and undo) and the returned pile (tap to shuffle it back).
struct PhonePiles: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var onPlays: () -> Void

    var body: some View {
        let plays = store.today?.score.plays ?? []
        let returned = store.returnedPile.count
        HStack(spacing: 12) {
            if let last = plays.last {
                Button(action: onPlays) {
                    HStack(spacing: 5) {
                        Text("Played \(plays.count): \(last.label) \(Num.score(last.score))").lineLimit(1)
                        Image(systemName: "chevron.up").font(.system(size: 10, weight: .bold))
                    }
                    .frame(minHeight: 32).contentShape(Rectangle())
                }
                .accessibilityLabel("Played today, \(plays.count) cards")
            }
            Spacer(minLength: 0)
            if returned > 0 {
                Button { Task { await store.returnPileToDeck() } } label: {
                    Label("Returned \(returned)", systemImage: "arrow.triangle.2.circlepath")
                        .frame(minHeight: 32).contentShape(Rectangle())
                }
                .fixedSize()
                .accessibilityLabel("Shuffle \(returned) returned cards back into the deck")
            }
        }
        .buttonStyle(.plain)
        .font(.system(size: 13)).foregroundStyle(theme.dim)
        .frame(height: 32)
    }
}

/// Chips × mult for what's selected, or the last play.
struct PhoneEquation: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let picked = store.selectedOpen
        HStack(spacing: 10) {
            if !picked.isEmpty {
                boxes(Double(picked.reduce(0) { $0 + $1.baseChips }), 1)
                Spacer(minLength: 4)
                note(picked.count == 1 ? picked[0].title : "\(picked.count) cards, before jokers")
            } else if let p = store.lastPlay {
                boxes(p.chips, p.mult)
                Text("=").foregroundStyle(theme.dim)
                Text(Num.score(p.score)).font(theme.display(24)).lineLimit(1).minimumScaleFactor(0.5)
                Spacer(minLength: 4)
                note("Last play")
            } else {
                note("Tap a card to pick it. Hold one to read it.")
                Spacer(minLength: 0)
            }
        }
        .frame(height: 46)
    }

    func note(_ s: String) -> some View {
        Text(s).font(.system(size: 13)).foregroundStyle(theme.dim).lineLimit(2).multilineTextAlignment(.trailing)
    }

    @ViewBuilder func boxes(_ chips: Double, _ mult: Double) -> some View {
        box(chips, theme.chipsLight, theme.chipsBg).accessibilityLabel("\(Num.big(chips)) chips")
        Text("×").foregroundStyle(theme.dim)
        box(mult, theme.multLight, theme.multBg).accessibilityLabel("times \(Num.big(mult)) mult")
    }

    func box(_ v: Double, _ ink: Color, _ bg: Color) -> some View {
        Text(Num.big(v)).font(theme.display(24)).foregroundStyle(ink).lineLimit(1)
            .padding(.horizontal, 12).frame(minWidth: 56, minHeight: 46)
            .background(RoundedRectangle(cornerRadius: 11).fill(bg))
            .fixedSize()
    }
}

struct PhoneActions: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let n = store.selectedOpen.count
        let deck = store.deckCount
        HStack(spacing: 12) {
            Button { Task { await store.returnSelected() } } label: {
                Text(n > 1 ? "Return \(n)" : "Return").font(.system(size: 16, weight: .medium)).lineLimit(1)
                    .padding(.horizontal, 16).frame(height: 54)
                    .background(RoundedRectangle(cornerRadius: 16).fill(theme.secondary))
            }
            .disabled(n == 0).opacity(n == 0 ? 0.5 : 1)

            Button { Task { await store.playSelected() } } label: {
                Text(n > 1 ? "Play \(n) cards" : "Play card").font(.system(size: 17, weight: .semibold)).lineLimit(1)
                    .foregroundStyle(theme.accentInk)
                    .frame(maxWidth: .infinity).frame(height: 54)
                    .background(RoundedRectangle(cornerRadius: 16).fill(theme.accent))
            }
            .disabled(n == 0).opacity(n == 0 ? 0.5 : 1)

            Button { Task { await store.drawOne() } } label: {
                ZStack {
                    RoundedRectangle(cornerRadius: 9).fill(theme.deck2).offset(x: 4, y: 4)
                    RoundedRectangle(cornerRadius: 9).fill(theme.deck)
                        .overlay(Stripes().stroke(Color.black.opacity(0.12), lineWidth: 6).clipShape(RoundedRectangle(cornerRadius: 9)).allowsHitTesting(false).accessibilityHidden(true))
                    Text("\(deck)").font(theme.display(20)).foregroundStyle(.white.opacity(0.75))
                }
                .frame(width: 46, height: 58)
                .contentShape(Rectangle())
            }
            .disabled(deck == 0).opacity(deck == 0 ? 0.5 : 1)
            .accessibilityLabel("Draw a card, \(deck) in the deck")
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Sheets

struct AddTaskSheet: View {
    @Environment(AppStore.self) private var store
    @State private var title = ""
    @State private var effort = 2
    @State private var area = ""
    @State private var when: Date?
    @FocusState private var focused: Bool

    var body: some View {
        SheetFrame(title: "Add a task", primary: "Add", canSubmit: !title.trimmingCharacters(in: .whitespaces).isEmpty, submit: {
            let ok = await store.addTask(title: title.trimmingCharacters(in: .whitespaces), effort: effort, area: area, scheduled: when)
            if ok { store.toast = Toast(text: when.map { "Scheduled for \(Dates.friendly(Dates.string($0)) ?? Dates.string($0))" } ?? "Added to the bottom of the deck") }
            return ok
        }) {
            SheetForm {
                TextField("What needs doing?", text: $title).focused($focused)
                LabeledContent("Effort") { EffortPips(effort: $effort) }
                AreaPicker(area: $area)
                LabeledContent("When") { WhenMenu(date: $when) }
            }
        }
        .onAppear { focused = true }
    }
}

struct PlaysSheet: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List((store.today?.score.plays ?? []).reversed()) { p in
                HStack(spacing: 12) {
                    Text(p.label).lineLimit(2)
                    Spacer()
                    Text(Num.score(p.score)).font(theme.heading(17))
                    if p.kind == "task", let ref = p.refId {
                        QuietButton("Undo") { Task { await store.reopen(ref) } }
                    }
                }
                .font(.system(size: 15))
                .listRowBackground(Color.clear)
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(theme.rail)
            .navigationTitle("Played today")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .foregroundStyle(theme.ink)
        .tint(theme.accent)
        .preferredColorScheme(theme.colorScheme)
    }
}

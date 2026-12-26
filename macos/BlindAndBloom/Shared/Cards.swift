import SwiftUI

struct PlayingCard: View {
    @Environment(\.theme) private var theme
    var task: TaskItem
    var width: CGFloat = 212
    var selected = false
    /// Rise a little under the pointer. Off in the fanned hand, where it would flicker.
    var liftOnHover = true
    /// Keeps the text inside the strip a neighbour leaves showing (the phone's tight fan).
    var textWidth: CGFloat?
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
                    if textWidth == nil, let e = task.enhancement {
                        ArtImage(image: Art.icon(e, theme)).frame(width: 26 * s, height: 26 * s)
                            .help("\(Wrappers.enhancementName(e)): \(Wrappers.enhancementRule(e))")
                    }
                    if textWidth == nil, let a = task.area {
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
                .font(theme.heading(max(textWidth == nil ? 0 : 13, 22 * s)))
                .foregroundStyle(inks.ink)
                .lineLimit(textWidth == nil ? 4 : 5)
                .minimumScaleFactor(0.7)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: textWidth, alignment: .leading)
            if let sub = subtitle {
                Text(sub).font(.system(size: max(10, 12 * s))).foregroundStyle(inks.muted).padding(.top, 6).lineLimit(2)
                    .frame(maxWidth: textWidth, alignment: .leading)
            }
            if let e = task.enhancement {
                strip(e, Wrappers.enhancementBuff(e), s)
            } else if let e = task.edition {
                strip(e, Wrappers.editionBuff(e), s)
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
        .accessibilityHint(Platform.isPhone ? "Tap to select" : "Click to select, double-click to play")
    }

    /// The wrapper's tag. A covered card in the phone's fan only has room for its name.
    func strip(_ key: String, _ buff: String, _ s: CGFloat) -> some View {
        let name = Wrappers.enhancementName(key)
        return WrapperStrip(key: key, text: textWidth == nil ? "\(name) · \(buff)" : name, scale: s)
            .frame(maxWidth: textWidth)
            .padding(.top, 10 * s)
    }

    var helpText: String {
        var parts: [String] = []
        if let e = task.enhancement { parts.append("\(Wrappers.enhancementName(e)): \(Wrappers.enhancementRule(e))") }
        if let e = task.edition { parts.append("\(Wrappers.enhancementName(e)) edition: \(Wrappers.editionBuff(e))") }
        return parts.joined(separator: "\n")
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
            .font(theme.display(Platform.isPhone ? 44 : 64))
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
        .padding(.horizontal, Platform.isPhone ? 24 : 40).padding(.vertical, Platform.isPhone ? 20 : 26)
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
            if Platform.isPhone {
                HStack(spacing: 5) {
                    Text(label)
                    Image(systemName: "chevron.up.chevron.down").font(.system(size: 13))
                }
                .foregroundStyle(theme.accent)
            } else {
                Label(label, systemImage: "calendar")
            }
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .font(.system(size: Platform.isPhone ? 17 : 12))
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
            .presentationDetents([.medium])
        }
    }
}

struct EffortPips: View {
    @Environment(\.theme) private var theme
    @Binding var effort: Int

    var body: some View {
        HStack(spacing: Platform.isPhone ? 8 : 3) {
            ForEach(1...5, id: \.self) { i in
                Circle()
                    .fill(i <= effort ? theme.chips : theme.ink.opacity(0.2))
                    .frame(width: Platform.isPhone ? 20 : 9, height: Platform.isPhone ? 20 : 9)
                    .contentShape(Rectangle().inset(by: -3))
                    .onTapGesture { effort = i }
            }
            Text("\(Scoring.baseChips(effort))").font(.system(size: Platform.isPhone ? 15 : 11, weight: .semibold)).foregroundStyle(theme.chipsLight)
                .frame(width: Platform.isPhone ? 28 : 20, alignment: .leading)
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

struct PackOptionCard: View {
    @Environment(\.theme) private var theme
    var option: PackOption
    @State private var hover = false

    var body: some View {
        Group {
            if let j = option.asJoker {
                JokerCard(joker: j, width: 160)
            } else {
                let w: CGFloat = 160
                VStack(spacing: 8) {
                    ZStack {
                        RoundedRectangle(cornerRadius: 10).fill(band)
                        ArtImage(image: picture).padding(option.type == "area" ? 6 : 22)
                    }
                    .frame(height: 96)
                    Text(title).font(theme.heading(17)).lineLimit(2).minimumScaleFactor(0.7).multilineTextAlignment(.center)
                    Text(option.description ?? "").font(.system(size: 11)).foregroundStyle(theme.muted)
                        .multilineTextAlignment(.center).lineLimit(5).minimumScaleFactor(0.8)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    if option.needsTask == true {
                        Text("then pick a task").font(.system(size: 10, weight: .semibold)).tracking(0.6).foregroundStyle(theme.dim)
                    }
                }
                .foregroundStyle(theme.cardInk)
                .padding(10)
                .frame(width: w, height: w * 1.35)
                .background(RoundedRectangle(cornerRadius: 14).fill(LinearGradient(colors: [theme.paper1, theme.paper2], startPoint: .top, endPoint: .bottom))
                    .shadow(color: .black.opacity(0.5), radius: 12, y: 10))
                .overlay(EditionOverlay(edition: option.type == "wrapped" ? option.edition : nil, radius: 14))
            }
        }
        .offset(y: hover ? -8 : 0)
        .onHover { h in withAnimation(.easeOut(duration: 0.15)) { hover = h } }
        .help(option.description ?? "")
    }

    var title: String {
        if option.type == "wrapped" { return option.title ?? option.name ?? "" }
        if option.type == "area" { return "\(option.area ?? "") Lv \(option.level ?? 1)" }
        return option.name ?? ""
    }

    var picture: PlatformImage? {
        switch option.type {
        case "tool": return Art.icon(option.enhancement ?? "steel", theme)
        case "area": return Art.area(option.area ?? "", theme)
        case "wrapped": return Art.icon(option.enhancement ?? (option.edition == "ghost" ? "ghost" : "wild"), theme)
        default: return Art.icon(option.card ?? "ghost", theme)
        }
    }

    var band: Color {
        switch option.type {
        case "tool": return Wrappers.steel(theme).mid
        case "area": return theme.chips.opacity(0.85)
        case "wrapped": return theme.gold.opacity(0.85)
        default: return Color(hex: "#3a1d5e")
        }
    }
}

/// Choose the task a pack card applies to. Echo asks for the card to copy from as well.
struct PackTaskPicker: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    var index: Int
    var option: PackOption
    @State private var source: Int?

    var candidates: [TaskItem] {
        let open = store.queue + (store.today?.hand ?? []).filter { !$0.isDone }
        var seen = Set<Int>()
        let all = open.filter { seen.insert($0.id).inserted }
        switch (option.type, option.enhancement ?? option.card ?? "") {
        case ("tool", "steel"): return all.filter { $0.hasSets }
        case ("tool", "glass"): return all.filter { $0.dueDate != nil }
        case (_, "letgo"):
            let cutoff = Calendar.current.date(byAdding: .day, value: -14, to: Date()) ?? Date()
            return all.filter { (Dates.parse($0.dueDate).map { $0 <= cutoff } ?? false) || (Dates.parse($0.createdAt).map { $0 <= cutoff } ?? false) }
        case (_, "echo"): return source == nil ? all.filter { $0.enhancement != nil } : all.filter { $0.id != source }
        default: return all
        }
    }

    var prompt: String {
        if option.card == "echo" { return source == nil ? "Copy the enhancement from…" : "…onto which task?" }
        if option.card == "letgo" { return "Let go of which task?" }
        return "\(option.name ?? "Tool"): which task?"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(prompt).font(theme.heading(22))
            Text(option.description ?? "").font(.system(size: 13)).foregroundStyle(theme.dim)
            if candidates.isEmpty {
                Text(emptyText).font(.system(size: 14)).foregroundStyle(theme.dim).padding(.vertical, 20)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(candidates) { t in
                            Button {
                                if option.card == "echo" && source == nil { source = t.id; return }
                                let src = source
                                Task {
                                    await store.choosePack(index, option, taskId: t.id, sourceId: src)
                                    if store.packTarget == nil { dismiss() }
                                }
                            } label: {
                                HStack {
                                    Text(t.title)
                                    if let e = t.enhancement { Text(Wrappers.enhancementName(e)).foregroundStyle(theme.gold) }
                                    if t.hasSets { Text("\(t.sets) sets").foregroundStyle(theme.dim) }
                                    Spacer()
                                    Text(t.area ?? "").foregroundStyle(theme.dim)
                                }
                                .font(.system(size: 14))
                                .padding(.vertical, 8).padding(.horizontal, 10)
                                .background(RoundedRectangle(cornerRadius: 8).fill(theme.secondary))
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .frame(maxHeight: Platform.isPhone ? .infinity : 360)
            }
            HStack {
                Spacer()
                Button("Cancel") { store.packTarget = nil; dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(28)
        .frame(maxWidth: Platform.isPhone ? .infinity : 480, maxHeight: Platform.isPhone ? .infinity : nil, alignment: .top)
        .background(theme.rail)
        .foregroundStyle(theme.ink)
        .preferredColorScheme(theme.colorScheme)
    }

    var emptyText: String {
        switch option.enhancement ?? option.card ?? "" {
        case "steel": return "Steel needs a task done in sets. Give a task 2 or more sets (Edit task) first."
        case "glass": return "Glass needs a task with a due date."
        case "letgo": return "Nothing has been waiting 14 days or more."
        case "echo": return "No task has an enhancement to copy yet."
        default: return "No open tasks."
        }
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

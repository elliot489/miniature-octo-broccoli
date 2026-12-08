import SwiftUI
import AppKit

struct ShopView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            FeltBackground()
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    HStack(alignment: .firstTextBaseline) {
                        Text("Shop").font(theme.heading(34))
                        Spacer()
                        Text(store.demoMode ? "$\u{221E}" : "$\(store.shop?.coins ?? store.today?.score.coins ?? 0)").font(theme.display(44)).foregroundStyle(theme.gold)
                    }
                    Text("Jokers change the maths of every card you play. They fire left to right, so order matters.")
                        .font(.system(size: 14)).foregroundStyle(theme.dim).padding(.top, 6)

                    if let shop = store.shop {
                        HStack(alignment: .top, spacing: 28) {
                            ForEach(shop.items, id: \.slot) { item in
                                VStack(spacing: 12) {
                                    JokerCard(joker: item, width: 170)
                                        .opacity((item.sold ?? 0) != 0 ? 0.35 : 1)
                                    Text(item.rarity.capitalized).font(.system(size: 12)).foregroundStyle(theme.dim)
                                    if (item.sold ?? 0) != 0 {
                                        Text("Sold").font(.system(size: 14, weight: .semibold)).foregroundStyle(theme.dim)
                                    } else {
                                        let price = item.price ?? 0
                                        let full = item.edition != "ghost" && shop.jokers.filter { $0.edition != "ghost" }.count >= 5
                                        Button { Task { await store.buy(item.slot ?? 0) } } label: {
                                            Text(full ? "Slots full" : "Buy $\(price)").font(.system(size: 14, weight: .semibold))
                                                .foregroundStyle(theme.accentInk)
                                                .padding(.horizontal, 22).padding(.vertical, 9)
                                                .background(RoundedRectangle(cornerRadius: 10).fill(theme.accent))
                                        }
                                        .buttonStyle(.plain)
                                        .disabled(price > shop.coins || full)
                                        .opacity(price > shop.coins || full ? 0.45 : 1)
                                    }
                                }
                            }
                            VStack(spacing: 12) {
                                Button { Task { await store.reroll() } } label: {
                                    VStack(spacing: 6) {
                                        Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 22))
                                        Text("Reroll").font(.system(size: 14, weight: .semibold))
                                        Text("$\(shop.rerollCost)").font(theme.display(20)).foregroundStyle(theme.gold)
                                    }
                                    .frame(width: 120, height: 170 * 1.35)
                                    .background(RoundedRectangle(cornerRadius: 14).strokeBorder(theme.dash, style: StrokeStyle(lineWidth: 1.5, dash: [5, 4])))
                                }
                                .buttonStyle(.plain)
                                .disabled(shop.rerollCost > shop.coins)
                                .opacity(shop.rerollCost > shop.coins ? 0.5 : 1)
                            }
                        }
                        .padding(.top, 36)

                        if let packs = shop.packs, !packs.isEmpty {
                            Label2("Booster packs").padding(.top, 52)
                            HStack(alignment: .top, spacing: 28) {
                                ForEach(packs) { p in PackTile(pack: p, coins: shop.coins, busy: shop.openPack != nil) }
                            }
                            .padding(.top, 16)
                        }

                        Label2("Your jokers · \(shop.jokers.filter { $0.edition != "ghost" }.count)/5" + (shop.jokers.contains { $0.edition == "ghost" } ? " + Ghosts" : "")).padding(.top, 56)
                        if shop.jokers.isEmpty {
                            Text("None yet.").foregroundStyle(theme.dim).padding(.top, 12)
                        } else {
                            HStack(alignment: .top, spacing: 22) {
                                ForEach(Array(shop.jokers.enumerated()), id: \.element.id) { i, j in
                                    OwnedJoker(joker: j, index: i, count: shop.jokers.count, order: shop.jokers.map(\.id))
                                }
                            }
                            .padding(.top, 16)
                        }
                    } else {
                        ProgressView().padding(.top, 60)
                    }
                }
                .padding(.horizontal, 56).padding(.vertical, 40)
                .frame(maxWidth: 1100, alignment: .leading)
            }
        }
        .overlay {
            if let open = store.shop?.openPack {
                PackOpenView(pack: open)
                    .transition(.opacity.combined(with: .scale(scale: 0.96)))
            }
        }
        .animation(.easeOut(duration: 0.2), value: store.shop?.openPack)
        .sheet(isPresented: Binding(get: { store.packTarget != nil }, set: { if !$0 { store.packTarget = nil } })) {
            if let t = store.packTarget {
                PackTaskPicker(index: t.index, option: t.option).environment(\.theme, theme)
            }
        }
        .task { await store.refreshShop() }
    }
}

struct PackTile: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var pack: ShopPack
    var coins: Int
    var busy: Bool

    var body: some View {
        let sold = pack.sold != 0
        VStack(spacing: 12) {
            ArtImage(image: Art.pack(pack.kind, pack.size, theme))
                .frame(width: 130, height: 195)
                .shadow(color: .black.opacity(0.45), radius: 12, y: 10)
                .opacity(sold ? 0.35 : 1)
            Text(Packs.blurb(pack.kind)).font(.system(size: 12)).foregroundStyle(theme.dim)
                .multilineTextAlignment(.center).frame(width: 170).fixedSize(horizontal: false, vertical: true)
            if sold {
                Text("Opened").font(.system(size: 14, weight: .semibold)).foregroundStyle(theme.dim)
            } else {
                Button { Task { await store.buyPack(pack.slot) } } label: {
                    Text("Open $\(pack.price)").font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(theme.accentInk)
                        .padding(.horizontal, 22).padding(.vertical, 9)
                        .background(RoundedRectangle(cornerRadius: 10).fill(theme.accent))
                }
                .buttonStyle(.plain)
                .disabled(pack.price > coins || busy)
                .opacity(pack.price > coins || busy ? 0.45 : 1)
            }
        }
    }
}

/// The cards inside an open pack, over the shop. Click a card to take it.
struct PackOpenView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var pack: OpenPack

    var body: some View {
        ZStack {
            Color.black.opacity(0.55).ignoresSafeArea()
            VStack(spacing: 22) {
                Text(Packs.name(pack.kind)).font(theme.display(40)).foregroundStyle(theme.ink)
                Text(pack.picksLeft > 1 ? "Pick \(pack.picksLeft) cards" : "Pick a card")
                    .font(.system(size: 15)).foregroundStyle(theme.dim)
                HStack(alignment: .top, spacing: 22) {
                    ForEach(Array(pack.options.enumerated()), id: \.offset) { i, o in
                        PackOptionCard(option: o)
                            .opacity(o.taken == true ? 0.3 : 1)
                            .onTapGesture {
                                guard o.taken != true else { return }
                                Task { await store.choosePack(i, o) }
                            }
                    }
                }
                Button("Skip the rest") { Task { await store.skipPack() } }
                    .buttonStyle(.plain)
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(theme.dim)
                    .padding(.top, 6)
            }
            .padding(40)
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

    var picture: NSImage? {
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
                .frame(maxHeight: 360)
            }
            HStack {
                Spacer()
                Button("Cancel") { store.packTarget = nil; dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(28)
        .frame(width: 480)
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

struct OwnedJoker: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var joker: Joker
    var index: Int
    var count: Int
    var order: [String]
    @State private var hover = false

    func move(_ d: Int) {
        var o = order
        o.swapAt(index, index + d)
        Task { await store.reorderJokers(o) }
    }

    var body: some View {
        VStack(spacing: 10) {
            JokerCard(joker: joker)
            HStack(spacing: 6) {
                Button { move(-1) } label: { Image(systemName: "chevron.left") }
                    .disabled(index == 0)
                Button("Sell $\(joker.sellValue ?? 0)") { Task { await store.sell(joker.slot ?? index) } }
                Button { move(1) } label: { Image(systemName: "chevron.right") }
                    .disabled(index == count - 1)
            }
            .buttonStyle(.plain)
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(theme.dim)
            .opacity(hover ? 1 : 0.0)
        }
        .onHover { hover = $0 }
    }
}

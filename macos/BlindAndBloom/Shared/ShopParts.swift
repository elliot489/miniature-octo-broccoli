import SwiftUI

/// A joker on sale, with its rarity and Buy button.
struct ShopItemTile: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var item: Joker
    var shop: ShopState
    var width: CGFloat = 170

    var body: some View {
        let sold = (item.sold ?? 0) != 0
        VStack(spacing: 12) {
            JokerCard(joker: item, width: width)
                .opacity(sold ? 0.35 : 1)
            Text(item.rarity.capitalized).font(.system(size: 12)).foregroundStyle(theme.dim)
            if sold {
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
}

struct RerollTile: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var shop: ShopState
    var width: CGFloat = 120
    var height: CGFloat = 170 * 1.35

    var body: some View {
        Button { Task { await store.reroll() } } label: {
            VStack(spacing: 6) {
                Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 22))
                Text("Reroll").font(.system(size: 14, weight: .semibold))
                Text("$\(shop.rerollCost)").font(theme.display(20)).foregroundStyle(theme.gold)
            }
            .frame(width: width, height: height)
            .background(RoundedRectangle(cornerRadius: 14).strokeBorder(theme.dash, style: StrokeStyle(lineWidth: 1.5, dash: [5, 4])))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(shop.rerollCost > shop.coins)
        .opacity(shop.rerollCost > shop.coins ? 0.5 : 1)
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
            Color.black.opacity(Platform.isPhone ? 0.82 : 0.55).ignoresSafeArea()
            VStack(spacing: 22) {
                Text(Packs.name(pack.kind)).font(theme.display(40)).foregroundStyle(theme.ink)
                Text(pack.picksLeft > 1 ? "Pick \(pack.picksLeft) cards" : "Pick a card")
                    .font(.system(size: 15)).foregroundStyle(theme.dim)
                if Platform.isPhone {
                    // two across, scrolling only when a mega pack needs it
                    ViewThatFits(in: .vertical) {
                        grid
                        ScrollView { grid }
                    }
                } else {
                    HStack(alignment: .top, spacing: 22) { cards }
                }
                Button("Skip the rest") { Task { await store.skipPack() } }
                    .buttonStyle(.plain)
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(theme.dim)
                    .padding(.top, 6)
            }
            .padding(Platform.isPhone ? 16 : 40)
        }
    }

    private var grid: some View {
        LazyVGrid(columns: [GridItem(.fixed(160), spacing: 16), GridItem(.fixed(160))], spacing: 16) { cards }
            .padding(.vertical, 8)
    }

    private var cards: some View {
        ForEach(Array(pack.options.enumerated()), id: \.offset) { i, o in
            PackOptionCard(option: o)
                .opacity(o.taken == true ? 0.3 : 1)
                .onTapGesture {
                    guard o.taken != true else { return }
                    Task { await store.choosePack(i, o) }
                }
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
    @State private var confirmSell = false

    func sell() { Task { await store.sell(joker.slot ?? index) } }

    func move(_ d: Int) {
        var o = order
        o.swapAt(index, index + d)
        Task { await store.reorderJokers(o) }
    }

    var body: some View {
        VStack(spacing: 10) {
            JokerCard(joker: joker)
            HStack(spacing: Platform.isPhone ? 4 : 6) {
                Button { move(-1) } label: { Image(systemName: "chevron.left").menuHitArea() }
                    .disabled(index == 0)
                Button("Sell $\(joker.sellValue ?? 0)") {
                    // always on show on the phone, so a stray tap shouldn't sell
                    if Platform.isPhone { confirmSell = true } else { sell() }
                }
                Button { move(1) } label: { Image(systemName: "chevron.right").menuHitArea() }
                    .disabled(index == count - 1)
            }
            .buttonStyle(.plain)
            .font(.system(size: Platform.isPhone ? 14 : 12, weight: .medium))
            .foregroundStyle(theme.dim)
            .opacity(hover || Platform.isPhone ? 1 : 0.0)
        }
        .onHover { hover = $0 }
        .confirmationDialog("Sell \(joker.name)?", isPresented: $confirmSell, titleVisibility: .visible) {
            Button("Sell for $\(joker.sellValue ?? 0)", role: .destructive, action: sell)
        }
    }
}

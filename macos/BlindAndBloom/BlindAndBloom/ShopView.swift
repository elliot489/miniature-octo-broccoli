import SwiftUI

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
                                ShopItemTile(item: item, shop: shop)
                            }
                            RerollTile(shop: shop)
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

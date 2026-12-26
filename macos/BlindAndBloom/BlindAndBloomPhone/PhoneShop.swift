import SwiftUI

struct PhoneShop: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            FeltBackground()
            GeometryReader { geo in
                let col = min(200, (geo.size.width - 22 * 2 - 18) / 2)
                let grid = [GridItem(.fixed(col), spacing: 18, alignment: .top), GridItem(.fixed(col), alignment: .top)]
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(alignment: .firstTextBaseline) {
                            Text("Shop").font(theme.heading(32))
                            Spacer()
                            Text(store.demoMode ? "$\u{221E}" : "$\(store.shop?.coins ?? store.today?.score.coins ?? 0)")
                                .font(theme.display(34)).foregroundStyle(theme.gold)
                        }
                        if let shop = store.shop {
                            LazyVGrid(columns: grid, spacing: 26) {
                                ForEach(shop.items, id: \.slot) { ShopItemTile(item: $0, shop: shop, width: col) }
                                RerollTile(shop: shop, width: col, height: col * 1.35)
                            }
                            .padding(.top, 18)

                            if let packs = shop.packs, !packs.isEmpty {
                                Label2("Booster packs").padding(.top, 36)
                                LazyVGrid(columns: grid, spacing: 26) {
                                    ForEach(packs) { PackTile(pack: $0, coins: shop.coins, busy: shop.openPack != nil) }
                                }
                                .padding(.top, 14)
                            }

                            Label2("Your jokers · \(shop.jokers.filter { $0.edition != "ghost" }.count)/5").padding(.top, 36)
                            Text(shop.jokers.isEmpty ? "None yet." : "They fire left to right, so order matters.")
                                .font(.system(size: 14)).foregroundStyle(theme.dim).padding(.top, 6)
                            LazyVGrid(columns: grid, spacing: 26) {
                                ForEach(Array(shop.jokers.enumerated()), id: \.element.id) { i, j in
                                    OwnedJoker(joker: j, index: i, count: shop.jokers.count, order: shop.jokers.map(\.id))
                                }
                            }
                            .padding(.top, 14)
                        } else {
                            ProgressView().frame(maxWidth: .infinity).padding(.top, 60)
                        }
                    }
                    .padding(.horizontal, 22).padding(.top, 8).padding(.bottom, 32)
                }
                .refreshable { await store.refreshShop() }
            }
        }
        .overlay {
            if let open = store.shop?.openPack {
                PackOpenView(pack: open).transition(.opacity.combined(with: .scale(scale: 0.96)))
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

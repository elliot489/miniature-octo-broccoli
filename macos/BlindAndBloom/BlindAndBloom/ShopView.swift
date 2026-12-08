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
                        Text("$\(store.shop?.coins ?? store.today?.score.coins ?? 0)").font(theme.display(44)).foregroundStyle(theme.gold)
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
                                        let full = shop.jokers.count >= 5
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

                        Label2("Your jokers · \(shop.jokers.count)/5").padding(.top, 56)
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
        .task { await store.refreshShop() }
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

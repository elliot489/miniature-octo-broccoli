import SwiftUI

struct YouView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        @Bindable var store = store
        ZStack {
            FeltBackground()
            ScrollView {
                VStack(alignment: .leading, spacing: 44) {
                    Text("You").font(theme.heading(34))

                    // Table style
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Table style").font(theme.heading(24))
                        Text("Colours and display type. Your cards, scores and layout stay the same.")
                            .font(.system(size: 14)).foregroundStyle(theme.dim)
                        HStack(spacing: 14) {
                            ForEach(ThemeID.allCases) { id in
                                ThemeSwatch(t: Theme.named(id), selected: !store.autoDayNight && store.themeChoice == id)
                                    .onTapGesture {
                                        store.autoDayNight = false
                                        store.themeChoice = id
                                    }
                            }
                        }
                        Toggle("Day at sunrise, Nights after sunset (Vice Day 7am to 7pm, Vice Nights after)", isOn: $store.autoDayNight)
                            .toggleStyle(.switch)
                            .font(.system(size: 14))
                            .padding(.top, 6)
                    }

                    // Stats
                    VStack(alignment: .leading, spacing: 16) {
                        Text("Stats").font(theme.heading(24))
                        if store.isOpen(.stats), let stats = store.today?.stats {
                            HStack(alignment: .top, spacing: 18) {
                                MeterCard(m: stats.health)
                                MeterCard(m: stats.focus)
                            }
                            HStack(alignment: .top, spacing: 40) {
                                RadarChart(axes: store.radar?.axes ?? [])
                                    .frame(width: 300, height: 300)
                                VStack(alignment: .leading, spacing: 10) {
                                    Label2("Areas")
                                    ForEach(stats.areas) { a in
                                        HStack {
                                            Circle().fill(Color(hex: a.color)).frame(width: 8, height: 8)
                                            Text(a.name)
                                            Spacer()
                                            Text("Level \(a.level)").foregroundStyle(theme.dim)
                                        }
                                        .font(.system(size: 14))
                                        .frame(width: 240)
                                    }
                                }
                            }
                            .task { await store.refreshRadar() }
                        } else {
                            Text(store.nextUnlockHint.map { $0.lead + $0.rest } ?? "Stats open after a week of play.")
                                .font(.system(size: 14)).foregroundStyle(theme.dim)
                        }
                    }

                    if store.isOpen(.badges) {
                        VStack(alignment: .leading, spacing: 16) {
                            Text("Badges").font(theme.heading(24))
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 170), spacing: 14)], alignment: .leading, spacing: 14) {
                                ForEach(store.badges) { BadgeTile(badge: $0) }
                            }
                        }
                    }

                    // Game settings
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Settings").font(theme.heading(24))
                        let hs = store.today?.handSize ?? 5
                        Stepper("Hand size: \(hs) cards", onIncrement: { Task { await store.setHandSize(min(15, hs + 1)) } },
                                onDecrement: { Task { await store.setHandSize(max(1, hs - 1)) } })
                        Toggle("Sound effects (Neon Drive)", isOn: $store.soundsOn)
                            .toggleStyle(.switch)
                        Toggle("Show every feature now (skip the gradual reveal)", isOn: $store.showEverything)
                            .toggleStyle(.switch)
                    }
                    .font(.system(size: 14))

                    DemoSection()

                    ConnectionForm()
                }
                .padding(.horizontal, 56).padding(.vertical, 40)
                .frame(maxWidth: 900, alignment: .leading)
            }
        }
    }
}

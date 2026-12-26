import SwiftUI

struct PhoneYou: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        @Bindable var store = store
        ZStack {
            FeltBackground()
            ScrollView {
                VStack(alignment: .leading, spacing: 36) {
                    Text("You").font(theme.heading(32))

                    VStack(alignment: .leading, spacing: 12) {
                        Text("Table style").font(theme.heading(24))
                        ForEach(ThemeID.allCases) { id in
                            let on = !store.autoDayNight && store.themeChoice == id
                            Button {
                                store.autoDayNight = false
                                store.themeChoice = id
                            } label: { ThemeSwatch(t: Theme.named(id), selected: on) }
                                .buttonStyle(.plain)
                                .accessibilityAddTraits(on ? .isSelected : [])
                        }
                        Toggle("Vice Day from 7am to 7pm, Vice Nights after", isOn: $store.autoDayNight).padding(.top, 4)
                    }

                    VStack(alignment: .leading, spacing: 14) {
                        Text("Stats").font(theme.heading(24))
                        if store.isOpen(.stats), let stats = store.today?.stats {
                            MeterCard(m: stats.health)
                            MeterCard(m: stats.focus)
                            RadarChart(axes: store.radar?.axes ?? [])
                                .frame(height: 300)
                                .task { await store.refreshRadar() }
                            ForEach(stats.areas) { a in
                                HStack {
                                    Circle().fill(Color(hex: a.color)).frame(width: 8, height: 8)
                                    Text(a.name)
                                    Spacer()
                                    Text("Level \(a.level)").foregroundStyle(theme.dim)
                                }
                            }
                        } else {
                            Text(store.nextUnlockHint.map { $0.lead + $0.rest } ?? "Stats open after a week of play.")
                                .foregroundStyle(theme.dim)
                        }
                    }

                    if store.isOpen(.badges) {
                        VStack(alignment: .leading, spacing: 14) {
                            Text("Badges").font(theme.heading(24))
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
                                ForEach(store.badges) { BadgeTile(badge: $0) }
                            }
                        }
                    }

                    VStack(alignment: .leading, spacing: 14) {
                        Text("Settings").font(theme.heading(24))
                        let hs = store.today?.handSize ?? 5
                        Stepper("Hand size: \(hs) cards", onIncrement: { Task { await store.setHandSize(min(15, hs + 1)) } },
                                onDecrement: { Task { await store.setHandSize(max(1, hs - 1)) } })
                        Toggle("Sound effects (Neon Drive)", isOn: $store.soundsOn)
                        Toggle("Show every feature now", isOn: $store.showEverything)
                    }

                    DemoSection()
                    ConnectionForm()
                }
                .font(.system(size: 15))
                .padding(.horizontal, 22).padding(.top, 8).padding(.bottom, 32)
            }
            .scrollDismissesKeyboard(.interactively)
            .refreshable { await store.refreshAll() }
        }
    }
}

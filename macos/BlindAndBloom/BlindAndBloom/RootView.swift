import SwiftUI

struct RootView: View {
    @Environment(AppStore.self) private var store

    var body: some View {
        let theme = store.theme
        Group {
            if !store.hasKey || (store.attempted && !store.connected && store.today == nil) {
                ConnectView()
            } else if store.today == nil {
                ZStack { FeltBackground(); ProgressView() }
            } else {
                HStack(spacing: 0) {
                    Sidebar()
                        .frame(width: 320)
                        .background(theme.rail)
                    content
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
        .ignoresSafeArea()
        .foregroundStyle(theme.ink)
        .overlay(alignment: .bottom) { ToastView() }
        .sheet(item: Binding(get: { store.measuring }, set: { store.measuring = $0 })) { task in
            MeasureSheet(task: task)
                .environment(\.theme, theme)
        }
        .task { await store.refreshAll() }
        .task {
            // Keep the clock fresh for the day/night switch and pull in changes made elsewhere
            // (by Claude through the API, or the web UI).
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(60))
                store.clock = Date()
                if store.connected { await store.refreshAll() }
            }
        }
        .animation(.easeInOut(duration: 0.25), value: store.theme.id)
        .environment(\.theme, theme)
        .preferredColorScheme(theme.colorScheme)
        .tint(theme.accent)
    }

    @ViewBuilder private var content: some View {
        switch store.tab {
        case .table: TableView()
        case .plan: PlanView()
        case .shop: ShopView()
        case .you: YouView()
        }
    }
}

/// Felt background shared by every main pane.
struct FeltBackground: View {
    @Environment(\.theme) private var theme
    var body: some View {
        GeometryReader { geo in
            ZStack {
                RadialGradient(colors: [theme.feltTop, theme.feltBottom], center: UnitPoint(x: 0.5, y: 0.4),
                               startRadius: 0, endRadius: max(geo.size.width, geo.size.height) * 0.75)
                if theme.sunset {
                    Circle()
                        .fill(LinearGradient(colors: [Color(hex: "#ffc05c"), Color(hex: "#ff7a45"), Color(hex: "#ff3ea5")],
                                             startPoint: .top, endPoint: .bottom))
                        .frame(width: 360, height: 360)
                        .mask(VStack(spacing: 8) { ForEach(0..<26, id: \.self) { _ in Rectangle().frame(height: 6) } })
                        .opacity(0.1)  // low enough that the Projects/Goals bars stay readable over it
                        .position(x: geo.size.width - 120, y: 170)
                }
            }
        }
        .ignoresSafeArea()
    }
}

struct Sidebar: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var visibleTabs: [Tab] {
        Tab.allCases.filter { $0 != .shop || store.isOpen(.shop) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Text("Blind").font(theme.heading(22))
                Text("&").font(theme.heading(22)).foregroundStyle(theme.gold)
                Text("Bloom").font(theme.heading(22))
                if store.demoMode {
                    Text("DEMO").font(.system(size: 10, weight: .heavy)).tracking(1.2)
                        .foregroundStyle(theme.accentInk)
                        .padding(.horizontal, 7).padding(.vertical, 3)
                        .background(Capsule().fill(theme.accent))
                        .help("You're on the demo table. Turn it off in You › Demo mode.")
                        .onTapGesture { store.tab = .you }
                }
            }
            .padding(.top, 8)

            HStack(spacing: 6) {
                ForEach(visibleTabs) { tab in
                    Button { store.tab = tab } label: {
                        Text(tab.rawValue)
                            .font(.system(size: 14, weight: .medium))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                            .background(RoundedRectangle(cornerRadius: 10)
                                .fill(store.tab == tab ? theme.ink : theme.secondary))
                            .foregroundStyle(store.tab == tab ? theme.rail : theme.dim)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.top, 28)

            BlindPanel().padding(.top, 44)

            if store.isOpen(.scoring) {
                ScoreEquation().padding(.top, 36)
            }

            // Projects, goals and the next unlock live in the rail so they never collide with
            // the jokers on the felt. They scroll if the window is short.
            ScrollView {
                TableSidePanel()
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.top, 32)
                    .padding(.bottom, 12)
            }
            .scrollIndicators(.never)
            .frame(maxHeight: .infinity)

            HStack(alignment: .top) {
                if store.isOpen(.shop) {
                    VStack(alignment: .leading, spacing: 4) {
                        Label2("Coins")
                        Text(store.demoMode ? "$\u{221E}" : "$\(store.today?.score.coins ?? 0)").font(theme.display(32)).foregroundStyle(theme.gold)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                VStack(alignment: .leading, spacing: 4) {
                    Label2("Played")
                    Text("\(store.today?.score.plays.count ?? 0)").font(theme.display(32))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.horizontal, 32)
        .padding(.top, 36)
        .padding(.bottom, 32)
    }
}

/// Small uppercase label with wide tracking.
struct Label2: View {
    @Environment(\.theme) private var theme
    var text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Text(text.uppercased())
            .font(.system(size: 12, weight: .medium))
            .tracking(1.7)
            .foregroundStyle(theme.dim)
    }
}

struct BlindPanel: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let score = store.today?.score
        let total = score?.total ?? 0
        let target = max(1, score?.blind.target ?? 100)
        let ante = score?.blind.ante ?? 1
        let pct = min(1, Double(total) / Double(target))
        VStack(alignment: .leading, spacing: 0) {
            Label2("Small blind · Ante \(ante)")
            Text(Dates.weekday(store.today?.date)).font(theme.heading(22)).padding(.top, 4)
            // One line always: big scores switch to 1.735e3 and shrink to fit the rail.
            HStack(alignment: .lastTextBaseline, spacing: 6) {
                Text(Num.score(total)).font(theme.display(96)).contentTransition(.numericText())
                    .lineLimit(1).minimumScaleFactor(0.3).layoutPriority(1)
                Text("/ " + Num.score(target)).font(theme.display(28)).foregroundStyle(theme.dim)
                    .lineLimit(1).fixedSize()
            }
            .padding(.top, 18)
            .animation(.spring, value: total)
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule().fill(theme.track)
                    Capsule()
                        .fill(LinearGradient(colors: theme.bar, startPoint: .leading, endPoint: .trailing))
                        .frame(width: max(8, geo.size.width * pct))
                        .animation(.spring(response: 0.6), value: pct)
                }
            }
            .frame(height: 8)
            .padding(.top, 16)
            Group {
                if score?.blind.beaten == true {
                    Text("Blind beaten") + Text(store.isOpen(.shop) ? " · +$\(score?.blind.reward ?? 0)" : "").foregroundColor(theme.gold)
                } else if store.isOpen(.shop) {
                    Text("Beat it for ") + Text("$\(score?.blind.reward ?? 0)").foregroundColor(theme.gold).bold()
                        + Text(" · " + Num.score(target - total) + " to go")
                } else {
                    Text(Num.score(target - total) + " to go")
                }
            }
            .font(.system(size: 14))
            .foregroundStyle(theme.dim)
            .padding(.top, 10)
        }
    }
}

/// Chips × mult for the selected card (before jokers), or the last play's result.
struct ScoreEquation: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        let picked = store.selectedOpen
        let selected = picked.count == 1 ? picked.first : nil
        VStack(alignment: .leading, spacing: 10) {
            if picked.count > 1 {
                Label2("\(picked.count) cards selected")
                row(chips: Double(picked.reduce(0) { $0 + $1.baseChips }), mult: 1, total: nil)
                Text("Base chips before jokers. Each card scores on its own when you play.")
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
                    .fixedSize(horizontal: false, vertical: true)
            } else if let t = selected {
                Label2("Selected card scores")
                row(chips: Double(t.baseChips), mult: 1, total: nil)
                Text("Effort \(t.effort) · jokers fire left to right when you play")
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
            } else if let p = store.lastPlay {
                Label2("Last play")
                row(chips: p.chips, mult: p.mult, total: p.score)
                VStack(alignment: .leading, spacing: 3) {
                    Text(p.label).lineLimit(1)
                    ForEach(Array(p.jokerSteps.enumerated()), id: \.offset) { _, s in
                        Text("\(s.name): \(s.label)")
                    }
                }
                .font(.system(size: 13)).foregroundStyle(theme.dim)
            } else {
                Label2("Selected card scores")
                Text("Pick one or more cards. Effort sets its chips (1 = 10, 2 = 20, 3 = 35, 4 = 55, 5 = 80), and jokers add mult.")
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    func fmt(_ v: Double) -> String {
        v == v.rounded() ? String(Int(v)) : String(format: "%.1f", v)
    }

    func row(chips: Double, mult: Double, total: Int?) -> some View {
        HStack(spacing: 8) {
            Text(fmt(chips))
                .font(theme.display(30)).foregroundStyle(theme.chipsLight)
                .frame(maxWidth: .infinity).padding(.vertical, 12)
                .background(RoundedRectangle(cornerRadius: 12).fill(theme.chipsBg))
                .accessibilityLabel("\(fmt(chips)) chips")
            Text("×").foregroundStyle(theme.dim).font(.system(size: 18))
            Text(fmt(mult))
                .font(theme.display(30)).foregroundStyle(theme.multLight)
                .frame(maxWidth: .infinity).padding(.vertical, 12)
                .background(RoundedRectangle(cornerRadius: 12).fill(theme.multBg))
                .accessibilityLabel("times \(fmt(mult)) mult")
            if let total {
                Text("=").foregroundStyle(theme.dim).font(.system(size: 18))
                Text(Num.score(total)).font(theme.display(30)).lineLimit(1).minimumScaleFactor(0.5)
            }
        }
    }
}

struct ToastView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme

    var body: some View {
        if let t = store.toast {
            HStack(spacing: 14) {
                Text(t.text).font(.system(size: 14, weight: .medium))
                if let undo = t.undo {
                    Button("Undo") {
                        store.toast = nil
                        Task { await undo() }
                    }
                    .buttonStyle(.plain)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(theme.accent)
                }
                Button { store.toast = nil } label: { Image(systemName: "xmark").font(.system(size: 11, weight: .bold)) }
                    .buttonStyle(.plain).foregroundStyle(theme.dim)
            }
            .padding(.horizontal, 18).padding(.vertical, 12)
            .background(Capsule().fill(t.isError ? Color(hex: "#5a1d17") : theme.rail).shadow(radius: 12, y: 6))
            .foregroundStyle(t.isError ? Color.white : theme.ink)
            .padding(.bottom, 28)
            .transition(.move(edge: .bottom).combined(with: .opacity))
            .id(t.id)
            .task(id: t.id) {
                try? await Task.sleep(for: .seconds(t.undo == nil && !t.isError ? 3 : 6))
                if store.toast?.id == t.id { withAnimation { store.toast = nil } }
            }
        }
    }
}

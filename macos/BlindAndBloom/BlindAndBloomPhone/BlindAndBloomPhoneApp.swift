import AVFoundation
import SwiftUI

@main
struct BlindAndBloomPhoneApp: App {
    @State private var store: AppStore
    @Environment(\.scenePhase) private var phase

    init() {
        Fonts.register()
        // Respect the silent switch and leave the player's own music running.
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
        _store = State(initialValue: AppStore())
    }

    var body: some Scene {
        WindowGroup {
            PhoneRoot()
                .environment(store)
        }
        .onChange(of: phase) { _, p in
            guard p == .active, store.today != nil else { return }
            store.clock = Date()
            Task { await store.refreshAll() }
        }
    }
}

struct PhoneRoot: View {
    @Environment(AppStore.self) private var store

    var body: some View {
        @Bindable var store = store
        let theme = store.theme
        Group {
            if !store.hasKey || (store.attempted && !store.connected && store.today == nil) {
                ConnectView()
            } else if store.today == nil {
                ZStack { FeltBackground(); ProgressView() }
            } else {
                TabView(selection: $store.tab) {
                    PhoneTable().phoneTab(.table, "suit.club.fill", theme)
                    PhonePlan().phoneTab(.plan, "list.bullet", theme)
                    if store.isOpen(.shop) { PhoneShop().phoneTab(.shop, "bag.fill", theme) }
                    PhoneYou().phoneTab(.you, "person.fill", theme)
                }
            }
        }
        .foregroundStyle(theme.ink)
        // at the top, so it never sits on Play
        .overlay(alignment: .top) { ToastView().padding(.horizontal, 16).padding(.top, 4) }
        .sheet(item: $store.measuring) { task in
            MeasureSheet(task: task)
                .environment(\.theme, theme)
                .presentationDetents([.medium])
        }
        .task { await store.refreshAll() }
        .task {
            // The same minute tick as the Mac app: day/night switch, and changes made elsewhere.
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(60))
                store.clock = Date()
                if store.connected { await store.refreshAll() }
            }
        }
        .sensoryFeedback(.selection, trigger: store.selectedCards)
        .sensoryFeedback(.impact(weight: .medium), trigger: store.scorePop?.id) { _, new in new != nil }
        .animation(.easeInOut(duration: 0.25), value: theme.id)
        .environment(\.theme, theme)
        .preferredColorScheme(theme.colorScheme)
        .tint(theme.accent)
    }
}

private extension View {
    func phoneTab(_ tab: Tab, _ icon: String, _ theme: Theme) -> some View {
        self.tabItem { Label(tab.rawValue, systemImage: icon) }
            .tag(tab)
            .toolbarBackground(theme.rail, for: .tabBar)
    }
}

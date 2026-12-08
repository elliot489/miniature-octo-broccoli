import SwiftUI

@main
struct BlindAndBloomApp: App {
    @State private var store: AppStore

    init() {
        Fonts.register()
        _store = State(initialValue: AppStore())
    }

    var body: some Scene {
        WindowGroup("Blind & Bloom") {
            RootView()
                .environment(store)
                .frame(minWidth: 1240, minHeight: 760)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1440, height: 960)
        .commands {
            CommandGroup(after: .newItem) {
                Button("Draw a Hand") { Task { await store.draw() } }
                    .keyboardShortcut("d", modifiers: [.command])
                Button("Refresh") { Task { await store.refreshAll() } }
                    .keyboardShortcut("r", modifiers: [.command])
            }
            CommandMenu("Go") {
                ForEach(Array(Tab.allCases.enumerated()), id: \.element) { i, tab in
                    Button(tab.rawValue) { store.tab = tab }
                        .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: [.command])
                }
            }
        }
    }
}

import SwiftUI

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
                        .frame(width: Platform.isPhone ? 230 : 360, height: Platform.isPhone ? 230 : 360)
                        .mask(VStack(spacing: 8) { ForEach(0..<26, id: \.self) { _ in Rectangle().frame(height: 6) } })
                        .opacity(0.1)  // low enough that the Projects/Goals bars stay readable over it
                        .position(x: geo.size.width - (Platform.isPhone ? 50 : 120), y: 170)
                }
            }
        }
        .ignoresSafeArea()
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
            .transition(.move(edge: Platform.isPhone ? .top : .bottom).combined(with: .opacity))
            .id(t.id)
            .task(id: t.id) {
                try? await Task.sleep(for: .seconds(t.undo == nil && !t.isError ? 3 : 6))
                if store.toast?.id == t.id { withAnimation { store.toast = nil } }
            }
        }
    }
}

struct QuietButton: View {
    @Environment(\.theme) private var theme
    var title: String
    var action: () -> Void
    init(_ title: String, action: @escaping () -> Void) { self.title = title; self.action = action }
    var body: some View {
        Button(action: action) {
            Text(title).font(.system(size: 13, weight: .medium))
                .padding(.horizontal, Platform.isPhone ? 14 : 10).padding(.vertical, Platform.isPhone ? 9 : 5)
                .background(RoundedRectangle(cornerRadius: 7).fill(theme.secondary))
        }
        .buttonStyle(.plain)
    }
}

struct PrimaryButton: View {
    @Environment(\.theme) private var theme
    var title: String
    var action: () -> Void
    init(_ title: String, action: @escaping () -> Void) { self.title = title; self.action = action }
    var body: some View {
        Button(action: action) {
            Text(title).font(.system(size: 14, weight: .semibold))
                .foregroundStyle(theme.accentInk)
                .padding(.horizontal, 18).padding(.vertical, 9)
                .background(RoundedRectangle(cornerRadius: 10).fill(theme.accent))
        }
        .buttonStyle(.plain)
    }
}

import SwiftUI

struct ThemeSwatch: View {
    @Environment(\.theme) private var current
    var t: Theme
    var selected: Bool

    var body: some View {
        HStack(spacing: 14) {
            ZStack {
                RadialGradient(colors: [t.feltTop, t.feltBottom], center: .center, startRadius: 0, endRadius: 60)
                RoundedRectangle(cornerRadius: 5).fill(t.paper1).frame(width: 30, height: 42)
                    .rotationEffect(.degrees(-8)).offset(x: -10, y: 4)
                RoundedRectangle(cornerRadius: 5).fill(t.paper1).frame(width: 30, height: 42)
                    .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(t.accent, lineWidth: 2))
                    .offset(x: 10)
                Text("65").font(t.display(14)).foregroundStyle(t.chips).offset(x: 6, y: -10)
            }
            .frame(width: 72, height: 72)
            .clipShape(RoundedRectangle(cornerRadius: 12))
            VStack(alignment: .leading, spacing: 3) {
                Text(t.name).font(.system(size: 15, weight: .semibold))
                Text(t.subtitle).font(.system(size: 12)).foregroundStyle(current.dim)
            }
            Spacer(minLength: 0)
            Circle()
                .strokeBorder(current.dim, lineWidth: selected ? 0 : 1.5)
                .background(Circle().fill(selected ? current.accent : .clear))
                .frame(width: 20, height: 20)
        }
        .padding(14)
        .frame(maxWidth: Platform.isPhone ? .infinity : 260)
        .background(RoundedRectangle(cornerRadius: 16).fill(current.secondary))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(selected ? current.accent : .clear, lineWidth: 2))
        .contentShape(Rectangle())
    }
}

struct MeterCard: View {
    @Environment(\.theme) private var theme
    var m: Meter
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text(m.name).font(.system(size: 15, weight: .semibold))
                Spacer()
                Text("Level").font(.system(size: 12)).foregroundStyle(theme.dim)
                Text("\(m.level)").font(theme.display(28))
            }
            VStack(alignment: .leading, spacing: 4) {
                Text("Recent activity").font(.system(size: 12)).foregroundStyle(theme.dim)
                ProgressBar(value: max(0, m.meter) / 100, color: Color(hex: m.color), height: 8)
            }
            VStack(alignment: .leading, spacing: 4) {
                Text("To next level").font(.system(size: 12)).foregroundStyle(theme.dim)
                ProgressBar(value: m.levelProgress > 1 ? m.levelProgress / 100 : m.levelProgress, color: theme.gold, height: 4)
            }
        }
        .padding(18)
        .frame(maxWidth: Platform.isPhone ? .infinity : 300)
        .background(RoundedRectangle(cornerRadius: 16).fill(theme.secondary))
    }
}

struct RadarChart: View {
    @Environment(\.theme) private var theme
    var axes: [RadarAxis]

    var body: some View {
        GeometryReader { geo in
            let c = CGPoint(x: geo.size.width / 2, y: geo.size.height / 2)
            let r = min(geo.size.width, geo.size.height) / 2 - 34
            let n = max(axes.count, 3)
            let pt: (Int, Double) -> CGPoint = { i, v in
                let a = Double(i) / Double(n) * 2 * .pi - .pi / 2
                return CGPoint(x: c.x + CGFloat(cos(a) * v) * r, y: c.y + CGFloat(sin(a) * v) * r)
            }
            ZStack {
                ForEach([0.25, 0.5, 0.75, 1.0], id: \.self) { lvl in
                    Path { p in
                        for i in 0..<n { i == 0 ? p.move(to: pt(i, lvl)) : p.addLine(to: pt(i, lvl)) }
                        p.closeSubpath()
                    }
                    .stroke(theme.ink.opacity(0.12), lineWidth: 1)
                }
                if !axes.isEmpty {
                    let shape = Path { p in
                        for (i, a) in axes.enumerated() {
                            let v = max(0.03, min(1, a.value / 100))
                            i == 0 ? p.move(to: pt(i, v)) : p.addLine(to: pt(i, v))
                        }
                        p.closeSubpath()
                    }
                    shape.fill(theme.chips.opacity(0.25))
                    shape.stroke(theme.chips, lineWidth: 2)
                    ForEach(Array(axes.enumerated()), id: \.offset) { i, a in
                        Text(a.name).font(.system(size: 12)).foregroundStyle(theme.dim)
                            .position(pt(i, 1.2))
                    }
                }
            }
        }
        .accessibilityElement()
        .accessibilityLabel(axes.map { "\($0.name) \(Int($0.value))" }.joined(separator: ", "))
    }
}

struct BadgeTile: View {
    @Environment(\.theme) private var theme
    var badge: Badge

    var rarityColor: Color {
        switch badge.rarity {
        case "uncommon": return Color(hex: "#3fae6a")
        case "rare": return Color(hex: "#e0533d")
        case "legendary": return Color(hex: "#9b59d0")
        default: return theme.chips
        }
    }

    var body: some View {
        let earned = badge.earned == true
        VStack(alignment: .leading, spacing: 4) {
            Text(earned ? badge.name : "?").font(.system(size: 14, weight: .semibold))
            Text(badge.description ?? "").font(.system(size: 12)).foregroundStyle(theme.dim).lineLimit(2)
            Text(badge.rarity.capitalized).font(.system(size: 11, weight: .semibold)).foregroundStyle(rarityColor)
        }
        .padding(14)
        .frame(maxWidth: .infinity, minHeight: 96, alignment: .topLeading)
        .background(RoundedRectangle(cornerRadius: 12).fill(theme.secondary))
        .opacity(earned ? 1 : 0.45)
    }
}

struct ConnectionForm: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var url = ""
    @State private var key = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Server").font(theme.heading(24))
            TextField("Server address", text: $url, prompt: Platform.serverPrompt).textFieldStyle(.roundedBorder).urlEntry().frame(maxWidth: 420)
            SecureField("API key", text: $key).textFieldStyle(.roundedBorder).frame(maxWidth: 420)
            HStack(spacing: 14) {
                QuietButton("Save and reconnect") { Task { await store.saveConnection(url: url, key: key) } }
                if store.connected {
                    Label("Connected", systemImage: "checkmark.circle.fill").foregroundStyle(theme.gold)
                } else if let e = store.connectionError {
                    Text(e).foregroundStyle(theme.multLight).lineLimit(2)
                }
            }
            .font(.system(size: 13))
        }
        .onAppear { url = store.baseURL; key = store.apiKey }
    }
}

/// First run, or when the server can't be reached.
struct ConnectView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var url = ""
    @State private var key = ""
    @State private var busy = false

    var body: some View {
        ZStack {
            FeltBackground()
            VStack(alignment: .leading, spacing: 16) {
                HStack(spacing: 6) {
                    Text("Blind").font(theme.heading(30))
                    Text("&").font(theme.heading(30)).foregroundStyle(theme.gold)
                    Text("Bloom").font(theme.heading(30))
                }
                Text("Connect to your balatro-todo server.").foregroundStyle(theme.dim)
                TextField("Server address", text: $url, prompt: Platform.serverPrompt).textFieldStyle(.roundedBorder).urlEntry()
                SecureField("API key", text: $key).textFieldStyle(.roundedBorder)
                    .onSubmit(connect)
                Text("Make a key with  balatro-todo key create --name \(Platform.isPhone ? "iphone" : "mac") --scope write")
                    .font(.system(size: 12, design: .monospaced)).foregroundStyle(theme.dim)
                if let e = store.connectionError {
                    Text(e).font(.system(size: 13)).foregroundStyle(theme.multLight)
                }
                HStack {
                    Spacer()
                    if busy { ProgressView().controlSize(.small) }
                    PrimaryButton("Connect", action: connect)
                        .disabled(key.isEmpty || url.isEmpty || busy)
                }
            }
            .padding(Platform.isPhone ? 24 : 36)
            .frame(maxWidth: 480)
            .background(RoundedRectangle(cornerRadius: 22).fill(theme.rail).shadow(radius: 30, y: 16))
            .padding(Platform.isPhone ? 16 : 0)
        }
        .onAppear { url = store.baseURL; key = store.apiKey }
    }

    func connect() {
        busy = true
        Task {
            await store.saveConnection(url: url, key: key)
            busy = false
        }
    }
}

/// A separate table for trying things out: random tasks, limitless money, every feature open.
struct DemoSection: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var confirmReset = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Demo mode").font(theme.heading(24))
            Text("Switches to a separate demo table with randomly dealt tasks and limitless money, so you can try jokers, wrappers and packs. Your real tasks, coins and scores are not touched.")
                .font(.system(size: 14)).foregroundStyle(theme.dim)
                .fixedSize(horizontal: false, vertical: true)
            Toggle("Play on the demo table", isOn: Binding(get: { store.demoMode }, set: { on in Task { await store.setDemo(on) } }))
                .toggleStyle(.switch)
                .font(.system(size: 14))
            if store.demoMode {
                HStack(spacing: 10) {
                    QuietButton("Deal 12 random tasks") { Task { await store.dealDemo(12) } }
                    QuietButton("Wipe the demo table") { confirmReset = true }
                }
            }
        }
        .confirmationDialog("Wipe the demo table?", isPresented: $confirmReset) {
            Button("Wipe it", role: .destructive) { Task { await store.resetDemo() } }
        } message: {
            Text("Only the demo table is cleared. Your real table stays as it is.")
        }
    }
}

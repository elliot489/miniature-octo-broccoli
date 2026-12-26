import SwiftUI

struct PhonePlan: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var section: PlanSection = .queue
    @State private var creating = false

    var sections: [PlanSection] {
        PlanSection.allCases.filter { $0 != .projects || store.isOpen(.projects) }
    }

    var newLabel: String {
        switch section {
        case .queue: return "New task"
        case .projects: return "New project"
        case .goals: return "New goal"
        }
    }

    var body: some View {
        ZStack {
            FeltBackground()
            VStack(alignment: .leading, spacing: 14) {
                HStack {
                    Text("Plan").font(theme.heading(32))
                    Spacer()
                    PrimaryButton(newLabel) { creating = true }
                }
                .padding(.horizontal, 22).padding(.top, 8)
                HStack(spacing: 6) {
                    ForEach(sections) { s in
                        Button { section = s } label: {
                            Text(s.rawValue).font(.system(size: 14, weight: .medium))
                                .frame(maxWidth: .infinity).padding(.vertical, 10)
                                .background(Capsule().fill(section == s ? theme.ink : theme.secondary))
                                .foregroundStyle(section == s ? theme.rail : theme.dim)
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(section == s ? .isSelected : [])
                    }
                }
                .padding(.horizontal, 22)

                switch section {
                case .queue: PhoneQueue()
                case .projects: cards { projects }
                case .goals: cards { goals }
                }
            }
        }
        .sheet(isPresented: $creating) {
            Group {
                switch section {
                case .queue: AddTaskSheet().presentationDetents([.medium, .large])
                case .projects: ProjectSheet()
                case .goals: GoalSheet()
                }
            }
            .environment(\.theme, theme)
        }
    }

    func cards<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) { content() }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16).padding(.bottom, 24)
        }
        .refreshable { await store.refreshAll() }
        .scrollDismissesKeyboard(.interactively)
    }

    @ViewBuilder var projects: some View {
        if store.projects.isEmpty {
            hint("No projects yet. A project is a deck of steps: only the next one is dealt, and clearing the last pays a coin bonus.")
        }
        ForEach(store.projects.filter { $0.status == "active" }) { ProjectCard(project: $0) }
        let rest = store.projects.filter { $0.status != "active" }
        if !rest.isEmpty {
            Label2("Shelved and completed").padding(.top, 8).padding(.leading, 6)
            ForEach(rest) { ProjectCard(project: $0) }
        }
    }

    @ViewBuilder var goals: some View {
        if store.goals.isEmpty {
            hint("No goals yet. A goal gathers tasks between two dates, and can track a habit like running twice a week.")
        }
        ForEach(store.goals.filter { $0.status == "active" }) { GoalCard(goal: $0) }
        let rest = store.goals.filter { $0.status != "active" }
        if !rest.isEmpty {
            Label2("Finished").padding(.top, 8).padding(.leading, 6)
            ForEach(rest) { GoalCard(goal: $0) }
        }
    }

    func hint(_ s: String) -> some View {
        Text(s).font(.system(size: 15)).foregroundStyle(theme.dim).padding(.horizontal, 6)
    }
}

/// The queue by day. Tap to edit, swipe right to draw, swipe left for more, hold and drag to
/// reorder the deck.
struct PhoneQueue: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var editing: TaskItem?
    @State private var splitting: TaskItem?

    var body: some View {
        List {
            if store.queue.isEmpty {
                Text("Nothing planned. New tasks go to the bottom of the deck; give one a day and it waits here until then.")
                    .font(.system(size: 15)).foregroundStyle(theme.dim)
                    .listRowBackground(Color.clear).listRowSeparator(.hidden)
            }
            ForEach(DueBucket.allCases) { b in
                let ts = store.tasks(in: b)
                if !ts.isEmpty {
                    Section {
                        ForEach(ts) { row($0) }
                            .onMove(perform: b == .anytime ? { from, to in store.moveInDeck(ts, from, to) } : nil)
                    } header: {
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text(b.rawValue).font(theme.heading(19)).foregroundStyle(theme.ink)
                            Text("\(ts.count)").font(.system(size: 13, weight: .semibold)).foregroundStyle(theme.gold)
                        }
                        .textCase(nil)
                        .padding(.leading, 6)
                    }
                    .listSectionSeparator(.hidden)
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .refreshable { await store.refreshAll() }
        .sheet(item: $editing) { t in TaskEditSheet(task: t).environment(\.theme, theme) }
        .sheet(item: $splitting) { t in SplitSheet(task: t).environment(\.theme, theme) }
    }

    func row(_ task: TaskItem) -> some View {
        let subtitle = store.queueSubtitle(task)
        let inHand = store.inHand(task)
        return HStack(spacing: 10) {
            Button { editing = task } label: {
                HStack(spacing: 12) {
                    Text("\(task.baseChips)").font(theme.display(20)).foregroundStyle(theme.chipsLight).frame(width: 34, alignment: .leading)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(task.title).font(.system(size: 16)).lineLimit(2)
                        HStack(spacing: 6) {
                            if task.overdue == true { tag("overdue", theme.multLight) }
                            if inHand { tag("in hand", theme.gold) } else if task.returned == true { tag("returned", theme.dim) }
                            if !subtitle.isEmpty { Text(subtitle).font(.system(size: 12)).foregroundStyle(theme.dim).lineLimit(1) }
                        }
                    }
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .opacity(task.ready == false ? 0.6 : 1)
            .accessibilityHint("Edits the task")
            Menu {
                if !inHand { Button("Draw into today's hand", systemImage: "hand.draw") { Task { await store.drawTask(task.id) } } }
                Button("Move to top", systemImage: "arrow.up.to.line") { Task { await store.moveToTop(task.id) } }
                ScheduleMenu(task: task)
                Button("Edit…", systemImage: "pencil") { editing = task }
                Button("Split into subtasks…", systemImage: "square.split.1x2") { splitting = task }
                Divider()
                Button("Drop", systemImage: "trash", role: .destructive) { Task { await store.drop(task) } }
            } label: {
                Image(systemName: "ellipsis").foregroundStyle(theme.dim).menuHitArea()
            }
            .accessibilityLabel("More for \(task.title)")
        }
        .padding(.vertical, 4)
        .listRowBackground(Color.clear)
        .listRowSeparatorTint(theme.dash)
        .listRowInsets(EdgeInsets(top: 4, leading: 22, bottom: 4, trailing: 14))
        .swipeActions(edge: .leading) {
            if !inHand { Button("Draw") { Task { await store.drawTask(task.id) } }.tint(theme.chips) }
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            Button("Drop") { Task { await store.drop(task) } }.tint(Color(hex: "#b3362b"))
            Button("Top") { Task { await store.moveToTop(task.id) } }.tint(theme.deck2)
        }
    }

    func tag(_ s: String, _ c: Color) -> some View {
        Text(s).font(.system(size: 12, weight: .semibold)).foregroundStyle(c).fixedSize()
    }
}

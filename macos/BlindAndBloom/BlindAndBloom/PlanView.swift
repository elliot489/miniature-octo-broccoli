import SwiftUI

struct PlanView: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var section: PlanSection = .queue

    var sections: [PlanSection] {
        PlanSection.allCases.filter { $0 != .projects || store.isOpen(.projects) }
    }

    var body: some View {
        ZStack {
            FeltBackground()
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .firstTextBaseline, spacing: 28) {
                    Text("Plan").font(theme.heading(34))
                    HStack(spacing: 6) {
                        ForEach(sections) { s in
                            Button { section = s } label: {
                                Text(s.rawValue).font(.system(size: 14, weight: .medium))
                                    .padding(.horizontal, 16).padding(.vertical, 8)
                                    .background(Capsule().fill(section == s ? theme.ink : theme.secondary))
                                    .foregroundStyle(section == s ? theme.rail : theme.dim)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    Spacer()
                }
                .padding(.horizontal, 56).padding(.top, 40).padding(.bottom, 24)

                switch section {
                case .queue: QueueList()
                case .projects: ProjectsList()
                case .goals: GoalsList()
                }
            }
        }
    }
}

// MARK: - Queue

struct QueueList: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var editing: TaskItem?
    @State private var splitting: TaskItem?

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            QuickAdd().frame(maxWidth: 720)
                .padding(.horizontal, 56)
            if !store.isOpen(.projects) {
                Text("Big job? Split a task into subtasks from its menu. Projects open when your queue holds 10 cards.")
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
                    .padding(.horizontal, 56)
            }
            if store.queue.isEmpty {
                Text("Nothing planned. New tasks go to the bottom of the deck; give one a day and it waits here until then.")
                    .foregroundStyle(theme.dim)
                    .padding(.horizontal, 56).padding(.top, 20)
                Spacer()
            } else {
                List {
                    ForEach(DueBucket.allCases) { b in
                        let ts = store.tasks(in: b)
                        if !ts.isEmpty {
                            Section {
                                ForEach(ts) { t in
                                    QueueRow(task: t, onEdit: { editing = t }, onSplit: { splitting = t })
                                        .listRowBackground(Color.clear)
                                        .listRowSeparator(.hidden)
                                        .listRowInsets(EdgeInsets(top: 0, leading: 44, bottom: 0, trailing: 44))
                                }
                                .onMove(perform: b == .anytime ? { from, to in store.moveInDeck(ts, from, to) } : nil)
                            } header: {
                                HStack(alignment: .firstTextBaseline, spacing: 10) {
                                    Text(b.rawValue).font(theme.heading(20)).foregroundStyle(theme.ink)
                                    Text("\(ts.count)").font(.system(size: 13, weight: .semibold)).foregroundStyle(theme.gold)
                                    Text(b.note).font(.system(size: 12)).foregroundStyle(theme.dim)
                                }
                                .padding(.leading, 56 - 44 + 12).padding(.top, 14).padding(.bottom, 4)
                            }
                        }
                    }
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
            }
        }
        .sheet(item: $editing) { t in TaskEditSheet(task: t).environment(\.theme, theme) }
        .sheet(item: $splitting) { t in SplitSheet(task: t).environment(\.theme, theme) }
    }
}

struct QueueRow: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var task: TaskItem
    var onEdit: () -> Void
    var onSplit: () -> Void
    @State private var hover = false

    var inHand: Bool { store.inHand(task) }

    var body: some View {
        HStack(spacing: 14) {
            Text("\(task.baseChips)").font(theme.display(20)).foregroundStyle(theme.chipsLight).frame(width: 40, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    Text(task.title).font(.system(size: 15))
                    if task.overdue == true {
                        Text("overdue").font(.system(size: 11, weight: .semibold)).foregroundStyle(theme.multLight)
                    }
                    if inHand {
                        Text("in hand").font(.system(size: 11, weight: .semibold)).foregroundStyle(theme.gold)
                    } else if task.returned == true {
                        Text("returned").font(.system(size: 11, weight: .semibold)).foregroundStyle(theme.dim)
                    }
                }
                let subtitle = store.queueSubtitle(task)
                if !subtitle.isEmpty {
                    Text(subtitle).font(.system(size: 12)).foregroundStyle(theme.dim).lineLimit(1)
                }
            }
            .opacity(task.ready == false ? 0.55 : 1)
            Spacer()
            HStack(spacing: 4) {
                if !inHand {
                    QuietButton("Draw") { Task { await store.drawTask(task.id) } }
                }
                QuietButton("Top") { Task { await store.moveToTop(task.id) } }
                Menu {
                    ScheduleMenu(task: task)
                    Button("Edit…", action: onEdit)
                    Button("Split into subtasks…", action: onSplit)
                    Divider()
                    Button("Drop") { Task { await store.drop(task) } }
                } label: {
                    Image(systemName: "ellipsis").frame(width: 28, height: 24)
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
            }
            .opacity(hover ? 1 : 0)
        }
        .padding(.vertical, 10).padding(.horizontal, 12)
        .background(RoundedRectangle(cornerRadius: 10).fill(hover ? theme.secondary : .clear))
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .contextMenu {
            Button("Draw into today's hand") { Task { await store.drawTask(task.id) } }
            Button("Move to top") { Task { await store.moveToTop(task.id) } }
            ScheduleMenu(task: task)
            Button("Edit…", action: onEdit)
            Button("Split into subtasks…", action: onSplit)
            Divider()
            Button("Drop") { Task { await store.drop(task) } }
        }
    }
}

// MARK: - Projects

struct ProjectsList: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var creating = false
    @State private var showDone = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    Text("A project is a deck of steps. Only the next step is dealt into the queue; clear the last for a coin bonus.")
                        .font(.system(size: 13)).foregroundStyle(theme.dim)
                    Spacer()
                    PrimaryButton("New project") { creating = true }
                }
                let active = store.projects.filter { $0.status == "active" }
                let shelved = store.projects.filter { $0.status == "shelved" }
                let done = store.projects.filter { $0.status == "completed" }
                if store.projects.isEmpty {
                    Text("No projects yet.").foregroundStyle(theme.dim)
                }
                ForEach(active) { ProjectCard(project: $0) }
                if !shelved.isEmpty {
                    Label2("Shelved").padding(.top, 12)
                    ForEach(shelved) { ProjectCard(project: $0) }
                }
                if !done.isEmpty {
                    Button(showDone ? "Hide completed (\(done.count))" : "Show completed (\(done.count))") { showDone.toggle() }
                        .buttonStyle(.plain).foregroundStyle(theme.dim).padding(.top, 12)
                    if showDone { ForEach(done) { ProjectCard(project: $0) } }
                }
            }
            .padding(.horizontal, 56).padding(.bottom, 40)
            .frame(maxWidth: 900, alignment: .leading)
        }
        .sheet(isPresented: $creating) { ProjectSheet().environment(\.theme, theme) }
    }
}

// MARK: - Goals

struct GoalsList: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var creating = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    Text("A goal gathers tasks between two dates. It can also track a habit, like running twice a week.")
                        .font(.system(size: 13)).foregroundStyle(theme.dim)
                    Spacer()
                    PrimaryButton("New goal") { creating = true }
                }
                if store.goals.isEmpty {
                    Text("No goals yet. Try one for the next six weeks.").foregroundStyle(theme.dim)
                }
                ForEach(store.goals.filter { $0.status == "active" }) { GoalCard(goal: $0) }
                let other = store.goals.filter { $0.status != "active" }
                if !other.isEmpty {
                    Label2("Finished").padding(.top, 12)
                    ForEach(other) { GoalCard(goal: $0) }
                }
            }
            .padding(.horizontal, 56).padding(.bottom, 40)
            .frame(maxWidth: 900, alignment: .leading)
        }
        .sheet(isPresented: $creating) { GoalSheet().environment(\.theme, theme) }
    }
}

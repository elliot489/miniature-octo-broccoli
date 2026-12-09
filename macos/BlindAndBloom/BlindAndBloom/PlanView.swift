import SwiftUI

enum PlanSection: String, CaseIterable, Identifiable {
    case queue = "Queue", projects = "Projects", goals = "Goals"
    var id: String { rawValue }
}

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

/// Where a task sits on the calendar. Sections only show when they hold something.
enum DueBucket: String, CaseIterable, Identifiable {
    case today = "Today", tomorrow = "Tomorrow", thisWeek = "This week", nextWeek = "Next week", later = "Later", anytime = "Anytime"
    var id: String { rawValue }

    var note: String {
        switch self {
        case .today: return "Dealt into today's hand"
        case .anytime: return "The deck, top first. Drag to reorder"
        default: return "Not in the deck yet. Draw one early if you like"
        }
    }

    static func of(_ task: TaskItem, now: Date = Date()) -> DueBucket {
        guard let d = Dates.parse(task.scheduledDate) else { return .anytime }
        let cal = Dates.calendar
        let today = cal.startOfDay(for: now)
        let day = cal.startOfDay(for: d)
        if day <= today { return .today }
        if day == cal.date(byAdding: .day, value: 1, to: today) { return .tomorrow }
        let next = Dates.nextMonday
        if day < next { return .thisWeek }
        if day < cal.date(byAdding: .day, value: 7, to: next)! { return .nextWeek }
        return .later
    }
}

struct QueueList: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    @State private var editing: TaskItem?
    @State private var splitting: TaskItem?

    func tasks(in b: DueBucket) -> [TaskItem] {
        let ts = store.queue.filter { DueBucket.of($0) == b }
        // dated sections run by date; the deck keeps its own order
        return b == .anytime ? ts : ts.sorted { ($0.scheduledDate ?? "") < ($1.scheduledDate ?? "") }
    }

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
                        let ts = tasks(in: b)
                        if !ts.isEmpty {
                            Section {
                                ForEach(ts) { t in
                                    QueueRow(task: t, onEdit: { editing = t }, onSplit: { splitting = t })
                                        .listRowBackground(Color.clear)
                                        .listRowSeparator(.hidden)
                                        .listRowInsets(EdgeInsets(top: 0, leading: 44, bottom: 0, trailing: 44))
                                }
                                .onMove(perform: b == .anytime ? { from, to in moveInDeck(ts, from, to) } : nil)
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

    /// Reorder within the Anytime section, keeping the rest of the queue where it was.
    func moveInDeck(_ section: [TaskItem], _ from: IndexSet, _ to: Int) {
        var ids = section.map(\.id)
        ids.move(fromOffsets: from, toOffset: to)
        let pos = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($1, $0) })
        var moved = store.queue
        let slots = moved.indices.filter { pos[moved[$0].id] != nil }
        let ordered = moved.filter { pos[$0.id] != nil }.sorted { pos[$0.id]! < pos[$1.id]! }
        for (slot, t) in zip(slots, ordered) { moved[slot] = t }
        store.queue = moved
        Task { await store.reorderQueue(ids) }
    }
}

struct QueueRow: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var task: TaskItem
    var onEdit: () -> Void
    var onSplit: () -> Void
    @State private var hover = false

    var inHand: Bool { store.today?.hand.contains { $0.id == task.id } ?? false }

    var subtitle: String {
        var parts: [String] = []
        if let a = task.area { parts.append(a) }
        if let p = task.path, !p.isEmpty { parts.append(p.joined(separator: " › ")) }
        if let s = task.scheduledDate, task.ready == false { parts.append("for \(Dates.friendly(s) ?? s)") }
        if let d = Dates.friendly(task.dueDate) { parts.append("due \(d)") }
        if let g = task.goalId, let goal = store.goals.first(where: { $0.id == g }) { parts.append(goal.title) }
        return parts.joined(separator: " · ")
    }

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

/// Schedule submenu for a task row.
struct ScheduleMenu: View {
    @Environment(AppStore.self) private var store
    var task: TaskItem

    var body: some View {
        let cal = Calendar.current
        let today = cal.startOfDay(for: Date())
        Menu("Schedule") {
            Button("Today") { Task { await store.schedule(task.id, today) } }
            Button("Tomorrow") { Task { await store.schedule(task.id, cal.date(byAdding: .day, value: 1, to: today)) } }
            Button("Next week") { Task { await store.schedule(task.id, Dates.nextMonday) } }
            if task.scheduledDate != nil {
                Divider()
                Button("Anytime (back in the deck)") { Task { await store.schedule(task.id, nil) } }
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
                .padding(.horizontal, 10).padding(.vertical, 5)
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

struct ProjectCard: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var project: Project
    @State private var newStep = ""

    var steps: [TaskItem] { (project.steps ?? []).filter { $0.status != "dropped" } }

    func move(_ id: Int, by delta: Int) {
        var ids = steps.map(\.id)
        guard let i = ids.firstIndex(of: id) else { return }
        let j = i + delta
        guard j >= 0 && j < ids.count else { return }
        ids.swapAt(i, j)
        Task { await store.reorderSteps(project.id, ids: ids) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text(project.title).font(theme.heading(20))
                if let a = project.area { Text(a).font(.system(size: 12)).foregroundStyle(theme.dim) }
                if let d = Dates.friendly(project.dueDate) { Text("due \(d)").font(.system(size: 12)).foregroundStyle(theme.dim) }
                Spacer()
                Text("\(project.stepsDone ?? 0)/\(project.stepsTotal ?? 0)").foregroundStyle(theme.dim)
                Menu {
                    if project.status == "active" {
                        Button("Shelve") { Task { await store.setProjectStatus(project.id, "shelved") } }
                    } else {
                        Button("Make active") { Task { await store.setProjectStatus(project.id, "active") } }
                    }
                    if project.status != "completed" {
                        Button("Mark complete") { Task { await store.setProjectStatus(project.id, "completed") } }
                    }
                } label: { Image(systemName: "ellipsis") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            }
            StepPips(done: project.stepsDone ?? 0, total: project.stepsTotal ?? 0)
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Array(steps.enumerated()), id: \.element.id) { i, s in
                    let isNext = project.nextStep?.id == s.id
                    let locked = s.unlocked == false && !s.isDone
                    HStack(spacing: 10) {
                        Text("\(i + 1)").font(theme.display(14)).foregroundStyle(theme.dim).frame(width: 22, alignment: .trailing)
                        Text(s.title)
                            .strikethrough(s.isDone, color: theme.dim)
                            .foregroundStyle(s.isDone ? theme.dim : theme.ink)
                            .fontWeight(isNext ? .semibold : .regular)
                        if isNext { Text("next").font(.system(size: 11, weight: .semibold)).foregroundStyle(theme.gold) }
                        Spacer()
                        Text("\(s.baseChips)").font(.system(size: 12)).foregroundStyle(theme.chipsLight)
                    }
                    .font(.system(size: 14))
                    .opacity(locked ? 0.5 : 1)
                    .padding(.vertical, 4)
                    .contentShape(Rectangle())
                    .contextMenu {
                        if !s.isDone {
                            Button("Draw into today's hand") { Task { await store.drawTask(s.id) } }
                            Button("Move up") { move(s.id, by: -1) }.disabled(i == 0)
                            Button("Move down") { move(s.id, by: 1) }.disabled(i == steps.count - 1)
                            Divider()
                            Button("Drop step") { Task { await store.drop(s) } }
                        } else {
                            Button("Undo completion") { Task { await store.reopen(s.id) } }
                        }
                    }
                }
            }
            if project.status != "completed" {
                HStack {
                    Image(systemName: "plus").foregroundStyle(theme.dim)
                    TextField("Add a step…", text: $newStep).textFieldStyle(.plain)
                        .onSubmit {
                            let t = newStep.trimmingCharacters(in: .whitespaces)
                            guard !t.isEmpty else { return }
                            newStep = ""
                            Task { await store.addSteps(project.id, steps: [t]) }
                        }
                }
                .font(.system(size: 14))
                .padding(.top, 4)
            }
        }
        .padding(20)
        .background(RoundedRectangle(cornerRadius: 16).fill(theme.secondary))
        .opacity(project.status == "shelved" ? 0.7 : 1)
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

struct GoalCard: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var goal: Goal
    @State private var newTask = ""
    @State private var logging = false
    @State private var editingDates = false

    var dateRange: String {
        let f = DateFormatter(); f.dateFormat = "d MMM"
        let s = Dates.parse(goal.startDate).map { f.string(from: $0) } ?? goal.startDate
        let e = Dates.parse(goal.endDate).map { f.string(from: $0) } ?? goal.endDate
        return "\(s) – \(e)"
    }

    var body: some View {
        let done = goal.progress?.tasksDone ?? 0
        let total = goal.progress?.tasksTotal ?? 0
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                Text(goal.title).font(theme.heading(20))
                if let a = goal.area { Text(a).font(.system(size: 12)).foregroundStyle(theme.dim) }
                Spacer()
                Text(dateRange + (goal.status == "active" ? " · \(goal.daysLeft ?? 0) days left" : " · \(goal.status)"))
                    .font(.system(size: 13)).foregroundStyle(theme.dim)
                Menu {
                    Button("Change dates…") { editingDates = true }
                    if goal.isNumberBased { Button("Log a measurement…") { logging = true } }
                    if let h = goal.habit, h.today > 0 { Button("Undo today's check-in") { Task { await store.undoCheckIn(goal) } } }
                    if goal.status == "active" {
                        Button("Mark complete") { Task { await store.patchGoal(goal.id, ["status": "completed"]) } }
                    }
                } label: { Image(systemName: "ellipsis") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            }

            if let h = goal.habit {
                HabitRow(goal: goal, habit: h)
            }

            if !goal.isHabit || total > 0 {
            HStack(spacing: 24) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Tasks \(done)/\(total)").font(.system(size: 12)).foregroundStyle(theme.dim)
                    ProgressBar(value: Double(done) / Double(max(1, total)), color: theme.gold, height: 6)
                }
                VStack(alignment: .leading, spacing: 6) {
                    Text("Time \(Int(goal.timeElapsedPct ?? 0))%").font(.system(size: 12)).foregroundStyle(theme.dim)
                    ProgressBar(value: (goal.timeElapsedPct ?? 0) / 100, color: theme.dim, height: 6)
                }
            }
            }

            if goal.isNumberBased {
                let latest = goal.measurements?.last
                let first = goal.measurements?.first
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(goal.metricName ?? "").foregroundStyle(theme.dim)
                    if let first, let latest, goal.measurements!.count > 1 {
                        Text(fmt(first.value)).font(theme.display(22)).foregroundStyle(theme.dim)
                        Text("→").foregroundStyle(theme.dim)
                        Text(fmt(latest.value)).font(theme.display(22))
                    } else if let latest {
                        Text(fmt(latest.value)).font(theme.display(22))
                    } else {
                        Text("no measurement yet").foregroundStyle(theme.dim)
                    }
                    if let t = goal.targetValue {
                        Text("target \(fmt(t)) \(goal.metricUnit ?? "")").foregroundStyle(theme.gold)
                    }
                    Spacer()
                    QuietButton("Log") { logging = true }
                }
                .font(.system(size: 14))
            }

            VStack(alignment: .leading, spacing: 4) {
                ForEach((goal.tasks ?? []).filter { $0.status != "dropped" }) { t in
                    HStack(spacing: 10) {
                        Image(systemName: t.isDone ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(t.isDone ? theme.gold : theme.dim)
                        Text(t.title).strikethrough(t.isDone, color: theme.dim)
                            .foregroundStyle(t.isDone ? theme.dim : theme.ink)
                        if let s = Dates.friendly(t.scheduledDate), !t.isDone {
                            Text(s).font(.system(size: 12)).foregroundStyle(theme.dim)
                        }
                        Spacer()
                    }
                    .font(.system(size: 14))
                    .contextMenu {
                        if t.isDone {
                            Button("Undo completion") { Task { await store.reopen(t.id) } }
                        } else {
                            Button("Draw into today's hand") { Task { await store.drawTask(t.id) } }
                            Button("Drop") { Task { await store.drop(t) } }
                        }
                    }
                }
            }
            if goal.status == "active" {
                HStack {
                    Image(systemName: "plus").foregroundStyle(theme.dim)
                    TextField("Add a task to this goal…", text: $newTask).textFieldStyle(.plain)
                        .onSubmit {
                            let t = newTask.trimmingCharacters(in: .whitespaces)
                            guard !t.isEmpty else { return }
                            newTask = ""
                            Task { _ = await store.addTask(title: t, effort: 2, area: goal.area, goalId: goal.id) }
                        }
                }
                .font(.system(size: 14))
            }
        }
        .padding(20)
        .background(RoundedRectangle(cornerRadius: 16).fill(theme.secondary))
        .opacity(goal.status == "active" ? 1 : 0.7)
        .sheet(isPresented: $logging) { LogMeasurementSheet(goal: goal).environment(\.theme, theme) }
        .sheet(isPresented: $editingDates) { GoalDatesSheet(goal: goal).environment(\.theme, theme) }
    }

    func fmt(_ v: Double) -> String { v == v.rounded() ? String(Int(v)) : String(format: "%.1f", v) }
}

/// A habit goal's week at a glance, its streak and the check-in button.
struct HabitRow: View {
    @Environment(AppStore.self) private var store
    @Environment(\.theme) private var theme
    var goal: Goal
    var habit: HabitInfo
    var compact = false

    var body: some View {
        HStack(spacing: compact ? 10 : 16) {
            if !compact {
                HStack(spacing: 5) {
                    ForEach(Array(habit.last7.enumerated()), id: \.offset) { i, n in
                        VStack(spacing: 3) {
                            RoundedRectangle(cornerRadius: 4)
                                .fill(n > 0 ? theme.gold : theme.ink.opacity(0.1))
                                .frame(width: 18, height: 18)
                                .overlay { if n > 1 { Text("\(n)").font(.system(size: 10, weight: .bold)).foregroundStyle(theme.rail) } }
                            Text(dayLetter(6 - i)).font(.system(size: 9)).foregroundStyle(theme.dim)
                        }
                    }
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(habit.summary).font(.system(size: compact ? 12 : 14, weight: .semibold))
                    .foregroundStyle(habit.done ? theme.gold : theme.ink)
                if habit.streak > 0 {
                    Text("\(habit.streak) \(habit.cadence == "weekly" ? "week" : "day")\(habit.streak == 1 ? "" : "s") in a row")
                        .font(.system(size: 11)).foregroundStyle(theme.dim)
                }
            }
            Spacer()
            if goal.status == "active" {
                Button { Task { await store.checkIn(goal) } } label: {
                    Label(habit.canCheckIn ? "Done" : "Ticked", systemImage: habit.canCheckIn ? "checkmark" : "checkmark.circle.fill")
                        .font(.system(size: compact ? 11 : 13, weight: .semibold))
                        .foregroundStyle(habit.canCheckIn ? theme.accentInk : theme.dim)
                        .padding(.horizontal, compact ? 8 : 12).padding(.vertical, compact ? 4 : 6)
                        .background(Capsule().fill(habit.canCheckIn ? theme.accent : theme.secondary))
                }
                .buttonStyle(.plain)
                .disabled(!habit.canCheckIn)
                .help(habit.canCheckIn ? "Tick it off for today. It scores like a card." : "Already ticked off today")
            }
        }
    }

    func dayLetter(_ daysAgo: Int) -> String {
        let d = Calendar.current.date(byAdding: .day, value: -daysAgo, to: Date()) ?? Date()
        let f = DateFormatter(); f.dateFormat = "EEEEE"
        return f.string(from: d)
    }
}

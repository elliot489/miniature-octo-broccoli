import SwiftUI

/// Common chrome for the small sheets: title, content, error line, Cancel / primary.
struct SheetFrame<Content: View>: View {
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    var title: String
    var primary: String
    var canSubmit: Bool = true
    var error: String?
    var submit: () async -> Bool
    var content: Content
    @State private var busy = false

    init(title: String, primary: String, canSubmit: Bool = true, error: String? = nil,
         submit: @escaping () async -> Bool, @ViewBuilder content: () -> Content) {
        self.title = title
        self.primary = primary
        self.canSubmit = canSubmit
        self.error = error
        self.submit = submit
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text(title).font(theme.heading(24))
            content
            if let error {
                Text(error).font(.system(size: 13)).foregroundStyle(theme.multLight)
            }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button(primary) {
                    busy = true
                    Task {
                        if await submit() { dismiss() }
                        busy = false
                    }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(!canSubmit || busy)
            }
        }
        .padding(28)
        .frame(width: 480)
        .background(theme.rail)
        .foregroundStyle(theme.ink)
        .preferredColorScheme(theme.colorScheme)
    }
}

struct OptionalDate: View {
    var label: String
    @Binding var date: Date?
    var body: some View {
        HStack {
            Toggle(label, isOn: Binding(get: { date != nil }, set: { date = $0 ? (date ?? Date()) : nil }))
            Spacer()
            if date != nil {
                DatePicker("", selection: Binding(get: { date ?? Date() }, set: { date = $0 }), displayedComponents: .date)
                    .labelsHidden()
            }
        }
    }
}

struct AreaPicker: View {
    @Environment(AppStore.self) private var store
    @Binding var area: String
    var body: some View {
        Picker("Area", selection: $area) {
            Text("None").tag("")
            ForEach(store.areas.filter { ($0.archived ?? 0) == 0 }) { a in Text(a.name).tag(a.name) }
        }
    }
}

struct TaskEditSheet: View {
    @Environment(AppStore.self) private var store
    var task: TaskItem
    @State private var title = ""
    @State private var effort = 2
    @State private var area = ""
    @State private var due: Date?
    @State private var scheduled: Date?
    @State private var goalId: Int = 0
    @State private var notes = ""
    @State private var sets = 1

    var body: some View {
        SheetFrame(title: "Edit task", primary: "Save", canSubmit: !title.trimmingCharacters(in: .whitespaces).isEmpty, submit: save) {
            Form {
                TextField("Title", text: $title)
                LabeledContent("Effort") { EffortPips(effort: $effort) }
                Stepper(sets > 1 ? "Done in \(sets) sets (each set is its own play)" : "One go (no sets)", value: $sets, in: 1...20)
                AreaPicker(area: $area)
                OptionalDate(label: "Due date", date: $due)
                OptionalDate(label: "Scheduled for", date: $scheduled)
                Picker("Goal", selection: $goalId) {
                    Text("None").tag(0)
                    ForEach(store.goals.filter { $0.status == "active" }) { g in Text(g.title).tag(g.id) }
                }
                TextField("Notes", text: $notes, axis: .vertical).lineLimit(2...5)
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
        }
        .onAppear {
            title = task.title; effort = task.effort; area = task.area ?? ""
            due = Dates.parse(task.dueDate); scheduled = Dates.parse(task.scheduledDate)
            goalId = task.goalId ?? 0; notes = task.notes ?? ""; sets = task.sets
        }
    }

    func save() async -> Bool {
        // Send only what changed: setting scheduled_date also unhooks a task from its goal anchor.
        var body: [String: Any] = [:]
        if title != task.title { body["title"] = title }
        if effort != task.effort { body["effort"] = effort }
        if notes != (task.notes ?? "") { body["notes"] = notes }
        if area != (task.area ?? "") { body["area"] = area.isEmpty ? NSNull() as Any : area }
        let dueS = due.map { Dates.string($0) }
        if dueS != task.dueDate.map({ String($0.prefix(10)) }) { body["due_date"] = dueS.map { $0 as Any } ?? NSNull() }
        let schS = scheduled.map { Dates.string($0) }
        if schS != task.scheduledDate.map({ String($0.prefix(10)) }) { body["scheduled_date"] = schS.map { $0 as Any } ?? NSNull() }
        if goalId != (task.goalId ?? 0) { body["goal_id"] = goalId == 0 ? NSNull() as Any : goalId }
        if sets != task.sets { body["sets"] = sets }
        if !body.isEmpty { await store.patchTask(task.id, body) }
        return true
    }
}

struct SplitSheet: View {
    @Environment(AppStore.self) private var store
    var task: TaskItem
    @State private var text = ""

    var titles: [String] {
        text.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    var body: some View {
        SheetFrame(title: "Split \u{201C}\(task.title)\u{201D}", primary: "Split", canSubmit: !titles.isEmpty, submit: {
            await store.split(task.id, titles: titles)
            return true
        }) {
            Text("One subtask per line. The subtasks take this task's place in the queue.")
                .font(.system(size: 13)).foregroundStyle(.secondary)
            TextEditor(text: $text)
                .font(.system(size: 14))
                .frame(height: 140)
                .scrollContentBackground(.hidden)
                .padding(8)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color.primary.opacity(0.06)))
        }
    }
}

struct ProjectSheet: View {
    @Environment(AppStore.self) private var store
    @State private var title = ""
    @State private var area = ""
    @State private var due: Date?
    @State private var inOrder = true
    @State private var effort = 2
    @State private var steps = ""
    @State private var error: String?

    var stepTitles: [String] {
        steps.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    var body: some View {
        SheetFrame(title: "New project", primary: "Create", canSubmit: !title.isEmpty && !stepTitles.isEmpty, error: error, submit: {
            error = await store.createProject(title: title, area: area, due: due, inOrder: inOrder, effort: effort, steps: stepTitles)
            return error == nil
        }) {
            Form {
                TextField("Title", text: $title, prompt: Text("SR-1042 printer fleet"))
                AreaPicker(area: $area)
                OptionalDate(label: "Due date", date: $due)
                Toggle("Work the steps in order", isOn: $inOrder)
                LabeledContent("Effort per step") { EffortPips(effort: $effort) }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .frame(height: 230)
            Text("Steps, one per line").font(.system(size: 13)).foregroundStyle(.secondary)
            TextEditor(text: $steps)
                .font(.system(size: 14))
                .frame(height: 120)
                .scrollContentBackground(.hidden)
                .padding(8)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color.primary.opacity(0.06)))
        }
    }
}

struct GoalSheet: View {
    @Environment(AppStore.self) private var store
    @State private var title = ""
    @State private var weeks = 6
    @State private var area = ""
    @State private var numberBased = false
    @State private var metric = ""
    @State private var unit = ""
    @State private var target = ""
    @State private var tests = true
    @State private var tasks = ""
    @State private var error: String?
    @State private var habit = false
    @State private var cadence = "weekly"
    @State private var times = 2
    @State private var habitEffort = 1

    var taskTitles: [String] {
        tasks.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    var body: some View {
        SheetFrame(title: "New goal", primary: "Create",
                   canSubmit: !title.isEmpty && (!numberBased || !metric.isEmpty), error: error, submit: {
            let m = numberBased ? (name: metric, unit: unit, target: Double(target)) : nil
            let h = habit ? (cadence: cadence, target: times, effort: habitEffort) : nil
            error = await store.createGoal(title: title, weeks: weeks, area: area, metric: m, tests: tests, tasks: taskTitles, habit: h)
            return error == nil
        }) {
            Form {
                TextField("Title", text: $title, prompt: Text(habit ? "Run twice a week" : "Get promoted"))
                Stepper("\(weeks) weeks", value: $weeks, in: 1...52)
                AreaPicker(area: $area)
                Toggle("Track a habit", isOn: $habit.animation())
                if habit {
                    Picker("How often", selection: $cadence) {
                        Text("Every day").tag("daily")
                        Text("Times a week").tag("weekly")
                    }
                    .onChange(of: cadence) { _, c in times = c == "daily" ? 1 : 2 }
                    Stepper(cadence == "daily" ? "\(times)x a day" : "\(times)x a week", value: $times, in: 1...(cadence == "daily" ? 14 : 7))
                    LabeledContent("Effort per tick") { EffortPips(effort: $habitEffort) }
                }
                Toggle("Track a number", isOn: $numberBased.animation())
                if numberBased {
                    TextField("Measure", text: $metric, prompt: Text("max pull-ups"))
                    TextField("Unit", text: $unit, prompt: Text("reps"))
                    TextField("Target", text: $target, prompt: Text("12"))
                    Toggle("Baseline test on day one, final test on the last day", isOn: $tests)
                }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .frame(height: 190 + (numberBased ? 140 : 0) + (habit ? 120 : 0))
            Text("Tasks, one per line (optional)").font(.system(size: 13)).foregroundStyle(.secondary)
            TextEditor(text: $tasks)
                .font(.system(size: 14))
                .frame(height: 90)
                .scrollContentBackground(.hidden)
                .padding(8)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color.primary.opacity(0.06)))
        }
    }
}

struct GoalDatesSheet: View {
    @Environment(AppStore.self) private var store
    var goal: Goal
    @State private var start = Date()
    @State private var end = Date()

    var body: some View {
        SheetFrame(title: "Change dates", primary: "Save", canSubmit: end >= start, submit: {
            await store.patchGoal(goal.id, ["start_date": Dates.string(start), "end_date": Dates.string(end)])
            return true
        }) {
            Form {
                DatePicker("Start", selection: $start, displayedComponents: .date)
                DatePicker("End", selection: $end, displayedComponents: .date)
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            Text("Tests and tasks anchored to the goal's dates move with them.")
                .font(.system(size: 13)).foregroundStyle(.secondary)
        }
        .onAppear {
            start = Dates.parse(goal.startDate) ?? Date()
            end = Dates.parse(goal.endDate) ?? Date()
        }
    }
}

struct LogMeasurementSheet: View {
    @Environment(AppStore.self) private var store
    var goal: Goal
    @State private var value = ""
    @State private var label = ""

    var body: some View {
        SheetFrame(title: "Log \(goal.metricName ?? "a measurement")", primary: "Log", canSubmit: Double(value) != nil, submit: {
            guard let v = Double(value) else { return false }
            await store.logMeasurement(goal.id, value: v, label: label)
            return true
        }) {
            Form {
                TextField(goal.metricUnit ?? "Value", text: $value)
                TextField("Note", text: $label, prompt: Text("optional"))
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
        }
    }
}

/// Shown when playing a test card that records a goal measurement.
struct MeasureSheet: View {
    @Environment(AppStore.self) private var store
    var task: TaskItem
    @State private var value = ""

    var goal: Goal? { store.goals.first { $0.id == task.goalId } }

    var body: some View {
        SheetFrame(title: task.title, primary: "Play card", canSubmit: Double(value) != nil, submit: {
            guard let v = Double(value) else { return false }
            store.measuring = nil
            Task { await store.play(task, value: v) }
            return true
        }) {
            Text("This card records your \(goal?.metricName ?? "measurement"). What did you get?")
                .foregroundStyle(.secondary)
            TextField(goal?.metricUnit ?? "Value", text: $value)
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 18))
        }
    }
}

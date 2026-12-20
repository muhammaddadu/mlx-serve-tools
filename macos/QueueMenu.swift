import AppKit

// The menu is a view onto the installed CLI. It never loads a model itself.
struct Job: Decodable {
    let id, kind, state: String
    let name: String?
    let outputs: [String]
    let progress: Progress?
    struct Progress: Decodable { let step, total: Int }
    var active: Bool { ["running", "queued", "cancelling"].contains(state) }
    var label: String {
        let detail = state == "running" ? progress.map { " · \($0.step)/\($0.total)" } ?? "" : ""
        let title = name.map { "\($0) · \(kind)" } ?? kind.capitalized
        return "\(title) · \(state)\(detail) · \(id.prefix(6))"
    }
}
struct Status: Decodable {
    let online, rendererReady: Bool
    let models: [Model]?
    struct Model: Decodable {
        let id, state: String
        let loaded: Bool
        let bytes_resident: Double?
        var name: String { String(id.split(separator: "/").last ?? "") }
    }
    var resident: [Model] {
        (models ?? []).filter { $0.loaded || ["loading", "ready", "unloading"].contains($0.state) }
    }
}

let home = FileManager.default.homeDirectoryForCurrentUser
let queue = home.appendingPathComponent("Library/Application Support/mlx-serve-tools/queue")
let server = URL(fileURLWithPath: "/Applications/MLX-Serve.app")

func run(_ arguments: [String]) throws -> Data {
    let process = Process()
    process.executableURL = home.appendingPathComponent(".local/bin/mlx-serve-tools")
    process.arguments = arguments
    let output = Pipe()
    process.standardOutput = output
    process.standardError = output
    try process.run()
    let data = output.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    guard process.terminationStatus == 0 else {
        throw NSError(domain: "MLX Queue", code: 1, userInfo: [
            NSLocalizedDescriptionKey: String(decoding: data.prefix(350), as: UTF8.self)
        ])
    }
    return data
}
struct Snapshot {
    let status: Status
    let jobs: [Job]
    var active: [Job] { jobs.filter(\.active) }
    var safeToQuit: Bool {
        status.online && status.models != nil && status.resident.isEmpty && active.isEmpty
    }
    init() throws {
        let decoder = JSONDecoder()
        status = try decoder.decode(Status.self, from: run(["status"]))
        jobs = try decoder.decode([Job].self, from: run(["jobs"]))
    }
}

final class Menu: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let menu = NSMenu()
    var refreshing = false
    var timer: Timer?
    var watcher: DispatchSourceFileSystemObject?

    func applicationDidFinishLaunching(_ notification: Notification) {
        item.button?.image = NSImage(systemSymbolName: "rectangle.stack.badge.play", accessibilityDescription: "MLX Queue")
        if item.button?.image == nil { item.button?.title = "MLX" }
        item.button?.imagePosition = .imageLeading
        item.button?.toolTip = "MLX Queue"
        item.menu = menu
        menu.autoenablesItems = false
        menu.delegate = self
        add("Checking MLX-Serve…")
        refresh()
    }

    func menuWillOpen(_ menu: NSMenu) { refresh() }

    func watchQueue() {
        guard watcher == nil else { return }
        let fd = open(queue.path, O_EVTONLY)
        guard fd >= 0 else { return }
        let events = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: .write, queue: .main)
        events.setEventHandler { [weak self] in self?.refresh() }
        events.setCancelHandler { close(fd) }
        watcher = events
        events.resume()
    }

    func add(_ title: String, _ action: Selector? = nil, _ value: String? = nil, to target: NSMenu? = nil) {
        let row = NSMenuItem(title: title, action: action, keyEquivalent: "")
        row.target = self
        row.representedObject = value
        row.isEnabled = action != nil
        (target ?? menu).addItem(row)
    }
    func section(_ title: String) {
        menu.addItem(.separator())
        menu.addItem(.sectionHeader(title: title))
    }
    func refresh() {
        guard !refreshing else { return }
        refreshing = true
        timer?.invalidate()
        DispatchQueue.global(qos: .utility).async {
            let result = Result { try Snapshot() }
            DispatchQueue.main.async {
                self.refreshing = false
                self.menu.removeAllItems()
                switch result {
                case .success(let snapshot): self.display(snapshot)
                case .failure:
                    self.add("Couldn’t read MLX-Serve Tools")
                    self.add("Retry", #selector(self.retry))
                }
                self.menu.addItem(.separator())
                self.add("Quit MLX Queue", #selector(self.quit))
            }
        }
    }
    func display(_ snapshot: Snapshot) {
        watchQueue()
        let status = snapshot.status
        let active = snapshot.active
        if item.button?.image != nil { item.button?.title = active.isEmpty ? "" : " \(active.count)" }
        item.button?.toolTip = active.isEmpty ? "MLX Queue · Idle" : "MLX Queue · \(active.count) in progress"
        menu.addItem(.sectionHeader(title: status.online ? "MLX-Serve · Online" : "MLX-Serve · Offline"))
        if !status.rendererReady { add("Check FFmpeg and MLX-Serve installation") }
        if status.online && status.resident.isEmpty { add("No models loaded") }
        for model in status.resident {
            let size = (model.bytes_resident ?? 0) / 1e9
            let memory = size > 0 ? String(format: "%.1f GB", size) : model.state.capitalized
            add("\(model.name) · \(memory)")
            if model.loaded && active.isEmpty { add("Unload idle model", #selector(unload), model.id) }
        }
        add(status.online ? "Open MLX-Serve" : "Start MLX-Serve", #selector(openServer))
        if snapshot.safeToQuit { add("Quit MLX-Serve…", #selector(stopServer)) }
        section("Render queue")
        if active.isEmpty { add("Queue empty") }
        for job in active.reversed().prefix(8) {
            if job.state == "cancelling" { add(job.label); continue }
            let entry = NSMenuItem(title: job.label, action: nil, keyEquivalent: "")
            let sub = NSMenu()
            add("Cancel \(job.kind) job…", #selector(cancel), job.id, to: sub)
            entry.submenu = sub
            menu.addItem(entry)
        }
        if active.count > 8 { add("\(active.count - 8) more waiting") }
        if snapshot.jobs.contains(where: { $0.state == "interrupted" }) {
            add("Resume interrupted jobs…", #selector(resume))
        }
        let history = snapshot.jobs.filter { !$0.active }.prefix(4)
        if !history.isEmpty {
            section("Recent jobs · Show in Finder")
            for job in history { add(job.label, #selector(reveal), job.id) }
        }
        add("Open queue folder", #selector(openQueue))
        // Remain asleep when the queue is idle and the menu is closed.
        // Reopening always requests fresh state.
        if !active.isEmpty {
            timer = Timer.scheduledTimer(withTimeInterval: 5, repeats: false) { [weak self] _ in self?.refresh() }
        }
    }
    func ask(_ title: String, _ action: String) -> Bool {
        NSApp.activate(ignoringOtherApps: true)
        let alert = NSAlert()
        alert.messageText = title
        alert.addButton(withTitle: "Go Back")
        alert.addButton(withTitle: action)
        return alert.runModal() == .alertSecondButtonReturn
    }
    func performCLI(_ arguments: [String]) {
        DispatchQueue.global(qos: .userInitiated).async {
            let result = Result { try run(arguments) }
            DispatchQueue.main.async {
                if case .failure(let error) = result { NSAlert(error: error).runModal() }
                self.refresh()
            }
        }
    }
    @objc func retry() { refresh() }
    @objc func openServer() { NSWorkspace.shared.open(server) }
    @objc func stopServer() {
        guard ask("Quit MLX-Serve for all local clients?", "Quit MLX-Serve") else { return }
        DispatchQueue.global(qos: .userInitiated).async {
            let safe = (try? Snapshot().safeToQuit) == true
            DispatchQueue.main.async {
                if safe {
                    NSRunningApplication.runningApplications(withBundleIdentifier: "com.dalcu.mlx-core")
                        .first(where: { $0.bundleURL?.path == server.path })?.terminate()
                } else {
                    let alert = NSAlert()
                    alert.messageText = "Couldn’t verify an idle server. MLX-Serve was left running."
                    alert.runModal()
                }
                self.refresh()
            }
        }
    }
    @objc func unload(_ sender: NSMenuItem) {
        if let id = sender.representedObject as? String { performCLI(["unload", id]) }
    }
    @objc func cancel(_ sender: NSMenuItem) {
        if let id = sender.representedObject as? String, ask("Cancel job \(id.prefix(6))?", "Cancel Job") {
            performCLI(["cancel", id])
        }
    }
    @objc func resume() {
        if ask("Retry interrupted renders and start pending work?", "Resume") { performCLI(["resume"]) }
    }
    @objc func openQueue() { NSWorkspace.shared.open(queue) }
    @objc func reveal(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? String, UUID(uuidString: id) != nil else { return }
        NSWorkspace.shared.activateFileViewerSelecting([queue.appendingPathComponent(id)])
    }
    @objc func quit() { NSApp.terminate(nil) }
}

let app = NSApplication.shared
let delegate = Menu()
if CommandLine.arguments.contains("--check") {
    delegate.display(try Snapshot())
    for row in delegate.menu.items where !row.isSeparatorItem { print(row.title) }
    exit(0)
}
app.setActivationPolicy(.accessory)
app.delegate = delegate
app.run()

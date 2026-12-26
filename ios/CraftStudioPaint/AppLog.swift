import MetricKit
import os
import UIKit

/// What the app's log takes from the system: the device, a crash of the app's own Swift, how earlier
/// runs ended. The core keeps the log in a file of the app's own too (Help › Share Log hands it
/// over), with the same lines as on the other systems.
@MainActor
enum AppLog {
    static func start() {
        _ = setLogFolder(dir: Folders.logs.path)
        // an exception nothing caught: its stack into the log, then the system ends the app
        NSSetUncaughtExceptionHandler { exception in
            let stack = exception.callStackSymbols.joined(separator: "\n")
            logUncaught(
                thread: Thread.isMainThread ? "main" : "another",
                stack: "\(exception.name.rawValue): \(exception.reason ?? "")\n\(stack)"
            )
        }
        device()
        RunReports.start()
    }

    /// The device's line.
    private static func device() {
        let screen = UIScreen.main
        let system = UIDevice.current
        let bundle = Bundle.main
        let build = bundle.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "?"
        #if DEBUG
        let kind = "debug"
        #else
        let kind = "release"
        #endif
        let model = deviceModel()
        let folder = try? Folders.kept.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        logDevice(d: LogDevice(
            app: "build \(build), \(kind)",
            system: "\(system.systemName) \(system.systemVersion)",
            device: "\(system.model) (\(model))",
            // (the system says which model it is, not what is in it)
            chip: model,
            cores: UInt32(clamping: ProcessInfo.processInfo.activeProcessorCount),
            memory: ProcessInfo.processInfo.physicalMemory,
            free: UInt64(clamping: os_proc_available_memory()),
            storage: UInt64(clamping: folder?.volumeAvailableCapacityForImportantUsage ?? 0),
            width: pixels(screen.nativeBounds.width),
            height: pixels(screen.nativeBounds.height),
            density: Float(screen.nativeScale),
            hz: Float(screen.maximumFramesPerSecond)
        ))
    }

    /// Help's Share Log: the core writes the log as one text file (this run's and the run before's),
    /// and the share sheet offers it to other apps, from the middle of `view`.
    static func share(from controller: UIViewController, over view: UIView) {
        Folders.make(Folders.shared)
        let file = Folders.shared.appendingPathComponent(sharedLogName())
        DispatchQueue.global(qos: .userInitiated).async {
            let written = writeLogToShare(to: file.path)
            DispatchQueue.main.async {
                guard written, controller.view.window != nil else {
                    Model.shared.tell(shareLogFailed())
                    return
                }
                offer(file, from: controller, over: view)
            }
        }
    }

    /// The share sheet with `file`, from the middle of `view`.
    static func offer(_ file: URL, from controller: UIViewController, over view: UIView) {
        let sheet = UIActivityViewController(activityItems: [file], applicationActivities: nil)
        if let popover = sheet.popoverPresentationController {
            popover.sourceView = view
            popover.sourceRect = CGRect(x: view.bounds.midX, y: view.bounds.midY, width: 0, height: 0)
            popover.permittedArrowDirections = []
        }
        topmost(of: controller).present(sheet, animated: true)
    }
}

/// The controller a sheet goes up over: the last one shown over `controller`, or it itself.
@MainActor
func topmost(of controller: UIViewController) -> UIViewController {
    var top = controller
    while let over = top.presentedViewController, !over.isBeingDismissed {
        top = over
    }
    return top
}

/// How the app's earlier runs ended, as the system reports it a while after: a crash's or a hang's
/// report, and once a day how many runs ended each way. Each goes into the log as the system's own
/// text (the core cuts a long one short).
final class RunReports: NSObject, MXMetricManagerSubscriber {
    private static let shared = RunReports()

    static func start() {
        MXMetricManager.shared.add(shared)
    }

    func didReceive(_ payloads: [MXMetricPayload]) {
        for payload in payloads {
            guard let exits = payload.applicationExitMetrics else { continue }
            logProblem(what: "how earlier runs ended", text: String(decoding: exits.jsonRepresentation(), as: UTF8.self))
        }
    }

    func didReceive(_ payloads: [MXDiagnosticPayload]) {
        for payload in payloads {
            logProblem(what: "an earlier run", text: String(decoding: payload.jsonRepresentation(), as: UTF8.self))
        }
    }
}

/// The device's states around the painting, told to the core's log as the app starts and as each
/// changes: how hot it runs and Low Power Mode (its slow frames say them). And the main thread, asked
/// to answer every so often while the app shows: when it keeps the question waiting (the core says
/// how long is too long), the log gets how long it was gone.
enum DeviceWatch {
    private static let lock = NSLock()
    private static var inFront = true
    private static var answered: UInt64 = 0
    private static var asked = false
    private static var observers: [NSObjectProtocol] = []

    /// Begins watching; once a run.
    @MainActor
    static func start() {
        guard observers.isEmpty else { return }
        logHeat(state: Int64(ProcessInfo.processInfo.thermalState.rawValue))
        logPowerSave(on: ProcessInfo.processInfo.isLowPowerModeEnabled)
        let center = NotificationCenter.default
        observers = [
            center.addObserver(forName: ProcessInfo.thermalStateDidChangeNotification, object: nil, queue: .main) { _ in
                logHeat(state: Int64(ProcessInfo.processInfo.thermalState.rawValue))
            },
            center.addObserver(forName: Notification.Name.NSProcessInfoPowerStateDidChange, object: nil, queue: .main) { _ in
                logPowerSave(on: ProcessInfo.processInfo.isLowPowerModeEnabled)
            },
        ]
        let watcher = Thread { watch() }
        watcher.name = "main-watch"
        watcher.qualityOfService = .utility
        watcher.start()
    }

    /// The app shows, or not: one out of sight is asleep, and its sleep is no stall.
    static func shows(_ now: Bool) {
        lock.lock()
        inFront = now
        answered = clock()
        lock.unlock()
    }

    /// Milliseconds since the system started.
    private static func clock() -> UInt64 {
        DispatchTime.now().uptimeNanoseconds / 1_000_000
    }

    private static func watch() {
        let stalls = ThreadWatch()
        let every = TimeInterval(logWatchMs()) / 1000
        lock.lock()
        answered = clock()
        lock.unlock()
        while true {
            lock.lock()
            // asked again only once it answered: a stuck thread's queue doesn't fill with questions
            let ask = inFront && !asked
            if ask { asked = true }
            lock.unlock()
            if ask {
                DispatchQueue.main.async {
                    lock.lock()
                    answered = clock()
                    asked = false
                    lock.unlock()
                }
            }
            Thread.sleep(forTimeInterval: every)
            lock.lock()
            let (front, last) = (inFront, answered)
            lock.unlock()
            if front, let told = stalls.look(nowMs: clock(), answeredMs: last) {
                // (this system tells no other thread's place: the core says what it knows of it)
                stalls.tell(told: told, place: "")
            }
        }
    }
}

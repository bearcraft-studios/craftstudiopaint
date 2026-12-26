import UIKit

/// The app's own folders.
enum Folders {
    /// Out of the person's sight, kept with the app.
    static let kept: URL = made(.applicationSupportDirectory)
    /// Files the system may clear away.
    static let passing: URL = made(.cachesDirectory)

    static let settings = inside(kept, "settings")
    static let logs = inside(kept, "logs")
    /// The whole copies of the saves being written.
    static let saving = inside(kept, "saving")
    /// Files made to be shared.
    static let shared = inside(passing, "shared")
    /// Files lent to the app, until they are read.
    static let lent = inside(passing, "lent")
    /// The empty files a save's place is picked with.
    static let placing = inside(passing, "placing")

    private static func made(_ kind: FileManager.SearchPathDirectory) -> URL {
        let dir = FileManager.default.urls(for: kind, in: .userDomainMask).first ?? FileManager.default.temporaryDirectory
        make(dir)
        return dir
    }

    private static func inside(_ dir: URL, _ name: String) -> URL {
        dir.appendingPathComponent(name, isDirectory: true)
    }

    static func make(_ dir: URL) {
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        } catch {
            logProblem(what: "making a folder of the app's own", text: plainWords(error))
        }
    }

    /// `dir` with nothing in it.
    static func clear(_ dir: URL) {
        try? FileManager.default.removeItem(at: dir)
    }
}

/// An error as the user is told it.
func words(_ error: Error) -> String {
    switch error {
    case let SessionError.File(reason): return reason
    case let SessionError.Window(reason): return reason
    default: return error.localizedDescription
    }
}

/// An error for the log: never a file's name or place.
func plainWords(_ error: Error) -> String {
    let e = error as NSError
    return "\(e.domain) \(e.code)"
}

/// The session, which outlives the window, and when the interface is to be read again.
@MainActor
final class Model {
    static let shared = Model()

    /// The document open: a new one, in the tablet's workspace until `start` says what the device is.
    let session: Session
    /// The touches on their way to it.
    let touches: SystemTouches
    /// And a keyboard's keys.
    let keys: SystemKeyboard
    /// The editor on the screen.
    weak var editor: EditorController?
    /// The interface's own revision when last read.
    private var seen: UInt64 = 0
    private var started = false

    private init() {
        session = Session.forApp(kind: .tablet, desktop: false)
        touches = SystemTouches(session: session)
        keys = SystemKeyboard(session: session)
    }

    /// Says what the device is, reads the settings kept in the app's own files and keeps them there
    /// from now on, opens what an earlier run left unsaved, and lists the system's fonts for the text
    /// tool in the background: once a session.
    func start() {
        guard !started else { return }
        started = true
        let session = self.session
        let screen = UIScreen.main
        let scale = screen.nativeScale
        let facts = deviceFacts(
            model: deviceModel(),
            width: pixels(screen.nativeBounds.width),
            height: pixels(screen.nativeBounds.height),
            scale: Double(scale)
        )
        session.setDevice(device: facts)
        session.useSettingsButTools(path: Folders.settings.path)
        // pictures copied in other apps paste in, and our own copies take the clipboard
        session.setSystemClipboard(on: true)
        session.setSystemPictures(pictures: SystemPictures(
            photos: true, camera: UIImagePickerController.isSourceTypeAvailable(.camera), share: true
        ))
        // Display resolution settings start from the screen's own resolution: its width in pixels,
        // and in millimetres by its pixels an inch
        if facts.dpiX > 0 {
            let across = Float(screen.bounds.width * scale)
            session.setScreen(widthPx: across, widthMm: across / facts.dpiX * 25.4, unit: Float(scale))
        }
        // the brushes brought in and what an earlier run left unsaved are read off the interface's
        // thread: hundreds of them, or a large document, take seconds
        DispatchQueue.global(qos: .userInitiated).async {
            session.useKeptTools()
            DispatchQueue.main.async { Model.shared.changedIfInterface() }
            session.openLeft()
            DispatchQueue.main.async { Model.shared.changedIfInterface() }
        }
        DispatchQueue.global(qos: .utility).async {
            _ = session.useFontFolders(folders: systemFontFolders())
            DispatchQueue.main.async { Model.shared.changedIfInterface() }
        }
    }

    /// The session may show something else: the interface is read again with the screen's next frame.
    func changed() {
        editor?.refreshSoon()
    }

    /// The interface was read, as it was at `revision`.
    func read(at revision: UInt64) {
        seen = revision
    }

    /// Reads the interface again only when its own state moved (a slider dragged), not with every
    /// stroke.
    func changedIfInterface() {
        if session.uiRevision() != seen { changed() }
    }

    /// What a report of the pointers leaves to do: while they move, the interface is read again only
    /// when its own state moved; once one came down or lifted, when anything it shows may have
    /// changed.
    func reported(_ report: PointerReport, moving: Bool) {
        if moving ? report.revision != seen : report.read {
            changed()
        } else if !moving {
            // a press that left the interface as it was may still start or end a wait (a finger held
            // still becoming a long press)
            editor?.waitForChange(known: report.wakeAfter)
        }
    }

    /// Says `text` in the app's own message.
    func tell(_ text: String) {
        session.tell(reason: text)
        changed()
    }
}

/// A length in whole pixels.
func pixels(_ length: CGFloat) -> UInt32 {
    UInt32(max(0, min(length.rounded(), 65_536)))
}

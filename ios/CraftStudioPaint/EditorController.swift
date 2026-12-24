import QuartzCore
import UIKit

/// The editor: the canvas's view filling the window under the system's status bar, the interface in
/// it as the core paints it, over it only the text field the core asks for. It reads the interface
/// again when it changed, at most once a frame of the screen, and does what the core asks of the
/// system.
final class EditorController: UIViewController, UIDropInteractionDelegate {
    private let model: Model
    private let canvas: CanvasView
    /// The system's bar's place at the foot, black.
    private let foot = UIView()
    let files: Files
    private var field: FieldView?
    /// The home indicator shows under the interface (the phone layout), else the interface has its room.
    private var navigationBar = false

    /// The screen's frames, while anything changes.
    private var frames: CADisplayLink?
    private var stale = true
    /// Reads the interface again when it changes on its own (a tip coming up).
    private var wake: DispatchWorkItem?
    private var memory: Timer?
    private var held = HeldKeys(space: false, shift: false, ctrl: false, alt: false)
    private var observers: [NSObjectProtocol] = []

    init(model: Model) {
        self.model = model
        canvas = CanvasView(model: model)
        files = Files(model: model)
        super.init(nibName: nil, bundle: nil)
        model.editor = self
        files.controller = self
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("made in code only")
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        // the status bar stays over the app, on the core's grey; the app is laid out under it
        view.backgroundColor = UIColor(argb: 0xFF00_0000 | statusBarColour())
        foot.backgroundColor = .black
        view.addSubview(foot)
        view.addSubview(canvas)
        canvas.resized = { [weak self] in self?.refresh() }
        canvas.addInteraction(UIDropInteraction(delegate: self))
        let link = CADisplayLink(target: FrameTarget(self), selector: #selector(FrameTarget.passed))
        let fastest = Float(max(60, UIScreen.main.maximumFramesPerSecond))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: fastest, preferred: fastest)
        link.add(to: .main, forMode: .common)
        frames = link
        watchKeyboard()
        mindMemory()
        files.finishKeptSaves()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        takesKeys()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let safe = view.safeAreaInsets
        let scale = view.window?.windowScene?.screen.nativeScale ?? 1
        // (from a whole pixel on, so that every pixel painted is one of the screen's)
        let whole = { (length: CGFloat) -> CGFloat in (length * scale).rounded(.up) / scale }
        let (left, top) = (whole(safe.left), whole(safe.top))
        let bottom = navigationBar ? whole(safe.bottom) : 0
        let all = view.bounds
        canvas.frame = CGRect(
            x: left, y: top,
            width: max(0, all.width - left - whole(safe.right)), height: max(0, all.height - top - bottom)
        )
        foot.frame = CGRect(x: 0, y: all.height - bottom, width: all.width, height: bottom)
    }

    override func viewSafeAreaInsetsDidChange() {
        super.viewSafeAreaInsetsDidChange()
        view.setNeedsLayout()
    }

    // MARK: what the system shows around it

    override var preferredStatusBarStyle: UIStatusBarStyle { .lightContent }
    override var prefersStatusBarHidden: Bool { false }
    override var prefersHomeIndicatorAutoHidden: Bool { !navigationBar }
    /// A stroke from the window's edge is a stroke, not the system's gesture.
    override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge { .all }
    /// Three fingers are the canvas's, not the system's undo.
    override var editingInteractionConfiguration: UIEditingInteractionConfiguration { .none }

    // MARK: showing the interface

    /// The interface is read again with the screen's next frame.
    func refreshSoon() {
        stale = true
        frames?.isPaused = false
    }

    fileprivate func framePassed() {
        if stale {
            refresh()
        } else if !canvas.touched {
            frames?.isPaused = true
        }
    }

    /// Has the core paint the interface as it is now, and does what it asks the app for.
    private func refresh() {
        stale = false
        let began = CACurrentMediaTime()
        let shown = model.session.showInterface()
        let read = CACurrentMediaTime()
        if shown.navigationBar != navigationBar {
            navigationBar = shown.navigationBar
            setNeedsUpdateOfHomeIndicatorAutoHidden()
            view.setNeedsLayout()
        }
        show(shown.field)
        for request in model.session.takeRequests() {
            files.take(request)
        }
        waitForChange()
        let done = CACurrentMediaTime()
        let all = UInt64(max(0, (done - began) * 1000))
        if all >= logSlowFrameMs() {
            let parts = "the interface \(Int((read - began) * 1000)) ms, the field and the system \(Int((done - read) * 1000)) ms"
            logInterfaceFrame(ms: all, parts: parts)
        }
    }

    /// What shows may change on its own (a tip coming up): it is read again then.
    func waitForChange() {
        wake?.cancel()
        wake = nil
        let after = model.session.uiWakeAfter()
        guard after >= 0 else { return }
        let work = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated { self?.model.changedIfInterface() }
        }
        wake = work
        DispatchQueue.main.asyncAfter(deadline: .now() + max(0.01, after), execute: work)
    }

    /// The field typed in, or none.
    private func show(_ asked: TextField?) {
        guard let asked else {
            guard let old = field else { return }
            field = nil
            old.removeFromSuperview()
            takesKeys()
            return
        }
        if let field, field.place == FieldView.place(of: asked) {
            field.update(asked)
            return
        }
        let old = field
        let new = FieldView(asked, model: model)
        field = new
        canvas.addSubview(new)
        // (the keyboard stays up from one field to the next)
        new.begin()
        old?.removeFromSuperview()
    }

    // MARK: the app coming and going

    func comesBack() {
        DeviceWatch.shows(true)
        mindMemory()
        canvas.show()
        model.changed()
    }

    func goesAway() {
        DeviceWatch.shows(false)
        memory?.invalidate()
        memory = nil
        wake?.cancel()
        wake = nil
        frames?.isPaused = true
        canvas.hide()
    }

    /// The memory looked at every few seconds while the app shows: the undo steps are held to their
    /// part of it, and where it is short they shrink and what isn't saved is kept at once.
    private func mindMemory() {
        guard memory == nil else { return }
        memory = Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.model.session.mindMemory(low: false)
                self?.model.changedIfInterface()
            }
        }
    }

    // MARK: the keyboards

    override var canBecomeFirstResponder: Bool { true }

    /// A keyboard's keys come here, unless a field has them.
    func takesKeys() {
        if field == nil { becomeFirstResponder() }
    }

    /// Something else has the keys now: their let-go won't come here.
    func letsGoOfKeys() {
        hold(HeldKeys(space: false, shift: false, ctrl: false, alt: false))
    }

    /// The keys held now, told to the core when they changed.
    private func hold(_ now: HeldKeys) {
        guard now != held else { return }
        held = now
        model.session.setHeldKeys(keys: now)
    }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let left = presses.filter { !pressed($0, down: true) }
        if !left.isEmpty { super.pressesBegan(left, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let left = presses.filter { !pressed($0, down: false) }
        if !left.isEmpty { super.pressesEnded(left, with: event) }
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let left = presses.filter { !pressed($0, down: false) }
        if !left.isEmpty { super.pressesCancelled(left, with: event) }
    }

    /// A key went down or up: what is held (it changes what the pen does), and the press itself for
    /// the core's shortcuts. False when it is the system's.
    private func pressed(_ press: UIPress, down: Bool) -> Bool {
        guard let key = press.key else { return false }
        var flags = key.modifierFlags
        // a held key's own let-go still names it
        if let own = Self.modifiers[key.keyCode] {
            if down { flags.insert(own) } else { flags.remove(own) }
        }
        let space = key.keyCode == .keyboardSpacebar
        let now = HeldKeys(
            space: space ? down : held.space,
            shift: flags.contains(.shift),
            ctrl: flags.contains(.control) || flags.contains(.command),
            alt: flags.contains(.alternate)
        )
        // a field being typed in takes the keys (one let go there is still let go for the canvas)
        if model.session.typing() {
            hold(HeldKeys(
                space: held.space && now.space, shift: held.shift && now.shift,
                ctrl: held.ctrl && now.ctrl, alt: held.alt && now.alt
            ))
            return false
        }
        hold(now)
        let usage = UInt32(clamping: key.keyCode.rawValue)
        if let name = keyName(usage: usage, characters: key.charactersIgnoringModifiers) {
            let taken = down
                ? model.session.key(key: name, ctrl: now.ctrl, shift: now.shift, alt: now.alt)
                : model.session.keyUp(key: name)
            if taken {
                model.changed()
                return true
            }
        }
        return space
    }

    private static let modifiers: [UIKeyboardHIDUsage: UIKeyModifierFlags] = [
        .keyboardLeftShift: .shift, .keyboardRightShift: .shift,
        .keyboardLeftControl: .control, .keyboardRightControl: .control,
        .keyboardLeftAlt: .alternate, .keyboardRightAlt: .alternate,
        .keyboardLeftGUI: .command, .keyboardRightGUI: .command,
    ]

    /// How much of the canvas's view the system's keyboard covers: a typed text's launcher keeps clear
    /// of it.
    private func watchKeyboard() {
        let center = NotificationCenter.default
        observers = [
            center.addObserver(forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main) { [weak self] note in
                let covered = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect
                MainActor.assumeIsolated { self?.keyboard(covers: covered) }
            },
            center.addObserver(forName: UIResponder.keyboardWillHideNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.keyboard(covers: nil) }
            },
        ]
    }

    /// `covered`: the keyboard's place on the screen (none: it is away).
    private func keyboard(covers covered: CGRect?) {
        var height: CGFloat = 0
        if let covered, let screen = view.window?.windowScene?.screen {
            let here = canvas.convert(covered, from: screen.coordinateSpace)
            // (one that floats over the window covers no foot of it)
            if here.maxY >= canvas.bounds.maxY - 1, here.minY < canvas.bounds.maxY {
                height = canvas.bounds.maxY - max(here.minY, 0)
            }
        }
        model.session.setKeyboard(height: Float(height * canvas.scale))
        model.changedIfInterface()
    }

    // MARK: UIDropInteractionDelegate

    func dropInteraction(_ interaction: UIDropInteraction, canHandle session: UIDropSession) -> Bool {
        session.hasItemsConforming(toTypeIdentifiers: Files.dropped)
    }

    func dropInteraction(_ interaction: UIDropInteraction, sessionDidUpdate session: UIDropSession) -> UIDropProposal {
        UIDropProposal(operation: .copy)
    }

    /// Files dragged in from another app: each goes to the core, which brings a sub tool file in and
    /// opens anything else.
    func dropInteraction(_ interaction: UIDropInteraction, performDrop session: UIDropSession) {
        for item in session.items {
            files.drop(item.itemProvider)
        }
    }
}

/// What the screen's frames call: they hold on to it, and it lets the editor go.
@MainActor
private final class FrameTarget: NSObject {
    private weak var editor: EditorController?

    init(_ editor: EditorController) {
        self.editor = editor
    }

    @objc func passed() {
        editor?.framePassed()
    }
}

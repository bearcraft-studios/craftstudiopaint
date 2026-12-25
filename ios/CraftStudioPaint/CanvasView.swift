import QuartzCore
import UIKit

/// The canvas: a Metal layer the core draws into on its own thread, the interface over the canvas,
/// and the pointers as the system gives them, handed to the core as they come. What they mean (a
/// press on the interface, a stroke, a gesture, a tap to undo) is the core's to decide.
final class CanvasView: UIView, UIPencilInteractionDelegate {
    private let model: Model
    /// The core draws into the layer.
    private var attached = false
    /// The app is on the screen. Away from it nothing is drawn or laid out: the system ends an app that
    /// draws there, and turns it about for the pictures it keeps of it.
    private var inFront = true
    private var width: UInt32 = 0
    private var height: UInt32 = 0
    /// The screen's pixels to a point.
    private(set) var scale: CGFloat = 1
    /// The app's number for each touch that is down.
    private var numbers: [ObjectIdentifier: UInt64] = [:]
    private var nextNumber: UInt64 = 1

    /// Whether anything touches it: the interface is shown at the screen's full rate then.
    var touched: Bool { !numbers.isEmpty }
    /// The view has another size or scale: the interface is to be laid out for it at once.
    var resized: () -> Void = {}

    override class var layerClass: AnyClass { CAMetalLayer.self }

    init(model: Model) {
        self.model = model
        super.init(frame: .zero)
        isOpaque = true
        backgroundColor = .black
        isMultipleTouchEnabled = true
        for kind in [UITouch.TouchType.pencil, .indirectPointer] {
            let hover = UIHoverGestureRecognizer(target: self, action: #selector(hovered(_:)))
            hover.allowedTouchTypes = [NSNumber(value: kind.rawValue)]
            hover.cancelsTouchesInView = false
            addGestureRecognizer(hover)
        }
        // a mouse's wheel and a trackpad's two fingers only: no touch ever goes to these
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrolled(_:)))
        scroll.allowedScrollTypesMask = .all
        scroll.allowedTouchTypes = []
        scroll.cancelsTouchesInView = false
        addGestureRecognizer(scroll)
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        pinch.allowedTouchTypes = []
        pinch.cancelsTouchesInView = false
        addGestureRecognizer(pinch)
        let pencil = UIPencilInteraction()
        pencil.delegate = self
        addInteraction(pencil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("made in code only")
    }

    // MARK: the window

    override func didMoveToWindow() {
        super.didMoveToWindow()
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard inFront, let screen = window?.windowScene?.screen else { return }
        let scale = screen.nativeScale
        let (w, h) = (pixels(bounds.width * scale), pixels(bounds.height * scale))
        guard w > 0, h > 0, w != width || h != height || scale != self.scale else { return }
        (width, height, self.scale) = (w, h, scale)
        layer.contentsScale = scale
        let session = model.session
        model.touches.setScale(scale: Double(scale))
        session.setViewport(
            width: Float(w), height: Float(h), density: Float(scale), left: 0, top: 0, right: 0, bottom: 0
        )
        // what the system calls a moved finger and a long press
        session.setTouchLimits(slop: Float(10 * scale), hold: 0.5)
        // the interface first: the window's next frame has it at its new size
        resized()
        if attached {
            session.resizeWindow(width: w, height: h)
        } else {
            attach()
        }
    }

    /// The app is on the screen: the core draws into the layer.
    func show() {
        inFront = true
        setNeedsLayout()
        attach()
    }

    private func attach() {
        guard inFront, !attached, window != nil, width > 0, height > 0, let metal = layer as? CAMetalLayer else { return }
        // (handed over with a retain of the core's own)
        let pointer = UInt64(UInt(bitPattern: Unmanaged.passRetained(metal).toOpaque()))
        let id = acquireLayer(layer: pointer)
        guard id != 0 else {
            logProblem(what: "showing the canvas", text: "the view has no Metal layer")
            return
        }
        do {
            try model.session.attachWindow(window: id, width: width, height: height)
            attached = true
        } catch {
            releaseLayer(id: id)
            logProblem(what: "attaching the canvas's window", text: words(error))
        }
    }

    /// The app leaves the screen: nothing is drawn any more once this returns.
    func hide() {
        inFront = false
        model.touches.forget()
        numbers.removeAll()
        guard attached else { return }
        model.session.detachWindow()
        attached = false
    }

    // MARK: touches and the Pencil

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        // the keys the system says are held with a finger or the Pencil: one whose let-go never came goes
        if let event, touches.contains(where: { $0.type != .indirectPointer }) {
            model.keys.touched(held: SystemModifiers(event.modifierFlags))
        }
        var samples: [SystemTouch] = []
        for touch in inOrder(touches) {
            let id = nextNumber
            nextNumber += 1
            numbers[ObjectIdentifier(touch)] = id
            // the buttons held, for the core to say what the press does
            var held: UIEvent.ButtonMask = []
            if touch.type == .indirectPointer, let event { held = event.buttonMask }
            model.session.setPointerButtons(buttons: PointerButtons(
                right: held.contains(.secondary), middle: held.contains(.button(3)), tailSwitch: false,
                side1: false, side2: false, side3: false
            ))
            let all = gathered(touch, event)
            for (k, one) in all.enumerated() {
                samples.append(sample(one, id: id, phase: k == 0 ? .down : .move))
            }
        }
        hand(samples)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        var samples: [SystemTouch] = []
        for touch in inOrder(touches) {
            guard let id = numbers[ObjectIdentifier(touch)] else { continue }
            // the samples gathered since the last event first, for smooth strokes
            samples += gathered(touch, event).map { sample($0, id: id, phase: .move) }
        }
        hand(samples)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        var samples: [SystemTouch] = []
        for touch in inOrder(touches) {
            guard let id = numbers.removeValue(forKey: ObjectIdentifier(touch)) else { continue }
            let all = gathered(touch, event)
            for (k, one) in all.enumerated() {
                samples.append(sample(one, id: id, phase: k == all.count - 1 ? .up : .move))
            }
        }
        hand(samples)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        var samples: [SystemTouch] = []
        for touch in inOrder(touches) {
            guard let id = numbers.removeValue(forKey: ObjectIdentifier(touch)) else { continue }
            samples.append(sample(touch, id: id, phase: .cancel))
        }
        hand(samples)
    }

    /// The Pencil's true forces, which follow the samples they were estimated for.
    override func touchesEstimatedPropertiesUpdated(_ touches: Set<UITouch>) {
        let forces = inOrder(touches).compactMap { touch -> KnownForce? in
            guard let update = touch.estimationUpdateIndex else { return nil }
            return KnownForce(
                update: update.int64Value, force: Double(touch.force), mostForce: Double(touch.maximumPossibleForce)
            )
        }
        if !forces.isEmpty {
            told(model.touches.known(forces: forces, now: ProcessInfo.processInfo.systemUptime))
        }
    }

    private func inOrder(_ touches: Set<UITouch>) -> [UITouch] {
        touches.sorted { $0.timestamp < $1.timestamp }
    }

    /// `touch`'s samples since the last event, oldest first, it itself last.
    private func gathered(_ touch: UITouch, _ event: UIEvent?) -> [UITouch] {
        guard let all = event?.coalescedTouches(for: touch), !all.isEmpty else { return [touch] }
        return all
    }

    private func sample(_ touch: UITouch, id: UInt64, phase: Phase) -> SystemTouch {
        let at = touch.preciseLocation(in: self)
        let pen = touch.type == .pencil
        let kind: PointerKind = pen ? .pen : (touch.type == .indirectPointer ? .mouse : .touch)
        var roll = 0.0
        if #available(iOS 17.5, *), pen {
            roll = Double(touch.rollAngle)
        }
        let estimated = pen && touch.estimatedPropertiesExpectingUpdates.contains(.force)
        return SystemTouch(
            id: id,
            phase: phase,
            kind: kind,
            x: Double(at.x),
            y: Double(at.y),
            force: Double(touch.force),
            mostForce: Double(touch.maximumPossibleForce),
            altitude: Double(touch.altitudeAngle),
            azimuth: Double(touch.azimuthAngle(in: self)),
            roll: roll,
            radius: Double(touch.majorRadius),
            time: touch.timestamp,
            expects: estimated ? touch.estimationUpdateIndex?.int64Value : nil
        )
    }

    /// Hands one report's samples to the core, all at once.
    private func hand(_ samples: [SystemTouch]) {
        guard !samples.isEmpty else { return }
        told(model.touches.touched(touches: samples, now: ProcessInfo.processInfo.systemUptime))
    }

    private func told(_ after: TouchesTold) {
        if let report = after.report {
            model.reported(report, moving: after.moving)
        }
        guard after.again >= 0 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + after.again) { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.told(self.model.touches.waited(now: ProcessInfo.processInfo.systemUptime))
            }
        }
    }

    // MARK: the pointer over the canvas

    /// A place on the view in the core's pixels.
    private func inPixels(_ at: CGPoint) -> (x: Float, y: Float) {
        (Float(at.x * scale), Float(at.y * scale))
    }

    /// The Pencil held just over the glass, or a mouse's pointer.
    @objc private func hovered(_ hover: UIHoverGestureRecognizer) {
        switch hover.state {
        case .began, .changed:
            let at = inPixels(hover.location(in: self))
            model.session.hover(x: at.x, y: at.y)
        case .ended, .cancelled, .failed:
            model.session.hoverGone()
        default:
            return
        }
        model.changedIfInterface()
    }

    /// The wheel turned, or two fingers moved on a trackpad (their meaning is the core's).
    @objc private func scrolled(_ scroll: UIPanGestureRecognizer) {
        guard scroll.state == .began || scroll.state == .changed else { return }
        let by = scroll.translation(in: self).y
        scroll.setTranslation(.zero, in: self)
        guard by != 0 else { return }
        let at = inPixels(scroll.location(in: self))
        let shift = scroll.modifierFlags.contains(.shift)
        model.session.wheel(x: at.x, y: at.y, notches: scrollNotches(points: Double(by)), shift: shift)
        model.changed()
    }

    /// Two fingers pinched on a trackpad.
    @objc private func pinched(_ pinch: UIPinchGestureRecognizer) {
        guard pinch.state == .began || pinch.state == .changed else { return }
        let by = Float(pinch.scale)
        pinch.scale = 1
        guard by.isFinite, by > 0 else { return }
        let at = inPixels(pinch.location(in: self))
        model.session.zoomAt(x: at.x, y: at.y, scale: by)
        model.changed()
    }

    // MARK: UIPencilInteractionDelegate

    /// The Pencil tapped twice: what the person chose for it in the system's settings, where it is
    /// the eraser's or the last tool's.
    func pencilInteractionDidTap(_ interaction: UIPencilInteraction) {
        switch UIPencilInteraction.preferredTapAction {
        case .switchEraser, .switchPrevious:
            model.touches.tappedTwice()
            model.changed()
        default:
            break
        }
    }
}

extension SystemModifiers {
    /// The modifier keys as UIKit names them.
    init(_ flags: UIKeyModifierFlags) {
        self.init(
            shift: flags.contains(.shift), control: flags.contains(.control),
            option: flags.contains(.alternate), command: flags.contains(.command)
        )
    }
}

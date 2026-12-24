import UIKit

/// The text field the core asks for, over its box, with the system's keyboard: one line, or a text
/// typed on the canvas (several lines, the letters shown by the core).
final class FieldView: UIView, UITextFieldDelegate, UITextViewDelegate {
    private let model: Model
    private let line = OneLine()
    private let lines = UITextView()
    private let several: Bool
    private var selectVersion: UInt64
    /// The text as the core was last told it.
    private var told: String
    /// The field is being set by the app itself, not typed in.
    private var setting = false

    /// Where it is: a field elsewhere is another.
    let place: CGPoint

    init(_ field: TextField, model: Model) {
        self.model = model
        several = field.multiline
        selectVersion = field.selectVersion
        told = field.text
        place = FieldView.place(of: field)
        super.init(frame: .zero)
        clipsToBounds = true
        setting = true
        if several {
            lines.delegate = self
            lines.backgroundColor = .clear
            lines.textContainerInset = UIEdgeInsets(top: 2, left: 4, bottom: 2, right: 4)
            lines.textContainer.lineFragmentPadding = 0
            // the canvas shows the letters and which are selected: as typed, nothing put in their place
            lines.smartQuotesType = .no
            lines.smartDashesType = .no
            lines.smartInsertDeleteType = .no
            addSubview(lines)
        } else {
            line.delegate = self
            line.borderStyle = .none
            line.contentVerticalAlignment = .center
            line.returnKeyType = .done
            line.autocorrectionType = .no
            line.spellCheckingType = .no
            line.autocapitalizationType = .none
            line.smartQuotesType = .no
            line.smartDashesType = .no
            line.addAction(UIAction { [weak self] _ in self?.typed() }, for: .editingChanged)
            addSubview(line)
        }
        setting = false
        update(field, first: true)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("made in code only")
    }

    static func place(of field: TextField) -> CGPoint {
        CGPoint(x: CGFloat(field.x), y: CGFloat(field.y))
    }

    /// The core's field as it is now: its box and its look, and its text and selection where the core
    /// changed them (a drag over the text on the canvas, a character from the text list).
    func update(_ field: TextField, first: Bool = false) {
        frame = CGRect(x: place.x, y: place.y, width: CGFloat(field.w), height: CGFloat(field.h))
        backgroundColor = UIColor(argb: field.background)
        let size = CGFloat(field.size)
        let font = UIFont(name: "Inter-Regular", size: size) ?? UIFont.systemFont(ofSize: size)
        let (colour, caret) = (UIColor(argb: field.colour), UIColor(argb: field.caret))
        if several {
            lines.font = font
            lines.textColor = colour
            lines.tintColor = caret
        } else {
            line.font = font
            line.textColor = colour
            line.tintColor = caret
            // (a keyboard of digits alone has neither a minus nor a Done)
            let keyboard: UIKeyboardType = field.numeric ? .numbersAndPunctuation : .default
            if line.keyboardType != keyboard { line.keyboardType = keyboard }
        }
        guard first || field.selectVersion != selectVersion else { return }
        selectVersion = field.selectVersion
        // a text typed on the canvas opens with the caret at its end, one line with the characters the
        // core selects (a layer's name all selected)
        let whole = field.text.utf16.count
        let from = first && several ? whole : units(field.text, field.selectFrom)
        let to = first && several ? whole : units(field.text, field.selectTo)
        setting = true
        told = field.text
        if several {
            lines.text = field.text
            lines.selectedRange = NSRange(location: min(from, to), length: abs(to - from))
        } else {
            line.text = field.text
            selection = (from, to)
            select(from, to)
        }
        setting = false
    }

    /// The keyboard comes up for it.
    func begin() {
        if several {
            lines.becomeFirstResponder()
        } else {
            line.becomeFirstResponder()
            // (a field that is taken in hand puts its caret at the end)
            setting = true
            select(selection.from, selection.to)
            setting = false
        }
    }

    /// What a one-line field opens with selected.
    private var selection: (from: Int, to: Int) = (0, 0)

    private func select(_ from: Int, _ to: Int) {
        guard let a = line.position(from: line.beginningOfDocument, offset: min(from, to)),
              let b = line.position(from: line.beginningOfDocument, offset: max(from, to)) else { return }
        line.selectedTextRange = line.textRange(from: a, to: b)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if several {
            lines.frame = bounds
        } else {
            line.frame = bounds
        }
    }

    // MARK: what is typed

    /// The text or its selection changed: the core is told, the characters counted as it counts them.
    private func typed() {
        guard !setting else { return }
        let text = (several ? lines.text : line.text) ?? ""
        if text != told {
            told = text
            model.session.setFieldText(text: text)
        }
        var (from, to) = (0, 0)
        if several {
            from = lines.selectedRange.location
            to = from + lines.selectedRange.length
        } else if let range = line.selectedTextRange {
            from = line.offset(from: line.beginningOfDocument, to: range.start)
            to = line.offset(from: line.beginningOfDocument, to: range.end)
        }
        model.session.setFieldSelection(from: characters(text, from), to: characters(text, to))
        // a text typed on the canvas grows its box as it goes: the interface is read again
        model.changedIfInterface()
    }

    private func done(_ commit: Bool) {
        model.session.fieldDone(commit: commit)
        model.changed()
    }

    func textFieldDidChangeSelection(_ textField: UITextField) {
        typed()
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        done(true)
        return false
    }

    func textViewDidChange(_ textView: UITextView) {
        typed()
    }

    func textViewDidChangeSelection(_ textView: UITextView) {
        typed()
    }

    /// A keyboard's Escape drops what was typed.
    override var keyCommands: [UIKeyCommand]? {
        let escape = UIKeyCommand(input: UIKeyCommand.inputEscape, modifierFlags: [], action: #selector(escaped))
        escape.wantsPriorityOverSystemBehavior = true
        return [escape]
    }

    @objc private func escaped() {
        done(false)
    }
}

/// A one-line field, its words 4 points in from its box's sides.
private final class OneLine: UITextField {
    override func textRect(forBounds bounds: CGRect) -> CGRect {
        bounds.insetBy(dx: 4, dy: 0)
    }

    override func editingRect(forBounds bounds: CGRect) -> CGRect {
        bounds.insetBy(dx: 4, dy: 0)
    }
}

/// How many characters of `text` come before its `units`th UTF-16 unit, which the system counts by.
private func characters(_ text: String, _ units: Int) -> UInt32 {
    let all = text.utf16
    let at = all.index(all.startIndex, offsetBy: max(0, units), limitedBy: all.endIndex) ?? all.endIndex
    return UInt32(clamping: text.unicodeScalars[..<at].count)
}

/// How many UTF-16 units `text`'s first `count` characters take.
private func units(_ text: String, _ count: UInt32) -> Int {
    let all = text.unicodeScalars
    let at = all.index(all.startIndex, offsetBy: Int(count), limitedBy: all.endIndex) ?? all.endIndex
    return text.utf16.distance(from: text.utf16.startIndex, to: at)
}

extension UIColor {
    /// An `0xAARRGGBB` colour from the core.
    convenience init(argb: UInt32) {
        let part = { (shift: UInt32) in CGFloat((argb >> shift) & 0xFF) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0), alpha: part(24))
    }
}

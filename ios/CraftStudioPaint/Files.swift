import UIKit
import UniformTypeIdentifiers

/// What the core asks of the system for the person's files: the system's own pickers for which file,
/// folder or place, and the work with them (`FileWork`) one after another, in the order asked.
@MainActor
final class Files {
    private let model: Model
    private let places = Places()
    private let work: FileWork
    private let turns = DispatchQueue(label: "files", qos: .userInitiated)
    /// The pickers shown, kept until they are done with.
    private var pickers: [Picking] = []
    private var photos: [PhotoPicking] = []
    weak var controller: EditorController?

    init(model: Model) {
        self.model = model
        work = FileWork(session: model.session, places: places)
        let left = [Folders.lent, Folders.placing]
        // what an earlier run left of what it was lent (it was stopped while one was read)
        turns.async { left.forEach(Folders.clear) }
    }

    // MARK: in turn

    /// Does `work` with the files after what was asked before it, finished even when the app leaves
    /// the screen meanwhile.
    private func inTurn(_ job: @escaping (FileWork) -> Void) {
        let done = Background.begin("files")
        let (files, model) = (self.work, self.model)
        turns.async {
            autoreleasepool { job(files) }
            DispatchQueue.main.async {
                model.changed()
                done()
            }
        }
    }

    /// `inTurn` for the file at `location` being opened or, `saving`, written: the core says so on the
    /// canvas until it is done, and a second tap meanwhile does nothing.
    private func fileInTurn(saving: Bool, _ location: String, _ job: @escaping (FileWork) -> Void) {
        let session = model.session
        guard session.fileBegins(saving: saving, location: location) else { return }
        model.changed()
        inTurn { files in
            job(files)
            session.fileEnds(saving: saving, location: location)
        }
    }

    func finishKeptSaves() {
        inTurn { $0.finishKeptSaves() }
    }

    // MARK: what the core asks

    func take(_ request: UiRequest) {
        switch request {
        case .open:
            pick([.item], then: { files, all in
                if let one = all.first { files.open(one) }
            })
        case .openPicture:
            // (brushes too: grey there, they seemed not to come in at all)
            pick([.image, .zip] + Files.brushes, then: { files, all in
                if let one = all.first { files.inTurn { $0.addPicture(one) } }
            })
        case .openMatchPicture:
            // (Color Match's sources also take documents, flattened in the core)
            pick([.item], then: { files, all in
                if let one = all.first { files.inTurn { $0.addPicture(one) } }
            })
        case .pickPhoto:
            show(.library)
        case .takePhoto:
            show(.camera)
        case let .savePhoto(name):
            savePhoto(name)
        case let .sharePicture(name):
            sharePicture(name)
        case let .openLocation(location):
            open(location)
        case let .placeUnused(location):
            inTurn { $0.removeEmpty(location) }
        case .importSubTool:
            pick([.item], several: true, then: { files, all in files.inTurn { $0.importToolFiles(all) } })
        case .importPages:
            pick([.item], several: true, then: { files, all in files.inTurn { $0.importPages(all) } })
        case .importColourSet:
            pick([.item], then: { files, all in
                if let one = all.first { files.inTurn { $0.importColourSet(one) } }
            })
        case .importWorkspace:
            pick([.item], then: { files, all in
                if let one = all.first { files.inTurn { $0.importWorkspace(one) } }
            })
        case .importAutoActions:
            pick([.item], then: { files, all in
                if let one = all.first { files.inTurn { $0.importAutoActions(one) } }
            })
        case let .exportColourSet(name):
            let session = model.session
            export(name) { try session.colourSetFile(name: $0) }
        case let .exportWorkspace(name):
            let session = model.session
            export(name) { session.workspaceFile(name: $0) }
        case let .exportAutoActions(name):
            let session = model.session
            export(name) { session.autoActionFile(name: $0) }
        case let .exportSubTool(name):
            let session = model.session
            export(name) { _ in try session.subToolFile() }
        case let .exportToolGroup(name):
            let session = model.session
            export(name) { _ in try session.toolGroupFile() }
        case .exportSubTools:
            pick([.folder], then: { files, all in
                if let one = all.first { files.inTurn { $0.exportSubTools(into: one) } }
            })
        case let .exportTimelapse(name):
            place(name, then: { files, location in files.exportTimelapse(to: location) })
        case .chooseFolder:
            pick([.folder], none: { $0.nothingChosen() }, then: { files, all in
                guard let one = all.first else { return }
                files.model.session.folderChosen(location: one, shown: files.places.name(one))
                files.model.changed()
            })
        case let .chooseExport(name, kind):
            chooseExport(name, kind)
        case let .save(name, kind, ask, location):
            save(name: name, kind: kind, ask: ask, location: location)
        case let .saveInFolder(folder, name, kind):
            inTurn { $0.saveIn(folder, name: name, kind: kind) }
        case let .writeInFolder(folder, name):
            inTurn { $0.writeIn(folder, name: name) }
        case let .removeInFolder(folder, name):
            inTurn { $0.removeIn(folder, name: name) }
        case let .readInFolder(folder, name):
            inTurn { $0.readIn(folder, name: name) }
        case let .readPage(page, file, newTab):
            inTurn { $0.readPage(work: page, file: file, newTab: newTab) }
        case let .pasteClipboard(newDocument, shown):
            paste(newDocument: newDocument, shown: shown)
        case .claimClipboard:
            // our own copy is what pastes now: the system's clipboard lets go of a picture
            UIPasteboard.general.items = []
        case .copyPicture:
            copyPicture()
        case .shareLog:
            if let controller { AppLog.share(from: controller, over: controller.view) }
        case .window, .quit:
            // (the desktop's own title bar and menu)
            break
        }
    }

    /// Opens the file at `location`, in turn.
    private func open(_ location: String) {
        fileInTurn(saving: false, location) { $0.open(Handed(place: location, lasting: true)) }
    }

    private func save(name: String, kind: FileKind, ask: Bool, location: String?) {
        // the document it is asked for is written, whichever is shown by then
        let doc = model.session.askedDocument()
        if !ask, let location {
            fileInTurn(saving: true, location) { $0.save(location, asked: kind, doc: doc, known: true) }
            return
        }
        switch kind {
        case .webp, .psb, .pdf, .gif, .apng, .avi, .webpAnim:
            chooseExport(name, kind)
        default:
            let document = kind == .project || kind == .clip
            // (what waited on the document's save, the prompt's, stays undone)
            place(name, none: { if document { $0.nothingChosen() } }, then: { files, location in
                files.fileInTurn(saving: true, location) { $0.save(location, asked: kind, doc: doc, known: false) }
            })
        }
    }

    /// Where an export goes: its settings are asked next, then a save writes it there.
    private func chooseExport(_ name: String, _ kind: FileKind) {
        place(name, then: { files, location in
            files.model.session.exportChosen(name: files.places.name(location), location: location, kind: kind)
            files.model.changed()
        })
    }

    private func export(_ name: String, _ make: @escaping (String) throws -> Data) {
        place(name, then: { files, location in
            files.inTurn { $0.export(location, make) }
        })
    }

    /// The canvas's timelapse as a video at `location`, on a queue of its own: files may be saved and
    /// opened while it is made.
    private func exportTimelapse(to location: String) {
        let done = Background.begin("timelapse")
        let (files, model) = (self.work, self.model)
        DispatchQueue.global(qos: .userInitiated).async {
            files.exportTimelapse(location) { DispatchQueue.main.async { model.changed() } }
            DispatchQueue.main.async {
                model.changed()
                done()
            }
        }
    }

    private func nothingChosen() {
        model.session.saveCancelled()
        model.changed()
    }

    // MARK: files from other apps

    /// Files another app opened the app with or shared to it, warm or cold: the tool files and archives
    /// together as one import; any other file is opened as a document, one after the other.
    func shared(_ contexts: Set<UIOpenURLContext>) {
        let files = contexts.filter { $0.url.isFileURL }
            .sorted { $0.url.lastPathComponent < $1.url.lastPathComponent }
            .map { context in (url: context.url, handed: Handed(place: places.take(context.url), lasting: context.options.openInPlace)) }
        let tools = files.filter { isToolFile(name: $0.url.lastPathComponent) }
        if !tools.isEmpty {
            inTurn { $0.importToolFiles(tools.map { $0.handed.place }) }
        }
        for file in files where !isToolFile(name: file.url.lastPathComponent) {
            fileInTurn(saving: false, file.handed.place) { $0.open(file.handed) }
        }
        // the copies the system made for the app are its own to clear away
        let copies = files.filter { !$0.handed.lasting }.map { $0.url }
        if !copies.isEmpty {
            inTurn { _ in copies.forEach(Folders.clear) }
        }
    }

    /// The kinds of thing that may be dragged in.
    static let dropped = [UTType.data.identifier]

    /// A file dragged in from another app.
    func drop(_ item: NSItemProvider) {
        let kinds = item.registeredTypeIdentifiers.filter { UTType($0)?.conforms(to: .data) ?? false }
        // (a photo comes in several forms: one the core reads, where there is one)
        let read = [UTType.png.identifier, UTType.jpeg.identifier]
        guard let kind = kinds.first(where: read.contains) ?? kinds.first else { return }
        _ = item.loadInPlaceFileRepresentation(forTypeIdentifier: kind) { [weak self] url, inPlace, error in
            var given = url
            if let url, !inPlace {
                // lent for as long as this takes: a copy is read when its turn comes
                given = Self.lent(url)
            }
            let (files, file) = (self, given)
            let failed = error.map(plainWords)
            DispatchQueue.main.async {
                files?.dropped(file, lasting: inPlace, failed: failed)
            }
        }
    }

    private func dropped(_ url: URL?, lasting: Bool, failed: String?) {
        guard let url else {
            logProblem(what: "a file dragged in", text: failed ?? "it couldn't be copied")
            model.tell("The file couldn't be read.")
            return
        }
        let file = Handed(place: places.take(url), lasting: lasting)
        inTurn { files in
            files.drop(file)
            if !lasting { Folders.clear(url.deletingLastPathComponent()) }
        }
    }

    /// A copy of `url` in a folder of its own among the files lent.
    private nonisolated static func lent(_ url: URL) -> URL? {
        let folder = Folders.lent.appendingPathComponent(UUID().uuidString, isDirectory: true)
        Folders.make(folder)
        let copy = folder.appendingPathComponent(url.lastPathComponent)
        do {
            try FileManager.default.copyItem(at: url, to: copy)
            return copy
        } catch {
            Folders.clear(folder)
            return nil
        }
    }

    // MARK: the clipboard

    /// Edit > Paste and File > Create New from Clipboard: a picture on the system's clipboard (one
    /// another app copied) goes to the core; with none, Paste takes the app's own copy.
    private func paste(newDocument: Bool, shown: Bool) {
        let board = UIPasteboard.general
        var picture: Data?
        if board.hasImages {
            picture = board.data(forPasteboardType: UTType.png.identifier)
                ?? board.data(forPasteboardType: UTType.jpeg.identifier)
                ?? board.image?.pngData()
        }
        let (session, bytes) = (model.session, picture)
        inTurn { _ in
            let pasted = bytes.map { session.pastePicture(bytes: $0, newDocument: newDocument) } ?? false
            if !pasted, !newDocument { _ = session.pasteOwn(shown: shown) }
        }
    }

    /// Preferences › Performance › Clipboard asks for copied pictures on the system's clipboard: the
    /// core's PNG of what was just copied is put there for other apps to paste.
    private func copyPicture() {
        let session = model.session
        inTurn { _ in
            let png = session.copiedPicture()
            DispatchQueue.main.async {
                if let png {
                    UIPasteboard.general.setData(png, forPasteboardType: UTType.png.identifier)
                } else {
                    UIPasteboard.general.items = []
                }
            }
        }
    }

    // MARK: photos

    /// The system's photo library or camera, for one picture: the core puts it where it asked for it.
    private func show(_ source: PhotoSource) {
        guard let controller else { return }
        let picking = PhotoPicking { [weak self] picking, answer in
            guard let self else { return }
            self.photos.removeAll { $0 === picking }
            self.controller?.takesKeys()
            switch answer {
            case let .photo(name, data):
                let session = self.model.session
                self.inTurn { _ in _ = session.addPicture(name: name, bytes: data) }
            case let .failed(why):
                logProblem(what: "a photo", text: why)
                self.model.tell("The photo couldn't be read.")
            case .none:
                break
            }
        }
        photos.append(picking)
        picking.show(source, over: topmost(of: controller))
    }

    /// The canvas, its layers as one, added to the person's photos.
    private func savePhoto(_ name: String) {
        let done = Background.begin("photo")
        let model = self.model
        inTurn { files in
            guard let png = files.picture(name) else { return DispatchQueue.main.async { done() } }
            addToPhotos(png, name: plainFileName(name: name)) { said in
                DispatchQueue.main.async {
                    model.tell(said)
                    done()
                }
            }
        }
    }

    /// The canvas, its layers as one, handed to the share sheet as a file named `name`.
    private func sharePicture(_ name: String) {
        inTurn { [weak self] files in
            guard let png = files.picture(name) else { return }
            // (the last one shared goes)
            Folders.clear(Folders.shared)
            Folders.make(Folders.shared)
            let file = Folders.shared.appendingPathComponent(plainFileName(name: name))
            let written = (try? png.write(to: file)) != nil
            DispatchQueue.main.async { [weak self] in
                guard let self, let controller = self.controller else { return }
                guard written else {
                    self.model.tell("\(name) couldn't be shared: there isn't enough storage free.")
                    return
                }
                AppLog.offer(file, from: controller, over: controller.view)
            }
        }
    }

    // MARK: the pickers

    /// What the system calls files of brushes, here or by another app that knows them.
    private static let brushes = ["sut", "sutg", "abr"].flatMap {
        UTType.types(tag: $0, tagClass: .filenameExtension, conformingTo: nil)
    }

    /// The system's picker for files of `kinds` (or a folder), left where they are: `then` with their
    /// addresses, `none` when nothing was picked.
    private func pick(
        _ kinds: [UTType], several: Bool = false, none: @escaping (Files) -> Void = { _ in },
        then: @escaping (Files, [String]) -> Void
    ) {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: false)
        picker.allowsMultipleSelection = several
        show(picker) { files, urls in
            if urls.isEmpty {
                none(files)
            } else {
                then(files, urls.map(files.places.take))
            }
        }
    }

    /// The system's picker for where a new file goes, named `name` to start with: an empty one is put
    /// there, and `then` has its address.
    private func place(
        _ name: String, none: @escaping (Files) -> Void = { _ in }, then: @escaping (Files, String) -> Void
    ) {
        let folder = Folders.placing.appendingPathComponent(UUID().uuidString, isDirectory: true)
        Folders.make(folder)
        let empty = folder.appendingPathComponent(plainFileName(name: name))
        guard FileManager.default.createFile(atPath: empty.path, contents: nil) else {
            none(self)
            model.tell("\(name) couldn't be saved: there isn't enough storage free.")
            return
        }
        let picker = UIDocumentPickerViewController(forExporting: [empty], asCopy: false)
        show(picker) { files, urls in
            Folders.clear(folder)
            if let url = urls.first {
                then(files, files.places.take(url))
            } else {
                none(files)
            }
        }
    }

    private func show(_ picker: UIDocumentPickerViewController, _ done: @escaping (Files, [URL]) -> Void) {
        guard let controller else { return }
        picker.shouldShowFileExtensions = true
        let picking = Picking { [weak self] picking, urls in
            guard let self else { return }
            self.pickers.removeAll { $0 === picking }
            done(self, urls)
            self.controller?.takesKeys()
        }
        pickers.append(picking)
        picker.delegate = picking
        topmost(of: controller).present(picker, animated: true)
        // (one swiped away picked nothing)
        picker.presentationController?.delegate = picking
    }
}

/// One picker shown: what it gave, told once.
@MainActor
private final class Picking: NSObject, UIDocumentPickerDelegate, UIAdaptivePresentationControllerDelegate {
    private var done: ((Picking, [URL]) -> Void)?

    init(_ done: @escaping (Picking, [URL]) -> Void) {
        self.done = done
    }

    private func finish(_ urls: [URL]) {
        let done = self.done
        self.done = nil
        done?(self, urls)
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        finish(urls)
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        finish([])
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        finish([])
    }
}

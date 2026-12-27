import Foundation

/// A file or folder handed to the app: where it is, and whether it may be opened again later (lent
/// ones aren't in File › Recent, nor saved back to).
struct Handed {
    let place: String
    let lasting: Bool

    /// Its address for the core.
    var location: String { lasting ? place : "" }
}

/// The work with the person's files, on the files' own queue: what is read goes to the core, what
/// the core has to write goes to its file. The same steps as the Android app's.
final class FileWork: @unchecked Sendable {
    private let session: Session
    private let places: Places
    /// Where the whole copies of saves being written are kept.
    private let saving = Folders.saving.path

    init(session: Session, places: Places) {
        self.session = session
        self.places = places
    }

    // MARK: reaching the files

    /// Does `work` with the file at `url` while no other program writes it (one that is only in the
    /// cloud is fetched first).
    private func reading<T>(_ url: URL, _ work: (URL) throws -> T) throws -> T {
        var refused: NSError?
        var result: Result<T, Error>?
        NSFileCoordinator(filePresenter: nil).coordinate(readingItemAt: url, options: [], error: &refused) { now in
            result = Result { try work(now) }
        }
        if let refused { throw refused }
        guard let result else { throw CocoaError(.fileReadUnknown) }
        return try result.get()
    }

    /// Does `work` with the file at `url` while no other program reads or writes it.
    private func writing(_ url: URL, options: NSFileCoordinator.WritingOptions = [], _ work: (URL) throws -> Void) throws {
        var refused: NSError?
        var result: Result<Void, Error>?
        NSFileCoordinator(filePresenter: nil).coordinate(writingItemAt: url, options: options, error: &refused) { now in
            result = Result { try work(now) }
        }
        if let refused { throw refused }
        guard let result else { throw CocoaError(.fileWriteUnknown) }
        try result.get()
    }

    /// Hands the file at `place` to `use` as one the core can read itself; false when it can't be read
    /// (`failed` is told why).
    private func read(_ place: String, failed: (Error) -> Void = { _ in }, _ use: (String) -> Void) -> Bool {
        do {
            try places.reach(place) { url in
                try reading(url) { now in
                    guard FileManager.default.isReadableFile(atPath: now.path) else { throw CocoaError(.fileReadNoSuchFile) }
                    use(now.path)
                }
            }
            return true
        } catch {
            logProblem(what: "reading a file", text: plainWords(error))
            failed(error)
            return false
        }
    }

    /// `read`, the user told when the file couldn't be read.
    private func readOrTell(_ place: String, name: String, _ use: (String) -> Void) {
        var why: Error?
        if read(place, failed: { why = $0 }, use) { return }
        session.openFailed(name: name, location: place, reason: why.map(words) ?? "", gone: why.map(Self.unreadable) ?? false)
    }

    private enum Bytes {
        case read(Data)
        case tooLarge
        case unread
    }

    /// The file at `place` whole, never more than `limit` bytes of it.
    private func bytes(_ place: String, limit: Int) -> Bytes {
        var got = Bytes.unread
        _ = read(place) { path in
            let size = Self.now(path)?.size ?? 0
            if size > UInt64(limit) {
                got = .tooLarge
            } else if let data = FileManager.default.contents(atPath: path) {
                got = .read(data)
            }
        }
        return got
    }

    /// What the system says of a file now: its size and when it last changed (milliseconds).
    private static func now(_ path: String) -> (size: UInt64?, time: Int64?)? {
        guard let said = try? FileManager.default.attributesOfItem(atPath: path) else { return nil }
        let size = (said[.size] as? NSNumber)?.uint64Value
        let changed = said[.modificationDate] as? Date
        return (size, changed.map { Int64($0.timeIntervalSince1970 * 1000) })
    }

    /// Tells the core when the document it is handed next was last changed.
    private func tellTime(_ place: String) {
        let time = try? places.reach(place) { Self.now($0.path)?.time }
        session.fileTime(time: time)
    }

    /// Whether another program changed the document at `url` (the one numbered `doc`, or a work's
    /// `name`) since it was read or written here: the core asks what to do then, and it isn't
    /// written over.
    private func changedOutside(_ url: URL, name: String, doc: UInt64?) -> Bool {
        guard let now = Self.now(url.path) else { return false }
        let check: FileCheck
        if let doc {
            check = session.documentChangedOutside(doc: doc, size: now.size, time: now.time)
        } else {
            check = session.changedOutside(name: name, size: now.size, time: now.time)
        }
        switch check {
        case .same:
            return false
        case .changed:
            return true
        case .read:
            let changed = try? reading(url) { now -> Bool in
                if let doc { return session.documentLookedAtFrom(doc: doc, path: now.path) }
                return session.lookedAtFrom(name: name, path: now.path)
            }
            return changed ?? false
        }
    }

    // MARK: opening

    /// Opens a file as a document.
    func open(_ file: Handed) {
        let name = places.name(file.place)
        tellTime(file.place)
        readOrTell(file.place, name: name) { path in
            _ = session.openFileFrom(name: name, location: file.location, path: path)
        }
    }

    /// A file dragged in from another app: the core brings a sub tool file in and opens anything else.
    func drop(_ file: Handed) {
        let name = places.name(file.place)
        tellTime(file.place)
        readOrTell(file.place, name: name) { path in
            _ = session.dropFileFrom(name: name, location: file.location, path: path)
        }
    }

    /// A picture picked as a Color Match source.
    func addPicture(_ place: String) {
        let name = places.name(place)
        if case let .read(data) = bytes(place, limit: .max) {
            _ = session.addPicture(name: name, bytes: data)
        } else {
            session.tell(reason: "\(name) couldn't be read.")
        }
    }

    /// The canvas as a PNG, its layers as one; when it can't be made, that is told and there is none.
    func picture(_ name: String) -> Data? {
        do {
            return try session.fileBytes(kind: .png)
        } catch {
            logProblem(what: "a picture of the canvas", text: plainWords(error))
            session.tell(reason: "\(name) couldn't be made: \(words(error))")
            return nil
        }
    }

    /// Files picked to be pages of the work shown (Story > Import Page(s)), in their order.
    func importPages(_ all: [String]) {
        for place in all {
            let name = places.name(place)
            readOrTell(place, name: name) { path in
                _ = session.importPageFrom(name: name, path: path)
            }
        }
    }

    /// The most a tool file (or the .zip of them) may be, and the most files taken in one go.
    private static let toolFileMost = 256 << 20
    private static let toolFilesAtOnce = 500

    /// Sub tool files, tool group files, brush files or .zip archives of them: read within bounds,
    /// handed to the core together, which tells in one line what came in and where, and which files
    /// did not and why.
    func importToolFiles(_ all: [String]) {
        var names: [String] = []
        var files: [Data] = []
        var unread: [String] = []
        var held = 0
        for place in all.prefix(Self.toolFilesAtOnce) {
            let name = places.name(place)
            switch bytes(place, limit: Self.toolFileMost) {
            case .tooLarge:
                unread.append("\(name): it is larger than the app takes.")
            case .unread:
                unread.append("\(name): it couldn't be read.")
            case let .read(data):
                if held + data.count > Self.toolFileMost {
                    unread.append("\(name): not taken, the files are too large together.")
                } else {
                    held += data.count
                    names.append(name)
                    files.append(data)
                }
            }
        }
        if all.count > Self.toolFilesAtOnce {
            unread.append("\(all.count - Self.toolFilesAtOnce) more files: not taken, \(Self.toolFilesAtOnce) at most at once.")
        }
        _ = session.importSubToolFiles(names: names, files: files, unread: unread)
    }

    /// A small file of the app's own kinds, handed to `use`; `kind` names it for one too large.
    private func importSmall(_ place: String, limit: Int, kind: String, _ use: (String, Data) -> Void) {
        let name = places.name(place)
        switch bytes(place, limit: limit) {
        case let .read(data): use(name, data)
        case .tooLarge: session.tell(reason: "\(name) is larger than \(kind) can be.")
        case .unread: session.tell(reason: "\(name) couldn't be read.")
        }
    }

    func importColourSet(_ place: String) {
        importSmall(place, limit: 8 << 20, kind: "a color set file") { _ = session.importColourSet(name: $0, bytes: $1) }
    }

    func importWorkspace(_ place: String) {
        importSmall(place, limit: 4 << 20, kind: "a workspace file") { _ = session.importWorkspace(name: $0, bytes: $1) }
    }

    func importAutoActions(_ place: String) {
        importSmall(place, limit: 4 << 20, kind: "an auto action set") { _ = session.importAutoActions(name: $0, bytes: $1) }
    }

    // MARK: writing

    /// Writes the copy kept as `kept` over the file at `url`, in pieces, so that a very large one
    /// needn't fit the app's memory. Writing a file empties it first, so the whole copy stays in the
    /// app's own files until the write is done: one cut short (the app stopped, the storage full) is
    /// finished at the next start. `makes`: a file that isn't there is made.
    private func writeKept(_ kept: UInt64, over url: URL, makes: Bool) throws {
        var begun = false
        do {
            try writing(url) { now in
                try copy(kept, over: now, makes: makes) { begun = true }
            }
        } catch {
            // never begun: the document is as it was
            if !begun { saveDone(folder: saving, id: kept) }
            throw error
        }
        saveDone(folder: saving, id: kept)
    }

    private func copy(_ kept: UInt64, over url: URL, makes: Bool, begun: () -> Void) throws {
        let files = FileManager.default
        if makes, !files.fileExists(atPath: url.path), !files.createFile(atPath: url.path, contents: nil) {
            throw CocoaError(.fileWriteNoPermission)
        }
        let from = try FileHandle(forReadingFrom: URL(fileURLWithPath: keptSavePath(folder: saving, id: kept)))
        defer { try? from.close() }
        let to = try FileHandle(forWritingTo: url)
        defer { try? to.close() }
        begun()
        try to.truncate(atOffset: 0)
        var more = true
        while more {
            more = try autoreleasepool {
                guard let piece = try from.read(upToCount: 1 << 20), !piece.isEmpty else { return false }
                try to.write(contentsOf: piece)
                return true
            }
        }
        try to.synchronize()
    }

    /// Writes what `make` gives (an export's bytes, from its file's name) to the file at `place`.
    func export(_ place: String, _ make: (String) throws -> Data) {
        let name = places.name(place)
        do {
            try writeWhole(make(name), name: name, place: place)
        } catch {
            session.tell(reason: "\(name) couldn't be saved: \(words(error))")
        }
    }

    private func writeWhole(_ data: Data, name: String, place: String) throws {
        try places.reach(place) { url in
            let kept = try keepSave(folder: saving, location: place, name: name, document: false, bytes: data)
            try writeKept(kept, over: url, makes: true)
        }
    }

    /// The canvas's timelapse made as a video among the app's own files, then copied to the file at
    /// `place`; `begun` once it is under way. One that failed or was stopped leaves no empty file there.
    func exportTimelapse(_ place: String, begun: () -> Void) {
        guard let film = session.timelapseBegin() else { return }
        begun()
        let name = places.name(place)
        let made = FileManager.default.temporaryDirectory.appendingPathComponent("timelapse-\(UUID().uuidString).mp4")
        defer { try? FileManager.default.removeItem(at: made) }
        do {
            try places.reach(place) { url in
                let empty = (Self.now(url.path)?.size ?? 0) == 0
                do {
                    try VideoWriter.write(film, to: made)
                    if film.stopped() { throw CancellationError() }
                    try writing(url) { now in try Self.copyOver(made, now) }
                } catch {
                    if empty { try? writing(url, options: .forDeleting) { try FileManager.default.removeItem(at: $0) } }
                    throw error
                }
            }
            session.timelapseEnds(name: name, error: nil)
        } catch {
            if !film.stopped() { logProblem(what: "making a timelapse", text: plainWords(error)) }
            session.timelapseEnds(name: name, error: words(error))
        }
    }

    /// The file at `from` copied over the one at `to`, in pieces.
    private static func copyOver(_ from: URL, _ to: URL) throws {
        if !FileManager.default.fileExists(atPath: to.path) {
            guard FileManager.default.createFile(atPath: to.path, contents: nil) else { throw CocoaError(.fileWriteNoPermission) }
        }
        let source = try FileHandle(forReadingFrom: from)
        defer { try? source.close() }
        let target = try FileHandle(forWritingTo: to)
        defer { try? target.close() }
        try target.truncate(atOffset: 0)
        var more = true
        while more {
            try autoreleasepool {
                guard let piece = try source.read(upToCount: 1 << 20), !piece.isEmpty else {
                    more = false
                    return
                }
                try target.write(contentsOf: piece)
            }
        }
        try target.synchronize()
    }

    /// Each of the group in hand's sub tools written as a file of its own into the folder at `folder`.
    func exportSubTools(into folder: String) {
        do {
            try places.reach(folder) { root in
                for i in 0..<session.groupSubToolCount() {
                    let name = plainFileName(name: session.groupSubToolName(index: i))
                    let data = try session.groupSubToolBytes(index: i)
                    let free = Self.free(name, in: root)
                    let place = Places.inside(folder, [free])
                    let kept = try keepSave(folder: saving, location: place, name: free, document: false, bytes: data)
                    try writeKept(kept, over: root.appendingPathComponent(free), makes: true)
                }
            }
        } catch {
            session.tell(reason: "The sub tools couldn't be saved: \(words(error))")
        }
    }

    /// `name`, numbered where `folder` has a file of that name already.
    private static func free(_ name: String, in folder: URL) -> String {
        for number in 0..<UInt32(10_000) {
            // (the first: as it is, the second: 2)
            let now = numberedFileName(name: name, number: number == 0 ? 0 : number + 1)
            if !FileManager.default.fileExists(atPath: folder.appendingPathComponent(now).path) { return now }
        }
        return name
    }

    /// Writes document `doc`, asked for as `asked`, to the file at `place`: its own (`known`), or one
    /// just picked.
    func save(_ place: String, asked: FileKind, doc: UInt64, known: Bool) {
        let name = places.name(place)
        // the document's own file, changed by another program since: the core asks, nothing is written
        if known, asked == .project || asked == .clip {
            let changed = try? places.reach(place) { changedOutside($0, name: "", doc: doc) }
            if changed ?? false { return }
        }
        // the document saved as either of its formats: the name chosen says which; back to its own
        // file it keeps its format, whatever the file is called (the core's rule)
        let kind = writtenKind(asked: asked, name: name, picked: !known)
        // a name typed as a .clip's, which would lose something: the core asks first
        if !known, kind == .clip, !session.placeChosen(name: name, location: place, kind: kind) { return }
        do {
            try places.reach(place) { url in
                let kept = try session.keepFile(folder: saving, location: place, name: name, kind: kind, doc: doc)
                try writeKept(kept, over: url, makes: !known)
            }
        } catch {
            // renamed, moved or deleted elsewhere: the core asks for another place
            let gone = known && Self.missing(error)
            logProblem(what: "saving a document", text: plainWords(error))
            session.saveFailed(doc: doc, name: name, location: place, reason: words(error), gone: gone)
            return
        }
        tellTime(place)
        session.savedAt(name: name, location: place, kind: kind)
    }

    /// Whether the file isn't there any more, or isn't the app's to read.
    private static func unreadable(_ error: Error) -> Bool {
        missing(error) || (error as? CocoaError)?.code == .fileReadNoPermission
    }

    private static func missing(_ error: Error) -> Bool {
        guard let code = (error as? CocoaError)?.code else { return false }
        return code == .fileNoSuchFile || code == .fileReadNoSuchFile
    }

    // MARK: the folders picked

    /// Writes the export of `kind` into the folder at `folder` as `name` (a batch export's file).
    func saveIn(_ folder: String, name: String, kind: FileKind) {
        var saved = false
        do {
            try places.reach(folder) { root in
                let free = Self.free(plainFileName(name: name), in: root)
                let place = Places.inside(folder, [free])
                let kept = try session.keepExport(folder: saving, location: place, name: free, kind: kind)
                try writeKept(kept, over: root.appendingPathComponent(free), makes: true)
            }
            saved = true
        } catch {
            session.tell(reason: "\(name) couldn't be saved: \(words(error))")
        }
        session.savedInFolder(ok: saved)
    }

    /// A work's file `name` (which may lead with folders of its own) written into the folder picked.
    func writeIn(_ folder: String, name: String) {
        let steps = stepsInFolder(name: name)
        let last = steps.last ?? name
        var written = false
        do {
            guard !steps.isEmpty else { throw CocoaError(.fileWriteInvalidFileName) }
            let asked = try places.reach(folder) { root -> Bool in
                let url = steps.reduce(root) { $0.appendingPathComponent($1) }
                // a work's file changed by another program since: the core asks, nothing is written
                if changedOutside(url, name: name, doc: nil) { return true }
                try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
                let place = Places.inside(folder, steps)
                let kept = try session.keepFolderFile(folder: saving, location: place, name: last, file: name)
                try writeKept(kept, over: url, makes: true)
                session.fileTime(time: Self.now(url.path)?.time)
                return false
            }
            if asked { return }
            written = true
        } catch {
            session.tell(reason: "\(last) couldn't be saved: \(words(error))")
        }
        session.writtenInFolder(name: name, ok: written)
    }

    /// The empty file put at `place` as it was picked, removed: nothing is written to it after all.
    func removeEmpty(_ place: String) {
        do {
            try places.reach(place) { url in
                let size = try FileManager.default.attributesOfItem(atPath: url.path)[.size] as? NSNumber
                guard size?.intValue == 0 else { return }
                try writing(url, options: .forDeleting) { try FileManager.default.removeItem(at: $0) }
            }
        } catch {
            logProblem(what: "removing an empty file", text: plainWords(error))
        }
    }

    /// A work's page taken out: its file removed from the work's folder.
    func removeIn(_ folder: String, name: String) {
        let steps = stepsInFolder(name: name)
        guard !steps.isEmpty else { return }
        do {
            try places.reach(folder) { root in
                let url = steps.reduce(root) { $0.appendingPathComponent($1) }
                guard FileManager.default.fileExists(atPath: url.path) else { return }
                try writing(url, options: .forDeleting) { try FileManager.default.removeItem(at: $0) }
            }
        } catch {
            logProblem(what: "removing a page's file", text: plainWords(error))
        }
    }

    /// A work's file read from the folder picked, handed to the core (none when unread).
    func readIn(_ folder: String, name: String) {
        let steps = stepsInFolder(name: name)
        var read = false
        if !steps.isEmpty {
            let place = Places.inside(folder, steps)
            tellTime(place)
            read = self.read(place) { session.readInFolderFrom(name: name, path: $0) }
        }
        if !read { session.readInFolder(name: name, bytes: nil) }
    }

    /// A page of a work asked for.
    func readPage(work: UInt64, file: String, newTab: Bool) {
        session.readPage(work: work, file: file, newTab: newTab)
    }

    // MARK: saves cut short

    /// The saves an earlier run left cut short (their whole copies still kept): each is written to its
    /// document again, unless another program changed that since. One that can't be written is opened
    /// from its copy when it is a document, and the user is told either way.
    func finishKeptSaves() {
        for kept in keptSaves(folder: saving) {
            finish(kept)
            saveDone(folder: saving, id: kept.id)
        }
    }

    private func finish(_ kept: KeptSave) {
        let name = kept.name.isEmpty ? "A file" : kept.name
        let copied = keptSavePath(folder: saving, id: kept.id)
        guard FileManager.default.isReadableFile(atPath: copied) else { return }
        // changed by another program since: it stays as it is
        var changed = false
        _ = read(kept.location) { changed = !keptSaveContinues(folder: saving, id: kept.id, path: $0) }
        var written = false
        if !changed {
            do {
                try places.reach(kept.location) { url in
                    try writing(url) { try copy(kept.id, over: $0, makes: false) {} }
                }
                written = true
            } catch {
                logProblem(what: "finishing a save cut short", text: plainWords(error))
            }
        }
        let opened = !written && kept.document && session.openKeptAt(name: kept.name, path: copied)
        let said: String
        if written {
            said = "Its save is finished now."
        } else if opened && changed {
            session.tell(
                reason: "\(name) wasn't saved whole last time and was changed by another program since: that file is as "
                    + "it was. What was being saved is open from the copy kept: save it as a file of its own."
            )
            return
        } else if changed {
            said = "It was changed by another program since and is as it was."
        } else if opened {
            said = "It is open from the copy kept: save it again."
        } else {
            session.tell(reason: "\(name) wasn't saved whole last time.")
            return
        }
        session.tell(reason: "\(name) wasn't saved whole last time. \(said)")
    }
}

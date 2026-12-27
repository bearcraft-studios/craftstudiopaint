import Foundation

/// The files and folders the person picked, which the core knows by their addresses: each is kept
/// as a bookmark, which finds it and may open it again after a restart, wherever it was moved to.
/// Asked from the interface's thread and the files'.
final class Places: @unchecked Sendable {
    private struct Mark: Codable {
        var bookmark: Data
        var used: Date
    }

    private let lock = NSLock()
    /// This run's, as the system handed them over.
    private var live: [String: URL] = [:]
    private var marks: [String: Mark]
    private let file = Folders.kept.appendingPathComponent("places.plist")
    /// The most kept, those used last: File › Recent and a work's folders are far fewer.
    private static let most = 200

    init() {
        let kept = try? Data(contentsOf: file)
        marks = kept.flatMap { try? PropertyListDecoder().decode([String: Mark].self, from: $0) } ?? [:]
    }

    /// Remembers `url`, as the system handed it over: its address for the core.
    func take(_ url: URL) -> String {
        let location = url.absoluteString
        let open = url.startAccessingSecurityScopedResource()
        defer { if open { url.stopAccessingSecurityScopedResource() } }
        var mark: Data?
        do {
            mark = try url.bookmarkData(options: [], includingResourceValuesForKeys: nil, relativeTo: nil)
        } catch {
            // (it is found by its address then, while the app runs)
            logProblem(what: "remembering a file's place", text: plainWords(error))
        }
        lock.lock()
        defer { lock.unlock() }
        live[location] = url
        if let mark {
            marks[location] = Mark(bookmark: mark, used: Date())
            keep()
        }
        return location
    }

    /// The address of what `steps` lead to inside the folder at `location`.
    static func inside(_ location: String, _ steps: [String]) -> String {
        let folder = location.hasSuffix("/") ? location : location + "/"
        let names = steps.map { $0.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? $0 }
        return folder + names.joined(separator: "/")
    }

    /// Does `work` with the file (or folder) at `location`, opened to the app for that long.
    func reach<T>(_ location: String, _ work: (URL) throws -> T) throws -> T {
        guard let (opened, url) = find(location) else { throw CocoaError(.fileNoSuchFile) }
        let open = opened.startAccessingSecurityScopedResource()
        defer { if open { opened.stopAccessingSecurityScopedResource() } }
        return try work(url)
    }

    /// The file's name at `location`.
    func name(_ location: String) -> String {
        find(location)?.url.lastPathComponent ?? ""
    }

    /// What is at `location`, and what has to be opened to get at it: it itself, or the folder it is
    /// in that was picked.
    private func find(_ location: String) -> (opened: URL, url: URL)? {
        lock.lock()
        defer { lock.unlock() }
        if let url = known(location) { return (url, url) }
        let folders = Set(live.keys).union(marks.keys)
            .filter { location.hasPrefix($0.hasSuffix("/") ? $0 : $0 + "/") }
        if let folder = folders.max(by: { $0.count < $1.count }), let root = known(folder) {
            let steps = location.dropFirst(folder.count).split(separator: "/")
            let url = steps.reduce(root) { $0.appendingPathComponent($1.removingPercentEncoding ?? String($1)) }
            return (root, url)
        }
        // one in the app's own folder is where that is now: its name changes with an update
        if let now = placeAfterUpdate(location: location, home: NSHomeDirectory()), let url = URL(string: now), Places.stands(url) {
            return (url, url)
        }
        return URL(string: location).map { ($0, $0) }
    }

    /// The place remembered as `location` (the lock held).
    private func known(_ location: String) -> URL? {
        if let url = live[location], Places.stands(url) || marks[location] == nil { return url }
        guard let mark = marks[location] else { return nil }
        var old = false
        let found = try? URL(resolvingBookmarkData: mark.bookmark, options: [], relativeTo: nil, bookmarkDataIsStale: &old)
        guard let url = found else { return live[location] }
        live[location] = url
        let open = old && url.startAccessingSecurityScopedResource()
        defer { if open { url.stopAccessingSecurityScopedResource() } }
        var bookmark = mark.bookmark
        // (moved since: the bookmark is made again for where it is now)
        if old, let made = try? url.bookmarkData(options: [], includingResourceValuesForKeys: nil, relativeTo: nil) {
            bookmark = made
        }
        marks[location] = Mark(bookmark: bookmark, used: Date())
        keep()
        return url
    }

    /// Whether anything is at `url` still.
    private static func stands(_ url: URL) -> Bool {
        let open = url.startAccessingSecurityScopedResource()
        defer { if open { url.stopAccessingSecurityScopedResource() } }
        return FileManager.default.fileExists(atPath: url.path)
    }

    /// Writes the bookmarks down (the lock held).
    private func keep() {
        if marks.count > Places.most {
            let last = marks.sorted { $0.value.used > $1.value.used }.prefix(Places.most)
            marks = Dictionary(uniqueKeysWithValues: last.map { ($0.key, $0.value) })
        }
        do {
            try PropertyListEncoder().encode(marks).write(to: file, options: .atomic)
        } catch {
            logProblem(what: "keeping the files' places", text: plainWords(error))
        }
    }
}

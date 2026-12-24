import UIKit

/// The iPad's and the iPhone's app: a thin shell over the core's session (crates/core, through
/// UniFFI), as the Android app is. What happens is the core's, and here the core paints it all too,
/// the interface over the canvas; this hands it the input and does what only the system can: the
/// text field with its keyboard, the files, the clipboard, the log's sharing.
@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        // the log first: whatever goes wrong from here on is in it
        AppLog.start()
        DeviceWatch.start()
        Model.shared.start()
        return true
    }

    func application(
        _ application: UIApplication,
        configurationForConnecting connectingSceneSession: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: connectingSceneSession.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }

    /// The system's own shortcuts that the app gives a meaning of its own (Ctrl+W, Ctrl+P, ...) go;
    /// Edit's stay, for the text fields.
    override func buildMenu(with builder: UIMenuBuilder) {
        super.buildMenu(with: builder)
        guard builder.system == .main else { return }
        for menu in [UIMenu.Identifier.format, .newScene, .close, .print, .find] {
            builder.remove(menu: menu)
        }
    }

    func applicationDidReceiveMemoryWarning(_ application: UIApplication) {
        // (Android's step for the app in front with the memory nearly out)
        logTrim(level: 15)
        Model.shared.session.mindMemory(low: true)
    }

    /// The app closed as it should: the log says so.
    func applicationWillTerminate(_ application: UIApplication) {
        Model.shared.session.keepSettings()
        logAppClosed()
    }
}

/// The app's one window.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var editor: EditorController? { window?.rootViewController as? EditorController }

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.backgroundColor = .black
        window.rootViewController = EditorController(model: Model.shared)
        window.makeKeyAndVisible()
        self.window = window
        // a file another app opened the app with (a cold start)
        editor?.files.shared(connectionOptions.urlContexts)
    }

    /// The app already running, opened or shared to again.
    func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) {
        editor?.files.shared(URLContexts)
    }

    func sceneWillEnterForeground(_ scene: UIScene) {
        editor?.comesBack()
    }

    func sceneDidBecomeActive(_ scene: UIScene) {
        editor?.takesKeys()
    }

    /// Something of the system's lies over the app, or the next step is the background.
    func sceneWillResignActive(_ scene: UIScene) {
        editor?.letsGoOfKeys()
    }

    /// Leaving the app (or turning the screen off) keeps the settings and what isn't saved as they
    /// stand, and stops the drawing: the system ends an app that draws from the background.
    func sceneDidEnterBackground(_ scene: UIScene) {
        editor?.goesAway()
        Background.keeping("keeping the work") {
            Model.shared.session.keepSettings()
        }
        logAppInBackground()
    }

    func sceneDidDisconnect(_ scene: UIScene) {
        editor?.goesAway()
        window = nil
    }
}

/// Work the system lets the app finish though it left the screen.
@MainActor
enum Background {
    /// Begins it: `end` is to be called once when it is done.
    static func begin(_ name: String) -> () -> Void {
        var task = UIBackgroundTaskIdentifier.invalid
        let end = {
            guard task != .invalid else { return }
            UIApplication.shared.endBackgroundTask(task)
            task = .invalid
        }
        task = UIApplication.shared.beginBackgroundTask(withName: name) {
            MainActor.assumeIsolated { end() }
        }
        return end
    }

    /// Does all of `work` at once.
    static func keeping(_ name: String, _ work: () -> Void) {
        let end = begin(name)
        work()
        end()
    }
}

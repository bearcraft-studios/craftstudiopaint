package io.github.artcraftandroid.craftstudiopaint

import android.annotation.SuppressLint
import android.app.ActivityManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasViewModel
import io.github.artcraftandroid.craftstudiopaint.canvas.Input
import io.github.artcraftandroid.craftstudiopaint.core.HeldKeys
import io.github.artcraftandroid.craftstudiopaint.core.logAppClosed
import io.github.artcraftandroid.craftstudiopaint.core.logAppInBackground
import io.github.artcraftandroid.craftstudiopaint.core.logTrim
import io.github.artcraftandroid.craftstudiopaint.core.setLogFolder
import io.github.artcraftandroid.craftstudiopaint.ui.EditorScreen
import io.github.artcraftandroid.craftstudiopaint.ui.openSharedFiles
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * The app's one screen, the editor: a thin Compose shell over the core's session (crates/core,
 * through UniFFI). What happens is the core's; this draws what it says and hands it the input.
 */
class MainActivity : ComponentActivity() {
    private val vm: CanvasViewModel by viewModels()
    private var held = HeldKeys(space = false, shift = false, ctrl = false, alt = false)
    private val heat by lazy { DeviceHeat(this) }
    private val frames by lazy { FrameWatch(window) }
    private val mainWatch = MainThreadWatch()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        super.onCreate(savedInstanceState)
        // the log kept in a file of the app's own too (Help › Share Log hands it over)
        setLogFolder(java.io.File(filesDir, "logs").absolutePath)
        RunLog.catchCrashes()
        RunLog.device(this)
        // before the canvas's first window: a start it says the driver didn't end isn't held against it
        RunLog.lastRuns(this)
        // how hot the device runs and the battery saver, for the log's slow frames
        heat.start()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) window.isNavigationBarContrastEnforced = false
        hideSystemBars()
        val model = vm
        // what the device is (the layout follows it until one is chosen), then the settings kept
        // between launches, in the app's own files
        model.start(deviceFacts(this), java.io.File(filesDir, "settings"))
        // Display resolution settings start from the screen's own resolution: its width in
        // pixels, and in millimetres by the pixels an inch the system reports across it
        val screen = resources.displayMetrics
        if (screen.xdpi > 0f) {
            val widthMm = screen.widthPixels / screen.xdpi * 25.4f
            model.session.setScreen(screen.widthPixels.toFloat(), widthMm, screen.density)
        }
        mindMemory()
        // laid out left to right in every language, as the core lays it out
        setContent {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                EditorScreen(model)
            }
        }
        // a file another app opened the app with (a cold start): a recreated activity has had it
        if (savedInstanceState == null) takeSharedFiles(intent)
    }

    /** The app already running, opened or shared to again. */
    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        takeSharedFiles(intent)
    }

    /**
     * Files another app opened the app with or shared to it (one or several): brought in once, the
     * intent's action cleared after, so that a recreated activity doesn't bring them in again.
     */
    private fun takeSharedFiles(intent: android.content.Intent?) {
        intent ?: return
        // opened again from the list of recent apps: the file came in the first time
        if (intent.flags and android.content.Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val uris = when (intent.action) {
            android.content.Intent.ACTION_VIEW -> listOfNotNull(intent.data)
            android.content.Intent.ACTION_SEND ->
                listOfNotNull(androidx.core.content.IntentCompat.getParcelableExtra(intent, android.content.Intent.EXTRA_STREAM, android.net.Uri::class.java))
            android.content.Intent.ACTION_SEND_MULTIPLE ->
                androidx.core.content.IntentCompat.getParcelableArrayListExtra(intent, android.content.Intent.EXTRA_STREAM, android.net.Uri::class.java).orEmpty()
            else -> return
        }
        intent.action = null
        openSharedFiles(this, vm, uris)
    }

    /** A hardware keyboard: the keys held (they change what the pen does), each press and let-go. */
    // Activity's own public method; androidx's ComponentActivity only marks its override restricted
    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        // a field being typed in takes the keys (one let go there is still let go for the canvas)
        if (vm.session.typing()) {
            hold(
                HeldKeys(
                    space = held.space && !(event.keyCode == KeyEvent.KEYCODE_SPACE && event.action == KeyEvent.ACTION_UP),
                    shift = held.shift && event.isShiftPressed,
                    ctrl = held.ctrl && (event.isCtrlPressed || event.isMetaPressed),
                    alt = held.alt && event.isAltPressed,
                ),
            )
            return super.dispatchKeyEvent(event)
        }
        val now = HeldKeys(
            space = if (event.keyCode == KeyEvent.KEYCODE_SPACE) event.action == KeyEvent.ACTION_DOWN else held.space,
            shift = event.isShiftPressed,
            ctrl = event.isCtrlPressed || event.isMetaPressed,
            alt = event.isAltPressed,
        )
        hold(now)
        if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
            val name = Input.keyName(event.keyCode)
            if (name != null && vm.session.key(name, now.ctrl, now.shift, now.alt)) {
                vm.changed()
                return true
            }
        }
        if (event.action == KeyEvent.ACTION_UP) {
            val name = Input.keyName(event.keyCode)
            if (name != null && vm.session.keyUp(name)) {
                vm.changed()
                return true
            }
        }
        if (event.keyCode == KeyEvent.KEYCODE_SPACE) return true
        return super.dispatchKeyEvent(event)
    }

    /** The keys held now, told to the core when they changed. */
    private fun hold(now: HeldKeys) {
        if (now == held) return
        held = now
        vm.session.setHeldKeys(now)
    }

    /** Another window has the keys now (Alt+Tab, the system's panels): their let-go won't come here. */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus) hold(HeldKeys(space = false, shift = false, ctrl = false, alt = false))
    }

    /**
     * The memory looked at every few seconds while the app shows: an app in front isn't told it runs short from
     * Android 14 on. The undo steps are held to their part of it, and where the system is short of it they shrink
     * and what isn't saved is kept at once.
     */
    private fun mindMemory() {
        val manager = getSystemService(ActivityManager::class.java)
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    val memory = ActivityManager.MemoryInfo()
                    manager?.getMemoryInfo(memory)
                    vm.session.mindMemory(memory.lowMemory)
                    vm.changedIfInterface()
                    delay(MEMORY_EVERY_MS)
                }
            }
        }
    }

    /** The system short of memory (before Android 14 also told to an app in front). */
    @Suppress("DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        logTrim(level)
        // (20: only the interface hidden)
        if (level >= TRIM_MEMORY_RUNNING_LOW && level != TRIM_MEMORY_UI_HIDDEN) vm.session.mindMemory(true)
    }

    /** The app shows: its thread and its frames are watched for the log. */
    override fun onStart() {
        super.onStart()
        mainWatch.start()
        frames.start()
        // the system's "Remove animations"
        val pace = Settings.Global.getFloat(contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
        vm.session.setReduceMotion(pace == 0f)
    }

    /** Leaving the app (or turning the screen off) keeps the settings as they stand. */
    override fun onStop() {
        vm.session.keepSettings()
        logAppInBackground()
        mainWatch.stop()
        frames.stop()
        super.onStop()
    }

    /** The app closed as it should (not a configuration change): the log says so. */
    override fun onDestroy() {
        heat.stop()
        if (isFinishing) logAppClosed()
        super.onDestroy()
    }

    private fun hideSystemBars() = systemBars(this, navigation = false)
}

/** How often the memory is looked at. */
private const val MEMORY_EVERY_MS = 5_000L

/**
 * The system's status bar stays shown over the app (as measured, in both modes and both ways up);
 * the navigation bar shows under the phone layout ([navigation], measured: the app laid out between
 * the two) and is hidden in the others, coming back with a swipe from the edge.
 */
fun systemBars(activity: android.app.Activity, navigation: Boolean) {
    // swiped in it lies over the canvas, its light signs unseen on a white one: the system's own shade then
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) activity.window.isNavigationBarContrastEnforced = !navigation
    WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
        systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        show(WindowInsetsCompat.Type.statusBars())
        if (navigation) show(WindowInsetsCompat.Type.navigationBars()) else hide(WindowInsetsCompat.Type.navigationBars())
    }
}

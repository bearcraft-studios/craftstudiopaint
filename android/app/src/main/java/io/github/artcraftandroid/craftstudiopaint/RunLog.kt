package io.github.artcraftandroid.craftstudiopaint

import android.app.Activity
import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.content.pm.ApplicationInfo
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.view.FrameMetrics
import android.view.Window
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat
import androidx.core.content.pm.PackageInfoCompat
import io.github.artcraftandroid.craftstudiopaint.core.LogDevice
import io.github.artcraftandroid.craftstudiopaint.core.RunExit
import io.github.artcraftandroid.craftstudiopaint.core.logDevice
import io.github.artcraftandroid.craftstudiopaint.core.logInterfaceFrame
import io.github.artcraftandroid.craftstudiopaint.core.logLastRuns
import io.github.artcraftandroid.craftstudiopaint.core.logProblem
import io.github.artcraftandroid.craftstudiopaint.core.logSlowFrameMs
import io.github.artcraftandroid.craftstudiopaint.core.logUncaught
import io.github.artcraftandroid.craftstudiopaint.core.runBeforeEnded
import java.io.InputStream

/** What the app's log takes from Android: the device, how the last runs ended, a crash of our Kotlin, slow frames. */
object RunLog {
    /** How many of the last runs' ends are told. */
    private const val RUNS = 5

    /** The most of a trace read, bytes. */
    private const val TRACE_MOST = 256 shl 10

    /** Where the time of the newest end told is kept: its trace is told once. */
    private const val PREFS = "log"
    private const val TOLD = "exitTold"

    private var caught = false

    /** An exception nothing caught: its stack into the log, then the system's handler ends the app. */
    fun catchCrashes() {
        if (caught) return
        caught = true
        val before = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { logUncaught(thread.name, error.stackTraceToString()) }
            before?.uncaughtException(thread, error)
        }
    }

    /** The device's line. */
    fun device(activity: Activity) {
        runCatching {
            val memory = ActivityManager.MemoryInfo()
            activity.getSystemService(ActivityManager::class.java)?.getMemoryInfo(memory)
            val screen = activity.resources.displayMetrics
            val debug = (activity.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0
            val code = PackageInfoCompat.getLongVersionCode(activity.packageManager.getPackageInfo(activity.packageName, 0))
            logDevice(
                LogDevice(
                    app = "version code $code, ${if (debug) "debug" else "release"}",
                    system = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), build ${Build.DISPLAY}",
                    device = "${Build.MANUFACTURER} ${Build.MODEL}",
                    chip = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) "${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}" else Build.HARDWARE,
                    cores = Runtime.getRuntime().availableProcessors().toUInt(),
                    memory = memory.totalMem.toULong(),
                    free = memory.availMem.toULong(),
                    storage = activity.filesDir.usableSpace.toULong(),
                    width = screen.widthPixels.toUInt(),
                    height = screen.heightPixels.toUInt(),
                    density = screen.density,
                    hz = ContextCompat.getDisplayOrDefault(activity).refreshRate,
                ),
            )
        }.onFailure { logProblem("telling the device", "$it") }
    }

    /** How the app's last runs ended, as the system keeps it (Android 11 on). */
    fun lastRuns(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        runCatching {
            val ended = context.getSystemService(ActivityManager::class.java)
                ?.getHistoricalProcessExitReasons(context.packageName, 0, RUNS).orEmpty()
            val newest = ended.firstOrNull() ?: return
            val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            // a run of the app's always leaves a new one: the same again is an activity made anew
            if (newest.timestamp == prefs.getLong(TOLD, 0L)) return
            prefs.edit().putLong(TOLD, newest.timestamp).apply()
            runBeforeEnded(newest.timestamp, newest.reason, newest.status)
            // the rest off this thread: a trace is read
            Thread({
                runCatching { logLastRuns(ended.map { exit(it, it === newest) }) }
                    .onFailure { logProblem("how the last runs ended", "$it") }
            }, "last-runs").start()
        }.onFailure { logProblem("how the last run ended", "$it") }
    }

    @RequiresApi(Build.VERSION_CODES.R)
    private fun exit(e: ApplicationExitInfo, newest: Boolean) = RunExit(
        atMs = e.timestamp,
        reason = e.reason,
        status = e.status,
        importance = e.importance,
        rssKb = e.rss.coerceAtLeast(0).toULong(),
        description = e.description.orEmpty(),
        trace = if (newest && e.reason == ApplicationExitInfo.REASON_ANR) {
            runCatching { e.traceInputStream?.use { String(start(it), Charsets.UTF_8) } }.getOrNull()
        } else {
            null
        },
    )

    private fun start(input: InputStream): ByteArray {
        val bytes = ByteArray(TRACE_MOST)
        var n = 0
        while (n < bytes.size) {
            val read = input.read(bytes, n, bytes.size - n)
            if (read < 0) break
            n += read
        }
        return bytes.copyOf(n)
    }
}

/**
 * The window's frames as the system measures them: a slow one goes to the core's log with where its
 * time went. The system tells each frame's times on a thread of their own, after it.
 */
class FrameWatch(private val window: Window) {
    private var thread: HandlerThread? = null
    private var listener: Window.OnFrameMetricsAvailableListener? = null

    fun start() {
        if (thread != null) return
        val limit = logSlowFrameMs().toLong()
        val t = HandlerThread("frame-watch").apply { start() }
        val l = Window.OnFrameMetricsAvailableListener { _, m, _ ->
            val ms = m.getMetric(FrameMetrics.TOTAL_DURATION) / NS
            if (ms >= limit) runCatching { logInterfaceFrame(ms.toULong(), parts(m)) }
        }
        thread = t
        runCatching { window.addOnFrameMetricsAvailableListener(l, Handler(t.looper)) }
            .onSuccess { listener = l }
            .onFailure { logProblem("watching the frames", "$it") }
    }

    fun stop() {
        listener?.let { runCatching { window.removeOnFrameMetricsAvailableListener(it) } }
        listener = null
        thread?.quitSafely()
        thread = null
    }

    private fun parts(m: FrameMetrics): String {
        val first = if (m.getMetric(FrameMetrics.FIRST_DRAW_FRAME) == 1L) ", the window's first" else ""
        return PARTS.joinToString { (what, id) -> "$what ${m.getMetric(id) / NS} ms" } + first
    }

    private companion object {
        const val NS = 1_000_000L
        val PARTS = listOf(
            "waiting" to FrameMetrics.UNKNOWN_DELAY_DURATION,
            "input" to FrameMetrics.INPUT_HANDLING_DURATION,
            "animation" to FrameMetrics.ANIMATION_DURATION,
            "layout" to FrameMetrics.LAYOUT_MEASURE_DURATION,
            "draw" to FrameMetrics.DRAW_DURATION,
            "sync" to FrameMetrics.SYNC_DURATION,
            "GPU commands" to FrameMetrics.COMMAND_ISSUE_DURATION,
            "swap" to FrameMetrics.SWAP_BUFFERS_DURATION,
        )
    }
}

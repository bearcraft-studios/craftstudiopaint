package io.github.artcraftandroid.craftstudiopaint

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import io.github.artcraftandroid.craftstudiopaint.core.ThreadWatch
import io.github.artcraftandroid.craftstudiopaint.core.WatchTold
import io.github.artcraftandroid.craftstudiopaint.core.logWatchMs
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * Asks the interface's thread to answer every so often while the app shows; when it keeps the question
 * waiting (the core says how long is too long), the log gets where it is, and how long it was gone.
 */
class MainThreadWatch {
    private var watcher: Thread? = null

    fun start() {
        if (watcher != null) return
        val main = Looper.getMainLooper()
        watcher = Thread({ watch(Handler(main), main.thread) }, "main-watch").apply {
            isDaemon = true
            start()
        }
    }

    /** An app out of sight wakes for nothing. */
    fun stop() {
        watcher?.interrupt()
        watcher = null
    }

    private fun watch(handler: Handler, main: Thread) {
        val look = logWatchMs().toLong()
        val answered = AtomicLong(SystemClock.uptimeMillis())
        val asked = AtomicBoolean(false)
        ThreadWatch().use { stalls ->
            try {
                while (true) {
                    // asked again only once it answered: a stuck thread's queue doesn't fill with questions
                    if (asked.compareAndSet(false, true)) {
                        handler.post {
                            answered.set(SystemClock.uptimeMillis())
                            asked.set(false)
                        }
                    }
                    Thread.sleep(look)
                    val told = stalls.look(SystemClock.uptimeMillis().toULong(), answered.get().toULong()) ?: continue
                    stalls.tell(told, if (told is WatchTold.Stalled) stackOf(main) else "")
                }
            } catch (_: InterruptedException) {
                // stopped
            }
        }
    }

    companion object {
        /** How many of the stack's frames go in the log. */
        const val FRAMES = 40

        /** Where [thread] is now, a line a frame. */
        fun stackOf(thread: Thread): String =
            thread.stackTrace.take(FRAMES).joinToString("") { "\n    at $it" }.ifEmpty { "not told" }
    }
}

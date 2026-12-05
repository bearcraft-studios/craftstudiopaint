package io.github.artcraftandroid.craftstudiopaint

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import androidx.core.content.FileProvider
import io.github.artcraftandroid.craftstudiopaint.core.sharedLogName
import io.github.artcraftandroid.craftstudiopaint.core.shareLogFailed
import io.github.artcraftandroid.craftstudiopaint.core.writeLogToShare
import java.io.File

/**
 * Help's Share Log: the core writes the app's log as one text file (this run's and the run
 * before's) into the cache's folder the app's file provider hands out (res/xml/shared_files.xml),
 * and the share sheet offers it to other apps.
 */
object LogShare {
    /** The cache's folder the file provider hands files out from (shared_files.xml's cache-path). */
    const val SHARED_FOLDER = "shared"

    /** The app's file provider's authority for [packageName] (the manifest's `${applicationId}.files`). */
    fun authority(packageName: String) = "$packageName.files"

    /**
     * Makes the log ready to share off the main thread (the core reads both runs' logs) and offers
     * it through the share sheet; [failed] hears, on the main thread, what to say when it couldn't.
     */
    fun share(context: Context, failed: (String) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        Thread({
            val file = File(File(context.cacheDir, SHARED_FOLDER), sharedLogName())
            val written = runCatching { writeLogToShare(file.path) }.getOrDefault(false)
            main.post {
                val shared = written && runCatching {
                    val uri = FileProvider.getUriForFile(context, authority(context.packageName), file)
                    val send = Intent(Intent.ACTION_SEND)
                        .setType("text/plain")
                        .putExtra(Intent.EXTRA_STREAM, uri)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    context.startActivity(Intent.createChooser(send, null))
                }.isSuccess
                if (!shared) failed(shareLogFailed())
            }
        }, "craftstudiopaint-log-share").start()
    }
}

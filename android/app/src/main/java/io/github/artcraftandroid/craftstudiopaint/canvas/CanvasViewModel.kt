package io.github.artcraftandroid.craftstudiopaint.canvas

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.artcraftandroid.craftstudiopaint.core.DeviceFacts
import io.github.artcraftandroid.craftstudiopaint.core.FileKind
import io.github.artcraftandroid.craftstudiopaint.core.LayoutKind
import io.github.artcraftandroid.craftstudiopaint.core.PointerReport
import io.github.artcraftandroid.craftstudiopaint.core.PointerSample
import io.github.artcraftandroid.craftstudiopaint.core.Session
import io.github.artcraftandroid.craftstudiopaint.core.systemFontFolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Keeps the core's session across configuration changes (turning the tablet, a new density), and
 * tells the interface when to read it again.
 */
class CanvasViewModel : ViewModel() {
    /** The document open: a new one, in the tablet's workspace until [start] says what the device is. */
    val session: Session = Session.forApp(LayoutKind.TABLET, false)

    /** Moves on whenever the session may have changed: what the interface shows is read again. */
    var version by mutableIntStateOf(0)
        private set

    /** Moves on with each press or lift that left the interface as it was. */
    var presses by mutableIntStateOf(0)
        private set

    /** The interface's own revision when last read. */
    private var uiSeen = 0UL

    /** The file the document was last saved to or opened from, and what a save dialog is for. */
    var pendingSave: FileKind? = null

    /** The document the last save asked for is of (null: none was, since the app started). */
    var saving: ULong? = null

    /** Whether an export's place was asked for since the app started. */
    var exporting = false

    /** What an earlier run left unsaved being opened (done: it is open). */
    var left: Job? = null
        private set

    /** Whether the kept settings were read (once a session) and the system's fonts listed. */
    private var started = false

    /**
     * Says what the [device] is, reads the settings kept in [settings] (a folder of the app's own)
     * and keeps them there from now on, opens what an earlier run left unsaved, and lists the system's fonts for the text tool in the
     * background: once a session.
     */
    fun start(device: DeviceFacts, settings: java.io.File) {
        if (started) return
        started = true
        session.setDevice(device)
        session.useSettingsButTools(settings.absolutePath)
        // pictures copied in other apps paste in, and our own copies take the clipboard
        session.setSystemClipboard(true)
        // the brushes brought in and what an earlier run left unsaved are read off the interface's thread:
        // hundreds of them, or a large document, take seconds
        left = viewModelScope.launch(Dispatchers.Default) {
            session.useKeptTools()
            withContext(Dispatchers.Main) { changedIfInterface() }
            session.openLeft()
            withContext(Dispatchers.Main) { changedIfInterface() }
        }
        viewModelScope.launch(Dispatchers.IO) {
            session.useFontFolders(systemFontFolders())
            withContext(Dispatchers.Main) { changedIfInterface() }
        }
    }

    fun changed() {
        uiSeen = session.uiRevision()
        version++
    }

    /** Reads the interface again only when its own state moved (a slider dragged), not with every stroke. */
    fun changedIfInterface() {
        if (session.uiRevision() != uiSeen) changed()
    }

    /**
     * Hands one report's [samples] to the core. While the pointers move, the interface is read again
     * only when its own state moved; once one came down or lifted (not [moving]), when anything it
     * shows may have changed (undo, the thumbnails), not before a stroke's first samples when nothing did.
     */
    fun report(samples: List<PointerSample>, moving: Boolean) = reported(session.pointerReport(samples), moving)

    /** The system called off all that is down. */
    fun calledOff() = reported(session.touchCalledOff(), false)

    private fun reported(after: PointerReport, moving: Boolean) {
        if (if (moving) after.revision != uiSeen else after.read) {
            changed()
        } else if (!moving) {
            presses++
        }
    }

    override fun onCleared() {
        session.detachWindow()
        session.close()
    }
}

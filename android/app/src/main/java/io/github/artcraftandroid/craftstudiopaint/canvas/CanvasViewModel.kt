package io.github.artcraftandroid.craftstudiopaint.canvas

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.artcraftandroid.craftstudiopaint.core.DeviceFacts
import io.github.artcraftandroid.craftstudiopaint.core.FileKind
import io.github.artcraftandroid.craftstudiopaint.core.LayoutKind
import io.github.artcraftandroid.craftstudiopaint.core.Session
import io.github.artcraftandroid.craftstudiopaint.core.systemFontFolders
import kotlinx.coroutines.Dispatchers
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

    /** The interface's own revision when last read. */
    private var uiSeen = 0UL

    /** The file the document was last saved to or opened from, and what a save dialog is for. */
    var pendingSave: FileKind? = null

    /** Whether the kept settings were read (once a session) and the system's fonts listed. */
    private var started = false

    /**
     * Says what the [device] is, reads the settings kept in [settings] (a folder of the app's own)
     * and keeps them there from now on, and lists the system's fonts for the text tool in the
     * background: once a session.
     */
    fun start(device: DeviceFacts, settings: java.io.File) {
        if (started) return
        started = true
        session.setDevice(device)
        session.setSettingsFolder(settings.absolutePath)
        // pictures copied in other apps paste in, and our own copies take the clipboard
        session.setSystemClipboard(true)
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

    override fun onCleared() {
        session.detachWindow()
        session.close()
    }
}

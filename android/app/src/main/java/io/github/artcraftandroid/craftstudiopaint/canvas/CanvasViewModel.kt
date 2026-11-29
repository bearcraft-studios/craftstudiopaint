package io.github.artcraftandroid.craftstudiopaint.canvas

import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import io.github.artcraftandroid.craftstudiopaint.core.FileKind
import io.github.artcraftandroid.craftstudiopaint.core.LayoutKind
import io.github.artcraftandroid.craftstudiopaint.core.Session

/**
 * Keeps the core's session across configuration changes (turning the tablet, a new density), and
 * tells the interface when to read it again.
 */
class CanvasViewModel : ViewModel() {
    /** The document open: a new one in the tablet's workspace, as the app makes it. */
    val session: Session = Session.forApp(LayoutKind.TABLET, false)

    /** Moves on whenever the session may have changed: what the interface shows is read again. */
    var version by mutableIntStateOf(0)
        private set

    /** The interface's own revision when last read. */
    private var uiSeen = 0UL

    /** The file the document was last saved to or opened from, and what a save dialog is for. */
    var projectUri: Uri? = null
    var pendingSave: FileKind? = null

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

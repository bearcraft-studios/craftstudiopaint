package io.github.artcraftandroid.craftstudiopaint.ui

import io.github.artcraftandroid.craftstudiopaint.core.SessionException
import org.junit.Assert.assertEquals
import org.junit.Test

/** What went wrong with a file is told in the core's words alone. */
class ErrorWordsTest {
    @Test
    fun anErrorSaysItsReasonAlone() {
        assertEquals("There is no space left.", SessionException.File("There is no space left.").said)
        assertEquals("no window 3", SessionException.Window("no window 3").said)
    }
}

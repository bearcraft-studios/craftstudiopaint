package io.github.artcraftandroid.craftstudiopaint.ui

import io.github.artcraftandroid.craftstudiopaint.core.Align
import io.github.artcraftandroid.craftstudiopaint.core.Shape
import org.junit.Assert.assertEquals
import org.junit.Test

class TextPlaceTest {
    private fun words(align: Align, scaleX: Float?) = Shape.Text(
        x = 10f, y = 20f, w = 200f, h = 20f, text = "System:", size = 12f, colour = 0xFFFFFFFFu,
        align = align, scaleX = scaleX,
    )

    /** Where a line 100 px wide as laid out (16 tall) begins and ends at 2 px a unit. */
    private fun across(align: Align, scaleX: Float?): Pair<Float, Float> =
        textPlace(words(align, scaleX), 2f, 100f, 16f).across(100f)

    @Test
    fun wordsAsLaidOutKeepTheirWidth() {
        assertEquals(Pair(20f, 120f), across(Align.LEFT, null))
        assertEquals(Pair(170f, 270f), across(Align.CENTRE, null))
        assertEquals(Pair(320f, 420f), across(Align.RIGHT, null))
        // centred up and down in the box
        assertEquals(52f, textPlace(words(Align.LEFT, null), 2f, 100f, 16f).y, 1e-4f)
    }

    @Test
    fun squeezedWordsAreNarrowerAboutTheEdgeTheyAreSetBy() {
        assertEquals(Pair(20f, 70f), across(Align.LEFT, 0.5f))
        assertEquals(Pair(195f, 245f), across(Align.CENTRE, 0.5f))
        assertEquals(Pair(370f, 420f), across(Align.RIGHT, 0.5f))
        assertEquals(0.5f, textPlace(words(Align.LEFT, 0.5f), 2f, 100f, 16f).scaleX)
    }

    @Test
    fun aScaleThatIsNoneIsLeftOut() {
        for (k in listOf(0f, -1f, Float.NaN, Float.POSITIVE_INFINITY)) {
            assertEquals(1f, textPlace(words(Align.LEFT, k), 2f, 100f, 16f).scaleX)
        }
    }
}

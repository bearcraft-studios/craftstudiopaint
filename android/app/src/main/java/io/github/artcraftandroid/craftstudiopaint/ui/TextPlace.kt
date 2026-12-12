package io.github.artcraftandroid.craftstudiopaint.ui

import io.github.artcraftandroid.craftstudiopaint.core.Align
import io.github.artcraftandroid.craftstudiopaint.core.Shape

/**
 * Where a line of words the core asks for is drawn, in pixels: the top left of the line as laid
 * out, and how many times as wide across it is drawn ([scaleX], about [pivotX]: the edge or middle
 * its box sets it by, so a squeezed line keeps that place).
 */
internal data class TextPlace(val x: Float, val y: Float, val pivotX: Float, val scaleX: Float) {
    /** Where a line [tw] pixels wide as laid out begins and ends once drawn. */
    fun across(tw: Float): Pair<Float, Float> =
        Pair(pivotX + (x - pivotX) * scaleX, pivotX + (x + tw - pivotX) * scaleX)
}

/** [TextPlace] for [s] at [d] pixels a unit, its line laid out [tw] by [th] pixels. */
internal fun textPlace(s: Shape.Text, d: Float, tw: Float, th: Float): TextPlace {
    val pivot = when (s.align) {
        Align.LEFT -> s.x * d
        Align.CENTRE -> (s.x + s.w / 2) * d
        Align.RIGHT -> (s.x + s.w) * d
    }
    val x = when (s.align) {
        Align.LEFT -> pivot
        Align.CENTRE -> pivot - tw / 2
        Align.RIGHT -> pivot - tw
    }
    val k = s.scaleX?.takeIf { it.isFinite() && it > 0f } ?: 1f
    return TextPlace(x, (s.y + s.h / 2) * d - th / 2, pivot, k)
}

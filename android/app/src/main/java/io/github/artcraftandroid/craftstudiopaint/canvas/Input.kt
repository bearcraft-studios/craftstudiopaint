package io.github.artcraftandroid.craftstudiopaint.canvas

import android.os.Build
import android.view.KeyEvent
import android.view.MotionEvent
import kotlin.math.PI
import io.github.artcraftandroid.craftstudiopaint.core.Phase
import io.github.artcraftandroid.craftstudiopaint.core.PointerButtons
import io.github.artcraftandroid.craftstudiopaint.core.PointerKind

/**
 * The system's input as the core names it: which kind of pointer a tool type is, which phase an
 * action is, and a key's name. Only translation; what they mean is the core's.
 */
object Input {
    /**
     * Each input device's pointers have numbers of their own, and a touch the system calls off ends all the
     * fingers (its event names one, at the corner) but no pen's stroke. False: pointers go by the system's
     * numbers alone, a pen's and a finger's alike, and only the one named ends, as before 2026-12-23; to go
     * back to should a device lose strokes.
     */
    const val DEVICES_APART = true

    /** The number the core knows pointer [pointer] of input device [device] by. */
    fun id(device: Int, pointer: Int, apart: Boolean = DEVICES_APART): ULong =
        (if (apart) (device.toLong() shl 8) or pointer.toLong() else pointer.toLong()).toULong()

    fun kind(toolType: Int): PointerKind = when (toolType) {
        MotionEvent.TOOL_TYPE_STYLUS, MotionEvent.TOOL_TYPE_ERASER -> PointerKind.PEN
        MotionEvent.TOOL_TYPE_MOUSE -> PointerKind.MOUSE
        else -> PointerKind.TOUCH
    }

    /** The phase of the pointer an action names, or null for an action that isn't a pointer's. */
    fun phase(actionMasked: Int): Phase? = when (actionMasked) {
        MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> Phase.DOWN
        MotionEvent.ACTION_MOVE -> Phase.MOVE
        MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> Phase.UP
        MotionEvent.ACTION_CANCEL -> Phase.CANCEL
        else -> null
    }

    /**
     * The phase of pointer event [e]: a finger the system called off as a palm lifts with a flag of its
     * own (Android 13 on), and is cancelled, not lifted.
     */
    fun phase(e: MotionEvent): Phase? {
        val phase = phase(e.actionMasked)
        val calledOff = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && (e.flags and MotionEvent.FLAG_CANCELED) != 0
        return if (phase == Phase.UP && calledOff) Phase.CANCEL else phase
    }

    /**
     * The way a pen leans as the core takes it, a screen angle (0 to the right, clockwise positive),
     * from its orientation as the system gives it: where its tip points (0 up the screen, clockwise
     * positive), which is the opposite way.
     */
    fun azimuth(orientation: Float): Float = if (orientation.isNaN()) Float.NaN else orientation + (PI / 2).toFloat()

    /**
     * How long ago, in seconds, the system stamped a sample [at], [now] being its clock's time (both
     * milliseconds since the device started): taps and holds are timed by when the fingers moved, not
     * by when the app got round to it.
     */
    fun age(now: Long, at: Long): Double = (now - at).coerceAtLeast(0L) / 1000.0

    /**
     * The buttons held with pointer [i] as the core names them: a mouse's right and middle
     * buttons, a pen's eraser end (its tail switch) and its side buttons. What they do is the
     * core's (its modifier key settings).
     */
    fun buttons(e: MotionEvent, i: Int): PointerButtons {
        val b = e.buttonState
        return PointerButtons(
            right = (b and MotionEvent.BUTTON_SECONDARY) != 0,
            middle = (b and MotionEvent.BUTTON_TERTIARY) != 0,
            tailSwitch = e.getToolType(i) == MotionEvent.TOOL_TYPE_ERASER,
            side1 = (b and MotionEvent.BUTTON_STYLUS_PRIMARY) != 0,
            side2 = (b and MotionEvent.BUTTON_STYLUS_SECONDARY) != 0,
            side3 = false,
        )
    }

    /** A key's name as the core's shortcuts know it, or null. */
    fun keyName(keyCode: Int): String? = when (keyCode) {
        in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z -> ('A' + (keyCode - KeyEvent.KEYCODE_A)).toString()
        in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 -> ('0' + (keyCode - KeyEvent.KEYCODE_0)).toString()
        KeyEvent.KEYCODE_MINUS, KeyEvent.KEYCODE_NUMPAD_SUBTRACT -> "Minus"
        KeyEvent.KEYCODE_PLUS, KeyEvent.KEYCODE_NUMPAD_ADD -> "Plus"
        KeyEvent.KEYCODE_SEMICOLON -> "Semicolon"
        KeyEvent.KEYCODE_LEFT_BRACKET -> "BracketLeft"
        KeyEvent.KEYCODE_RIGHT_BRACKET -> "BracketRight"
        KeyEvent.KEYCODE_AT -> "At"
        KeyEvent.KEYCODE_ESCAPE -> "Escape"
        KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> "Enter"
        KeyEvent.KEYCODE_FORWARD_DEL -> "Delete"
        KeyEvent.KEYCODE_DEL -> "Backspace"
        KeyEvent.KEYCODE_TAB -> "Tab"
        KeyEvent.KEYCODE_EQUALS -> "Plus"
        KeyEvent.KEYCODE_GRAVE -> "Backquote"
        KeyEvent.KEYCODE_COMMA -> "Comma"
        KeyEvent.KEYCODE_PERIOD -> "Period"
        KeyEvent.KEYCODE_SLASH -> "Slash"
        KeyEvent.KEYCODE_BACKSLASH -> "Backslash"
        KeyEvent.KEYCODE_APOSTROPHE -> "Quote"
        KeyEvent.KEYCODE_INSERT -> "Insert"
        KeyEvent.KEYCODE_MOVE_HOME -> "Home"
        KeyEvent.KEYCODE_MOVE_END -> "End"
        KeyEvent.KEYCODE_PAGE_UP -> "PageUp"
        KeyEvent.KEYCODE_PAGE_DOWN -> "PageDown"
        KeyEvent.KEYCODE_DPAD_LEFT -> "ArrowLeft"
        KeyEvent.KEYCODE_DPAD_RIGHT -> "ArrowRight"
        KeyEvent.KEYCODE_DPAD_UP -> "ArrowUp"
        KeyEvent.KEYCODE_DPAD_DOWN -> "ArrowDown"
        in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12 -> "F${keyCode - KeyEvent.KEYCODE_F1 + 1}"
        else -> null
    }
}

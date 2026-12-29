package io.github.artcraftandroid.craftstudiopaint.canvas

import android.view.KeyEvent
import android.view.MotionEvent
import io.github.artcraftandroid.craftstudiopaint.core.Phase
import io.github.artcraftandroid.craftstudiopaint.core.PointerKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class InputTest {
    @Test
    fun toolTypesAreThePointersKinds() {
        assertEquals(PointerKind.PEN, Input.kind(MotionEvent.TOOL_TYPE_STYLUS))
        assertEquals(PointerKind.PEN, Input.kind(MotionEvent.TOOL_TYPE_ERASER))
        assertEquals(PointerKind.MOUSE, Input.kind(MotionEvent.TOOL_TYPE_MOUSE))
        assertEquals(PointerKind.TOUCH, Input.kind(MotionEvent.TOOL_TYPE_FINGER))
        assertEquals(PointerKind.TOUCH, Input.kind(MotionEvent.TOOL_TYPE_UNKNOWN))
    }

    @Test
    fun aPensOrientationIsAScreenAngle() {
        // its tip pointing up the screen: it leans down; pointing left: it leans right
        assertEquals((Math.PI / 2).toFloat(), Input.azimuth(0f), 1e-6f)
        assertEquals(0f, Input.azimuth((-Math.PI / 2).toFloat()), 1e-6f)
        assert(Input.azimuth(Float.NaN).isNaN())
    }

    @Test
    fun aPenAndAPalmTheSystemNumbersAlikeAreTwoPointers() {
        // (each device counts its pointers from 0)
        val pen = Input.id(5, 0, true)
        val hand = (0..9).map { Input.id(3, it, true) }
        assertEquals(11, (hand + pen).toSet().size)
        // a device the system made up (-1) and the one it names for a touch it calls off (0)
        assertEquals(4, setOf(pen, hand[0], Input.id(-1, 0, true), Input.id(0, 0, true)).size)
        // as it was
        assertEquals(Input.id(3, 1, false), Input.id(5, 1, false))
        assertEquals(1uL, Input.id(5, 1, false))
    }

    @Test
    fun aSampleIsAsOldAsTheSystemStampedIt() {
        // an app busy for 600 ms takes in a finger that moved 570 ms ago
        assertEquals(0.57, Input.age(10_600L, 10_030L), 1e-9)
        assertEquals(0.0, Input.age(10_600L, 10_600L), 0.0)
        // never from the future
        assertEquals(0.0, Input.age(10_600L, 10_601L), 0.0)
    }

    @Test
    fun actionsAreThePointersPhases() {
        assertEquals(Phase.DOWN, Input.phase(MotionEvent.ACTION_DOWN))
        assertEquals(Phase.DOWN, Input.phase(MotionEvent.ACTION_POINTER_DOWN))
        assertEquals(Phase.MOVE, Input.phase(MotionEvent.ACTION_MOVE))
        assertEquals(Phase.UP, Input.phase(MotionEvent.ACTION_UP))
        assertEquals(Phase.UP, Input.phase(MotionEvent.ACTION_POINTER_UP))
        assertEquals(Phase.CANCEL, Input.phase(MotionEvent.ACTION_CANCEL))
        assertNull(Input.phase(MotionEvent.ACTION_HOVER_MOVE))
    }

    @Test
    fun keysAreNamedAsTheCoreNamesThem() {
        assertEquals("A", Input.keyName(KeyEvent.KEYCODE_A))
        assertEquals("Z", Input.keyName(KeyEvent.KEYCODE_Z))
        assertEquals("0", Input.keyName(KeyEvent.KEYCODE_0))
        assertEquals("9", Input.keyName(KeyEvent.KEYCODE_9))
        assertEquals("Minus", Input.keyName(KeyEvent.KEYCODE_MINUS))
        assertEquals("Plus", Input.keyName(KeyEvent.KEYCODE_NUMPAD_ADD))
        assertEquals("Semicolon", Input.keyName(KeyEvent.KEYCODE_SEMICOLON))
        assertEquals("At", Input.keyName(KeyEvent.KEYCODE_AT))
        assertEquals("BracketLeft", Input.keyName(KeyEvent.KEYCODE_LEFT_BRACKET))
        assertEquals("BracketRight", Input.keyName(KeyEvent.KEYCODE_RIGHT_BRACKET))
        assertEquals("Escape", Input.keyName(KeyEvent.KEYCODE_ESCAPE))
        assertEquals("Enter", Input.keyName(KeyEvent.KEYCODE_ENTER))
        assertEquals("Delete", Input.keyName(KeyEvent.KEYCODE_FORWARD_DEL))
        assertEquals("Backspace", Input.keyName(KeyEvent.KEYCODE_DEL))
        assertEquals("Tab", Input.keyName(KeyEvent.KEYCODE_TAB))
        assertEquals("Plus", Input.keyName(KeyEvent.KEYCODE_EQUALS))
        assertEquals("F1", Input.keyName(KeyEvent.KEYCODE_F1))
        assertEquals("F12", Input.keyName(KeyEvent.KEYCODE_F12))
        assertEquals("Comma", Input.keyName(KeyEvent.KEYCODE_COMMA))
        assertEquals("ArrowDown", Input.keyName(KeyEvent.KEYCODE_DPAD_DOWN))
        assertNull(Input.keyName(KeyEvent.KEYCODE_SPACE))
    }
}

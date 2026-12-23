package io.github.artcraftandroid.craftstudiopaint.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewConfiguration
import io.github.artcraftandroid.craftstudiopaint.core.Phase
import io.github.artcraftandroid.craftstudiopaint.core.PointerKind
import io.github.artcraftandroid.craftstudiopaint.core.PointerSample
import io.github.artcraftandroid.craftstudiopaint.core.SessionException
import io.github.artcraftandroid.craftstudiopaint.core.logProblem

/**
 * The canvas: a surface the core's renderer draws into on its own thread, and the pointers as the
 * system gives them, handed to the core as they come, over the whole window. What they mean (a
 * press on the interface, a stroke, a gesture, a tap to undo) is the core's to decide; so is where
 * the canvas window sits among the palettes.
 */
@SuppressLint("ViewConstructor")
class CanvasSurfaceView(context: Context, private val vm: CanvasViewModel) : SurfaceView(context), SurfaceHolder.Callback {
    private var attached = false

    init {
        holder.addCallback(this)
    }

    override fun surfaceCreated(holder: SurfaceHolder) = Unit

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        val s = vm.session
        val density = resources.displayMetrics.density
        s.setViewport(width.toFloat(), height.toFloat(), density, 0f, 0f, 0f, 0f)
        // what this device and the user's settings call a moved finger and a long press
        s.setTouchLimits(
            ViewConfiguration.get(context).scaledTouchSlop.toFloat(),
            ViewConfiguration.getLongPressTimeout() / 1000.0,
        )
        // the interface is laid out for the window's size
        vm.changed()
        // a stroke from the window's edge is a stroke, not the system's back
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) systemGestureExclusionRects = listOf(Rect(0, 0, width, height))
        if (attached) {
            s.resizeWindow(width.toUInt(), height.toUInt())
            return
        }
        val id = NativeWindows.acquire(holder.surface)
        if (id == 0L) {
            logProblem("showing the canvas", "no native window for the surface")
            return
        }
        try {
            s.attachWindow(id.toULong(), width.toUInt(), height.toUInt())
            attached = true
        } catch (e: SessionException) {
            NativeWindows.release(id)
            logProblem("attaching the canvas's window", "$e")
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        vm.session.detachWindow()
        attached = false
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val phase = Input.phase(e) ?: return false
        val samples = ArrayList<PointerSample>()
        val now = SystemClock.uptimeMillis()
        when (phase) {
            Phase.DOWN -> {
                if (e.actionMasked == MotionEvent.ACTION_DOWN) requestUnbufferedDispatch(e)
                // the buttons held, for the core to say what the press does
                vm.session.setPointerButtons(Input.buttons(e, e.actionIndex))
                samples += sample(e, e.actionIndex, phase, now)
            }
            Phase.MOVE -> for (i in 0 until e.pointerCount) {
                // the samples gathered since the last event first, for smooth strokes
                for (h in 0 until e.historySize) {
                    val kind = Input.kind(e.getToolType(i))
                    val pen = kind == PointerKind.PEN
                    samples += PointerSample(
                        Input.id(e.deviceId, e.getPointerId(i)), Phase.MOVE, kind,
                        e.getHistoricalX(i, h), e.getHistoricalY(i, h), e.getHistoricalPressure(i, h),
                        e.getHistoricalTouchMajor(i, h) / 2f,
                        if (pen) e.getHistoricalAxisValue(MotionEvent.AXIS_TILT, i, h) else Float.NaN,
                        if (pen) Input.azimuth(e.getHistoricalOrientation(i, h)) else Float.NaN,
                        Input.age(now, e.getHistoricalEventTime(h)),
                    )
                }
                samples += sample(e, i, phase, now)
            }
            Phase.UP -> samples += sample(e, e.actionIndex, phase, now)
            // the whole touch, or one finger of it
            Phase.CANCEL -> if (e.actionMasked == MotionEvent.ACTION_POINTER_UP) {
                samples += sample(e, e.actionIndex, phase, now)
            } else if (Input.DEVICES_APART) {
                vm.calledOff()
                return true
            } else {
                for (i in 0 until e.pointerCount) samples += sample(e, i, phase, now)
            }
        }
        // in one call, the whole report at once
        vm.report(samples, phase == Phase.MOVE)
        return true
    }

    /** A mouse's wheel over the canvas (its meaning is the core's). */
    override fun onGenericMotionEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_HOVER_MOVE) {
            vm.session.hover(e.x, e.y)
            vm.changedIfInterface()
            return true
        }
        if (e.actionMasked == MotionEvent.ACTION_HOVER_EXIT) {
            vm.session.hoverGone()
            vm.changedIfInterface()
            return true
        }
        if (e.actionMasked != MotionEvent.ACTION_SCROLL) return super.onGenericMotionEvent(e)
        val notches = e.getAxisValue(MotionEvent.AXIS_VSCROLL)
        vm.session.wheel(e.x, e.y, notches, (e.metaState and KeyEvent.META_SHIFT_ON) != 0)
        vm.changed()
        return true
    }

    private fun sample(e: MotionEvent, i: Int, phase: Phase, now: Long): PointerSample {
        val kind = Input.kind(e.getToolType(i))
        val pen = kind == PointerKind.PEN
        return PointerSample(
            Input.id(e.deviceId, e.getPointerId(i)), phase, kind,
            e.getX(i), e.getY(i), e.getPressure(i), e.getTouchMajor(i) / 2f,
            if (pen) e.getAxisValue(MotionEvent.AXIS_TILT, i) else Float.NaN,
            if (pen) Input.azimuth(e.getOrientation(i)) else Float.NaN,
            Input.age(now, e.eventTime),
        )
    }
}

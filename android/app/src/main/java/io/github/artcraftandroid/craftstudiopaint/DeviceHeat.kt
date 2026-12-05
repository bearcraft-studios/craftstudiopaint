package io.github.artcraftandroid.craftstudiopaint

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build
import android.os.PowerManager
import androidx.core.content.ContextCompat
import io.github.artcraftandroid.craftstudiopaint.core.logPowerSave
import io.github.artcraftandroid.craftstudiopaint.core.logThermal

/**
 * How hot the device runs (Android 10 and later) and the battery saver, told to the core's log at
 * the start and on each change: its slow frames say them (a hot device or the saver slows the
 * app). [start] and [stop] pair up with the activity's life.
 */
class DeviceHeat(context: Context) {
    private val context = context.applicationContext
    private val power = context.getSystemService(PowerManager::class.java)

    /** The thermal listener (an `OnThermalStatusChangedListener`, kept untyped for Android 9). */
    private var thermal: Any? = null
    private var watching = false

    private val saver = object : BroadcastReceiver() {
        override fun onReceive(c: Context, intent: Intent) {
            power?.let { logPowerSave(it.isPowerSaveMode) }
        }
    }

    fun start() {
        val pm = power ?: return
        if (watching) return
        watching = true
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            logThermal(pm.currentThermalStatus)
            val listener = PowerManager.OnThermalStatusChangedListener { logThermal(it) }
            pm.addThermalStatusListener(context.mainExecutor, listener)
            thermal = listener
        }
        logPowerSave(pm.isPowerSaveMode)
        ContextCompat.registerReceiver(
            context,
            saver,
            IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
    }

    fun stop() {
        val pm = power ?: return
        if (!watching) return
        watching = false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            (thermal as? PowerManager.OnThermalStatusChangedListener)?.let { pm.removeThermalStatusListener(it) }
        }
        thermal = null
        context.unregisterReceiver(saver)
    }
}

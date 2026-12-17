package io.github.artcraftandroid.craftstudiopaint

import android.app.Activity
import android.os.Build
import android.util.DisplayMetrics
import io.github.artcraftandroid.craftstudiopaint.core.DeviceFacts

/**
 * What the device is, as the system says it: whether it runs ChromeOS, its whole screen (not the
 * app's window) with the screen's own dots an inch, and its maker's and model's names. The core's
 * rule picks the layout from it.
 */
fun deviceFacts(activity: Activity): DeviceFacts {
    val screen = DisplayMetrics()
    // the newer calls give the window's dots an inch by the density setting, not the screen's own
    @Suppress("DEPRECATION")
    activity.windowManager.defaultDisplay.getRealMetrics(screen)
    val features = activity.packageManager
    return DeviceFacts(
        chromeOs = features.hasSystemFeature("org.chromium.arc") ||
            features.hasSystemFeature("org.chromium.arc.device_management"),
        width = screen.widthPixels.coerceAtLeast(0).toUInt(),
        height = screen.heightPixels.coerceAtLeast(0).toUInt(),
        dpiX = screen.xdpi,
        dpiY = screen.ydpi,
        brand = Build.BRAND.orEmpty(),
        model = Build.MODEL.orEmpty(),
    )
}

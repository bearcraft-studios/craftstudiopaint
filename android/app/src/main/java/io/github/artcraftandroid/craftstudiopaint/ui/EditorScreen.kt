package io.github.artcraftandroid.craftstudiopaint.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasSurfaceView
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasViewModel
import io.github.artcraftandroid.craftstudiopaint.core.chromeLayout

/** An `0xRRGGBB` colour from the core. */
fun rgb(hex: UInt): Color = Color(0xFF000000.toInt() or hex.toInt())

/**
 * The editor: the canvas filling the screen and the bar over its top, both as the core lays them
 * out. A tap on a button runs its command in the core.
 */
@Composable
fun EditorScreen(vm: CanvasViewModel) {
    val layout = remember { chromeLayout() }
    Box(Modifier.fillMaxSize().background(rgb(layout.surround))) {
        AndroidView(
            factory = { context -> CanvasSurfaceView(context, vm) },
            modifier = Modifier.fillMaxSize(),
        )
        // read again whenever the session may have changed
        val version = vm.version
        val bar = remember(version) { vm.session.bar() }
        Box(Modifier.fillMaxWidth().height(bar.height.dp).background(rgb(layout.bar))) {
            for (b in bar.buttons) {
                val colour = if (b.enabled) rgb(layout.text) else rgb(layout.textDisabled)
                Box(
                    Modifier
                        .offset(x = b.x.dp, y = (b.y + 6f).dp)
                        .size(width = (b.width - 4f).dp, height = (b.height - 12f).dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (b.on) rgb(layout.buttonOn) else Color.Transparent)
                        .clickable(enabled = b.enabled) {
                            vm.session.command(b.command)
                            vm.changed()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(b.label, color = colour, fontSize = layout.textSize.sp)
                }
            }
        }
    }
}

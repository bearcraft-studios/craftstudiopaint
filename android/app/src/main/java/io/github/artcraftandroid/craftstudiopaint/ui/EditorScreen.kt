package io.github.artcraftandroid.craftstudiopaint.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasSurfaceView
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasViewModel
import io.github.artcraftandroid.craftstudiopaint.core.ChromeLayout
import io.github.artcraftandroid.craftstudiopaint.core.Control
import io.github.artcraftandroid.craftstudiopaint.core.LayerPanel
import io.github.artcraftandroid.craftstudiopaint.core.PanelItem
import io.github.artcraftandroid.craftstudiopaint.core.PanelLayout
import io.github.artcraftandroid.craftstudiopaint.core.PropertyRow
import io.github.artcraftandroid.craftstudiopaint.core.chromeLayout
import io.github.artcraftandroid.craftstudiopaint.core.panelLayout
import io.github.artcraftandroid.craftstudiopaint.core.sliderPosition
import io.github.artcraftandroid.craftstudiopaint.core.sliderValue

/** An `0xRRGGBB` colour from the core. */
fun rgb(hex: UInt): Color = Color(0xFF000000.toInt() or hex.toInt())

/**
 * The editor: the canvas filling the screen, the bar over its top and the tool panel down its
 * right with the layer panel under it, all as the core lays them out. A tap on a button or a row
 * runs it in the core.
 */
@Composable
fun EditorScreen(vm: CanvasViewModel) {
    val layout = remember { chromeLayout() }
    val panel = remember { panelLayout() }
    Box(Modifier.fillMaxSize().background(rgb(layout.surround))) {
        AndroidView(
            factory = { context -> CanvasSurfaceView(context, vm) },
            modifier = Modifier.fillMaxSize(),
        )
        // read again whenever the session may have changed
        val version = vm.version
        val bar = remember(version) { vm.session.bar() }
        Box(
            Modifier
                .align(Alignment.TopEnd)
                .offset(y = bar.height.dp)
                .width(panel.width.dp)
                .fillMaxHeight()
                .background(rgb(panel.background)),
        ) {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxWidth().weight(panel.toolShare)) { ToolPanel(vm, layout, panel) }
                HorizontalDivider(color = rgb(panel.divider))
                Box(Modifier.fillMaxWidth().weight(1f - panel.toolShare)) { LayerPanelView(vm, layout, panel) }
            }
        }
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

/** The tools, the tool's groups and sub tools, and the sub tool's settings, as the core lists them. */
@Composable
private fun ToolPanel(vm: CanvasViewModel, layout: ChromeLayout, panel: PanelLayout) {
    val version = vm.version
    val list = remember(version) { vm.session.toolPanel() }
    val rows = remember(version) { vm.session.propertyRows() }
    val text = rgb(layout.text)
    LazyColumn(Modifier.fillMaxSize().padding(8.dp)) {
        item {
            Chips(list.tools, panel, text) { i ->
                vm.session.selectTool(i.toUInt())
                vm.changed()
            }
            HorizontalDivider(Modifier.padding(vertical = 4.dp), color = rgb(panel.divider))
            Chips(list.groups, panel, text) { i ->
                vm.session.selectGroup(i.toUInt())
                vm.changed()
            }
        }
        itemsIndexed(list.subTools) { i, s ->
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(panel.rowHeight.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (s.selected) rgb(panel.selected) else Color.Transparent)
                    .clickable {
                        vm.session.selectSubTool(i.toUInt())
                        vm.changed()
                    }
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(s.name, color = text, fontSize = layout.textSize.sp)
            }
        }
        item { HorizontalDivider(Modifier.padding(vertical = 4.dp), color = rgb(panel.divider)) }
        itemsIndexed(rows, key = { _, r -> "$version-${r.item}" }) { _, row ->
            Property(row, text, layout) { v ->
                vm.session.setProperty(row.item, v)
                vm.changed()
            }
        }
        item {
            Text(
                "Reset to default",
                color = text,
                fontSize = layout.textSize.sp,
                modifier = Modifier
                    .padding(vertical = 8.dp)
                    .clickable {
                        vm.session.resetSubTool()
                        vm.changed()
                    },
            )
        }
    }
}

/** The chosen layer's mode and opacity, the layer buttons, and the layers top first. */
@Composable
private fun LayerPanelView(vm: CanvasViewModel, layout: ChromeLayout, panel: PanelLayout) {
    val version = vm.version
    val p: LayerPanel = remember(version) { vm.session.layerPanel() }
    val text = rgb(layout.text)
    LazyColumn(Modifier.fillMaxSize().padding(8.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                var open by remember { mutableStateOf(false) }
                Box {
                    Text(
                        p.modes.getOrElse(p.mode.toInt()) { "" } + "  ▾",
                        color = text,
                        fontSize = layout.textSize.sp,
                        modifier = Modifier.clickable { open = true }.padding(vertical = 6.dp),
                    )
                    DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                        p.modes.forEachIndexed { i, m ->
                            DropdownMenuItem(text = { Text(m) }, onClick = {
                                open = false
                                vm.session.setLayerMode(i.toUInt())
                                vm.changed()
                            })
                        }
                    }
                }
                Spacer(Modifier.width(8.dp))
                var opacity by remember(version) { mutableFloatStateOf(p.opacity) }
                Text("${Math.round(opacity)} %", color = text, fontSize = layout.textSize.sp)
                Slider(
                    value = opacity,
                    valueRange = 0f..100f,
                    onValueChange = {
                        opacity = it
                        vm.session.setLayerOpacity(Math.round(it).toFloat())
                    },
                    onValueChangeFinished = { vm.changed() },
                    modifier = Modifier.weight(1f),
                )
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                for (b in p.buttons) {
                    Box(
                        Modifier
                            .height(panel.rowHeight.dp)
                            .clip(RoundedCornerShape(4.dp))
                            .background(if (b.on) rgb(panel.selected) else Color.Transparent)
                            .clickable(enabled = b.enabled) {
                                vm.session.layerAction(b.action)
                                vm.changed()
                            }
                            .padding(horizontal = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(b.label, color = if (b.enabled) text else rgb(layout.textDisabled), fontSize = 13.sp)
                    }
                }
            }
            // the chosen text layer's text
            p.text?.let { current ->
                var typed by remember(version) { mutableStateOf(current) }
                OutlinedTextField(
                    value = typed,
                    onValueChange = {
                        typed = it
                        vm.session.setLayerText(it)
                        vm.changed()
                    },
                    textStyle = TextStyle(color = text, fontSize = layout.textSize.sp),
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                )
            }
            HorizontalDivider(Modifier.padding(vertical = 4.dp), color = rgb(panel.divider))
        }
        itemsIndexed(p.rows, key = { _, r -> r.id.toString() }) { _, row ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(panel.layerRowHeight.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (row.selected) rgb(panel.selected) else Color.Transparent)
                    .clickable {
                        vm.session.selectLayer(row.id)
                        vm.changed()
                    }
                    .padding(start = (row.depth.toFloat() * panel.layerIndent).dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Checkbox(checked = row.visible, onCheckedChange = {
                    vm.session.setLayerVisible(row.id, it)
                    vm.changed()
                })
                if (row.folder) {
                    Text(
                        if (row.open) "▾" else "▸",
                        color = text,
                        fontSize = layout.textSize.sp,
                        modifier = Modifier.clickable {
                            vm.session.setFolderOpen(row.id, !row.open)
                            vm.changed()
                        }.padding(horizontal = 6.dp),
                    )
                }
                Column {
                    val top = if (row.flags.isEmpty()) row.summary else "${row.summary}  ${row.flags}"
                    Text(top, color = text, fontSize = 11.sp)
                    Text(row.name, color = text, fontSize = layout.textSize.sp)
                }
            }
        }
    }
}

@Composable
private fun Chips(items: List<PanelItem>, panel: PanelLayout, text: Color, pick: (Int) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        items.forEachIndexed { i, item ->
            Box(
                Modifier
                    .height(panel.rowHeight.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (item.selected) rgb(panel.selected) else Color.Transparent)
                    .clickable { pick(i) }
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(item.name, color = text, fontSize = 13.sp)
            }
        }
    }
}

/** One row of the sub tool's settings: its label and its control. */
@Composable
private fun Property(row: PropertyRow, text: Color, layout: ChromeLayout, set: (Float) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        when (val c = row.control) {
            is Control.Slider -> {
                var position by remember { mutableFloatStateOf(sliderPosition(c.min, c.max, c.log, c.value)) }
                val shown = sliderValue(c.min, c.max, c.step, c.log, position)
                Text("${row.label}  ${format(shown)}${c.unit}", color = text, fontSize = layout.textSize.sp)
                Slider(
                    value = position,
                    onValueChange = { position = it },
                    onValueChangeFinished = { set(sliderValue(c.min, c.max, c.step, c.log, position)) },
                )
            }
            is Control.Toggle -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(row.label, color = text, fontSize = layout.textSize.sp, modifier = Modifier.weight(1f))
                Switch(checked = c.on, onCheckedChange = { set(if (it) 1f else 0f) })
            }
            is Control.Choice -> {
                var open by remember { mutableStateOf(false) }
                Text(row.label, color = text, fontSize = layout.textSize.sp)
                Box {
                    Text(
                        c.options.getOrElse(c.selected.toInt()) { "" } + "  ▾",
                        color = text,
                        fontSize = layout.textSize.sp,
                        modifier = Modifier.clickable { open = true }.padding(vertical = 6.dp),
                    )
                    DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                        c.options.forEachIndexed { i, o ->
                            DropdownMenuItem(text = { Text(o) }, onClick = {
                                open = false
                                set(i.toFloat())
                            })
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(2.dp))
    }
}

/** A slider's number as shown: whole numbers without a fraction. */
private fun format(v: Float): String = if (v == Math.round(v).toFloat()) Math.round(v).toString() else "%.1f".format(v)

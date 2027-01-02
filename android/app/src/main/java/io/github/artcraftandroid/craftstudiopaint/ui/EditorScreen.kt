package io.github.artcraftandroid.craftstudiopaint.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import io.github.artcraftandroid.craftstudiopaint.LogShare
import io.github.artcraftandroid.craftstudiopaint.systemBars
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.core.net.toUri
import androidx.lifecycle.viewModelScope
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasSurfaceView
import io.github.artcraftandroid.craftstudiopaint.canvas.CanvasViewModel
import io.github.artcraftandroid.craftstudiopaint.canvas.VideoWriter
import io.github.artcraftandroid.craftstudiopaint.core.FileCheck
import io.github.artcraftandroid.craftstudiopaint.core.FileKind
import io.github.artcraftandroid.craftstudiopaint.core.Icon
import io.github.artcraftandroid.craftstudiopaint.core.SessionException
import io.github.artcraftandroid.craftstudiopaint.core.Shape
import io.github.artcraftandroid.craftstudiopaint.core.TextField
import io.github.artcraftandroid.craftstudiopaint.core.UiFrame
import io.github.artcraftandroid.craftstudiopaint.core.UiRequest
import io.github.artcraftandroid.craftstudiopaint.core.iconMaskPlaced
import io.github.artcraftandroid.craftstudiopaint.core.statusBarColour
import io.github.artcraftandroid.craftstudiopaint.core.textsKept
import io.github.artcraftandroid.craftstudiopaint.core.keepSave
import io.github.artcraftandroid.craftstudiopaint.core.logProblem
import io.github.artcraftandroid.craftstudiopaint.core.keptSaveContinues
import io.github.artcraftandroid.craftstudiopaint.core.keptSavePath
import io.github.artcraftandroid.craftstudiopaint.core.keptSaves
import io.github.artcraftandroid.craftstudiopaint.core.saveDone
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** An `0xAARRGGBB` colour from the core. */
fun argb(c: UInt): Color = Color(c.toInt())

/** An icon's picture: its square in eighths of a pixel, the drawing's shift in from the picture's top left. */
private data class GlyphKey(val icon: Icon, val size8: Int, val fx: Int, val fy: Int)

/** The pictures the core made, sent to the GPU once a version. */
private class Pictures {
    val icons = HashMap<GlyphKey, ImageBitmap>()
    val images = HashMap<ULong, Pair<ULong, ImageBitmap>>()
}

/**
 * The editor: the canvas's surface filling the screen and, over it, the whole interface as the
 * core lays it out (`Session.uiFrame`): this only paints its shapes. The pointers go to the
 * surface, which hands them all to the core; a text field the core asks for is the system's own,
 * and so are the file pickers.
 */
@Composable
fun EditorScreen(vm: CanvasViewModel) {
    val context = LocalContext.current
    val version = vm.version
    val frame = remember(version) { vm.session.uiFrame() }
    val measurer = rememberTextMeasurer(cacheSize = remember { textsKept().toInt() })
    val pictures = remember { Pictures() }
    val inter = remember {
        FontFamily(androidx.compose.ui.text.font.Typeface(android.graphics.Typeface.createFromAsset(context.assets, "Inter-Regular.ttf")))
    }
    // back ends the typing or closes what is open, as Escape does; with nothing open the app goes to
    // the background as it stands (finished, it would lose the undo steps)
    BackHandler {
        when {
            vm.session.typing() -> vm.session.fieldDone(true)
            vm.session.key("Escape", false, false, false) -> Unit
            else -> (context as? android.app.Activity)?.moveTaskToBack(true)
        }
        vm.changed()
    }
    // saves an earlier run left cut short are finished first (in the model's scope: a turned
    // screen doesn't stop them half way)
    LaunchedEffect(Unit) {
        val app = context.applicationContext
        inTurn(vm) { finishKeptSaves(app, vm) }
    }

    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) openInTurn(context, vm, uri)
    }
    val openPicture = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.viewModelScope.launch { addPicture(context, vm, uri) }
    }
    val importSubTool = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) inTurn(vm) { importToolFiles(context, vm, uris) }
    }
    val importPages = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) inTurn(vm) { importPages(context, vm, uris) }
    }
    val importColourSet = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.viewModelScope.launch { importColourSet(context, vm, uri) }
    }
    val exportColourSet = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportColourSet(context, vm, uri) }
    }
    val importWorkspace = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.viewModelScope.launch { importWorkspace(context, vm, uri) }
    }
    val exportWorkspace = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportWorkspace(context, vm, uri) }
    }
    val importAutoActions = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.viewModelScope.launch { importAutoActions(context, vm, uri) }
    }
    val exportAutoActions = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportAutoActions(context, vm, uri) }
    }
    val exportSubTool = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportSubTool(context, vm, uri) }
    }
    val exportToolGroup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportToolGroup(context, vm, uri) }
    }
    val exportTimelapse = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("video/mp4")) { uri ->
        // (not in turn with the files: they may be saved and opened while the video is made)
        if (uri != null) vm.viewModelScope.launch { exportTimelapse(context.applicationContext, vm, uri) }
    }
    var exportKind by remember { mutableStateOf(FileKind.PNG) }
    val chooseExport = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        when {
            uri == null -> Unit
            vm.exporting -> {
                vm.session.exportChosen(displayName(context, uri), uri.toString(), exportKind)
                vm.changed()
            }
            // the system stopped the app while the place was picked: what is open now may be another canvas
            else -> inTurn(vm) {
                val name = displayName(context, uri)
                removeEmpty(context, uri)
                vm.session.tell("$name wasn't exported: the system stopped the app while its place was picked. Export it again.")
                vm.changed()
            }
        }
    }
    val exportSubTools = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) vm.viewModelScope.launch { exportSubTools(context, vm, uri) }
    }
    val chooseFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            // kept writable after a restart (a work's pages are saved into it later)
            runCatching {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            vm.session.folderChosen(uri.toString(), uri.lastPathSegment ?: uri.toString())
        } else {
            // what waited on it stays undone
            vm.session.saveCancelled()
        }
        vm.changed()
    }
    val saveProject = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) {
            save(context, vm, uri, FileKind.PROJECT)
        } else {
            // what waited on this save (the prompt's) stays undone
            vm.session.saveCancelled()
            vm.changed()
        }
    }
    val savePng = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/png")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.PNG)
    }
    val savePsd = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/vnd.adobe.photoshop")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.PSD)
    }
    val saveJpeg = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/jpeg")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.JPEG)
    }
    val saveBmp = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/bmp")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.BMP)
    }
    val saveTiff = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/tiff")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.TIFF)
    }
    val saveTga = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("image/x-tga")) { uri ->
        if (uri != null) save(context, vm, uri, FileKind.TGA)
    }
    val saveClip = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) {
            save(context, vm, uri, FileKind.CLIP)
        } else {
            // what waited on this save (the prompt's) stays undone
            vm.session.saveCancelled()
            vm.changed()
        }
    }
    // what the core asked for: a file to open, a file to write
    LaunchedEffect(version) {
        for (r in vm.session.takeRequests()) {
            when (r) {
                is UiRequest.Open -> open.launch(arrayOf("*/*"))
                // (brushes too, which the system knows no type for: grey there, they seemed not to come in at all)
                is UiRequest.OpenPicture -> openPicture.launch(
                    arrayOf(
                        "image/png", "image/jpeg", "image/bmp", "image/x-tga", "image/tiff", "image/webp",
                        "application/octet-stream", "application/zip",
                    ),
                )
                // Color Match's sources also take .clip, PSD and PSB documents (flattened in core)
                is UiRequest.OpenMatchPicture -> openPicture.launch(
                    arrayOf(
                        "image/png", "image/jpeg", "image/bmp", "image/x-tga", "image/tiff", "image/webp",
                        "image/vnd.adobe.photoshop", "application/octet-stream",
                    ),
                )
                is UiRequest.PlaceUnused -> inTurn(vm) { removeEmpty(context, r.location.toUri()) }
                is UiRequest.OpenLocation -> openInTurn(context, vm, r.location.toUri())
                is UiRequest.ImportSubTool -> importSubTool.launch(arrayOf("*/*"))
                is UiRequest.ImportColourSet -> importColourSet.launch(arrayOf("*/*"))
                is UiRequest.ImportPages -> importPages.launch(arrayOf("*/*"))
                is UiRequest.ExportColourSet -> exportColourSet.launch(r.name)
                is UiRequest.ImportWorkspace -> importWorkspace.launch(arrayOf("*/*"))
                is UiRequest.ExportWorkspace -> exportWorkspace.launch(r.name)
                is UiRequest.ImportAutoActions -> importAutoActions.launch(arrayOf("*/*"))
                is UiRequest.ExportAutoActions -> exportAutoActions.launch(r.name)
                is UiRequest.ExportSubTool -> exportSubTool.launch(r.name)
                is UiRequest.ExportToolGroup -> exportToolGroup.launch(r.name)
                is UiRequest.ExportSubTools -> exportSubTools.launch(null)
                is UiRequest.ExportTimelapse -> exportTimelapse.launch(r.name)
                is UiRequest.ChooseFolder -> chooseFolder.launch(null)
                is UiRequest.SaveInFolder -> inTurn(vm) { saveInFolder(context, vm, r.folder.toUri(), r.name, r.kind) }
                is UiRequest.WriteInFolder -> inTurn(vm) { writeInFolder(context, vm, r.folder.toUri(), r.name) }
                is UiRequest.RemoveInFolder -> inTurn(vm) { removeInFolder(context, r.folder.toUri(), r.name) }
                is UiRequest.ReadPage -> inTurn(vm) {
                    withContext(Dispatchers.Default) { vm.session.readPage(r.work, r.file, r.newTab) }
                    vm.changed()
                }
                is UiRequest.ReadInFolder -> inTurn(vm) { readInFolder(context, vm, r.folder.toUri(), r.name) }
                is UiRequest.ChooseExport -> {
                    exportKind = r.kind
                    vm.exporting = true
                    chooseExport.launch(r.name)
                }
                is UiRequest.PasteClipboard -> inTurn(vm) { pasteClipboard(context, vm, r.newDocument, r.shown) }
                is UiRequest.ClaimClipboard -> {
                    // our own copy is what pastes now: the system's clipboard lets go of a picture
                    runCatching { context.getSystemService(ClipboardManager::class.java)?.clearPrimaryClip() }
                }
                is UiRequest.CopyPicture -> inTurn(vm) { copyPicture(context, vm) }
                is UiRequest.Save -> {
                    vm.saving = vm.session.askedDocument()
                    val known = r.location
                    if (!r.ask && known != null) {
                        save(context, vm, known.toUri(), r.kind, true)
                    } else {
                        when (r.kind) {
                            FileKind.PROJECT -> saveProject.launch(r.name)
                            FileKind.PNG -> savePng.launch(r.name)
                            FileKind.PSD -> savePsd.launch(r.name)
                            FileKind.JPEG -> saveJpeg.launch(r.name)
                            FileKind.BMP -> saveBmp.launch(r.name)
                            FileKind.TIFF -> saveTiff.launch(r.name)
                            FileKind.TGA -> saveTga.launch(r.name)
                            FileKind.CLIP -> saveClip.launch(r.name)
                            FileKind.WEBP, FileKind.PSB, FileKind.PDF, FileKind.GIF, FileKind.APNG, FileKind.AVI,
                            FileKind.WEBP_ANIM -> {
                                exportKind = r.kind
                                vm.exporting = true
                                chooseExport.launch(r.name)
                            }
                        }
                    }
                }
                // (asked only where the app says the system has them, the iPad's: Session.setSystemPictures)
                is UiRequest.PickPhoto, is UiRequest.TakePhoto, is UiRequest.SavePhoto, is UiRequest.SharePicture -> Unit
                // the desktop's own title bar asks these; the system draws ours
                is UiRequest.Window -> Unit
                is UiRequest.Quit -> Unit
                is UiRequest.ShareLog -> LogShare.share(context) { said ->
                    vm.session.tell(said)
                    vm.changed()
                }
            }
        }
    }

    // what shows may change on its own (a tip coming up)
    LaunchedEffect(version) { readWhenDue(vm) }
    // a press or lift that left the interface as it was may still start or end such a wait (a finger
    // held still becoming a long press); asked outside the composition, so nothing is painted for it
    LaunchedEffect(Unit) { snapshotFlow { vm.presses }.collectLatest { readWhenDue(vm) } }

    // the navigation bar shows under the phone layout, hidden under the others
    LaunchedEffect(frame.navigationBar) {
        (context as? android.app.Activity)?.let { systemBars(it, frame.navigationBar) }
    }

    // how much of the window the system's keyboard covers (the window isn't resized for it), less the
    // navigation bar the app is laid out over already: a typed text's launcher keeps clear of it
    val ime = WindowInsets.ime
    val bars = WindowInsets.navigationBars
    val density = androidx.compose.ui.platform.LocalDensity.current
    LaunchedEffect(ime, bars, density) {
        snapshotFlow { (ime.getBottom(density) - bars.getBottom(density)).coerceAtLeast(0) }.collect {
            vm.session.setKeyboard(it.toFloat())
            vm.changedIfInterface()
        }
    }

    // the system's status bar stays over the app, on the core's grey; the app is laid out under it
    // and over the navigation bar while that shows
    Box(Modifier.fillMaxSize().background(argb(0xFF000000u or statusBarColour()))) {
        // the navigation bar's place black (measured in both interfaces), the keyboard's too
        if (frame.navigationBar) {
            Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars).background(Color.Black))
        }
        Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars.union(WindowInsets.navigationBars))) {
            AndroidView(
                factory = { c -> CanvasSurfaceView(c, vm).also { v -> v.setOnDragListener { _, e -> dropped(c, vm, e) } } },
                modifier = Modifier.fillMaxSize(),
            )
            val from = frame.borderFrom.toInt()
            val to = frame.borderTo.toInt()
            if (from == to) {
                Canvas(Modifier.fillMaxSize()) { paint(frame, frame.shapes, 0, vm, measurer, pictures, inter) }
            } else {
                // the selection's border marches on by itself: a layer of its own between what is painted
                // under it and over it, which stay as they are
                var border by remember(frame) { mutableStateOf(frame.shapes.subList(from, to)) }
                LaunchedEffect(frame) {
                    while (true) {
                        val now = vm.session.uiBorder() ?: break
                        border = now.shapes
                        delay((now.after * 1000.0).toLong().coerceAtLeast(10L))
                    }
                }
                val layer = Modifier.fillMaxSize().graphicsLayer()
                val clip = remember(frame) { clipAt(frame, from) }
                val under = remember(frame) { frame.shapes.subList(0, from) }
                val over = remember(frame) { clip + frame.shapes.subList(to, frame.shapes.size) }
                Canvas(layer) { paint(frame, under, 0, vm, measurer, pictures, inter) }
                // (its own places say nothing: no menu or palette coming up is among it)
                Canvas(layer) { paint(frame, clip + border, -1, vm, measurer, pictures, inter) }
                Canvas(layer) { paint(frame, over, to - clip.size, vm, measurer, pictures, inter) }
            }
            frame.field?.let { Field(it, vm, inter) }
        }
    }
}

/** Waits until the interface changes on its own, if it will, and reads it then. */
private suspend fun readWhenDue(vm: CanvasViewModel) {
    val wake = vm.session.uiWakeAfter()
    if (wake < 0.0) return
    delay((wake * 1000.0).toLong().coerceAtLeast(10L))
    vm.changedIfInterface()
}

/** The clip in force before the frame's shape [at], if any. */
private fun clipAt(frame: UiFrame, at: Int): List<Shape> =
    listOfNotNull(frame.shapes.subList(0, at).lastOrNull { it is Shape.Clip || it is Shape.Unclip } as? Shape.Clip)

/**
 * Paints [shapes] in order: the frame's, or a part of them whose first is the frame's shape [first] (negative:
 * none of its places).
 */
private fun DrawScope.paint(frame: UiFrame, shapes: List<Shape>, first: Int, vm: CanvasViewModel, measurer: TextMeasurer, pictures: Pictures, inter: FontFamily) {
    val d = density
    var clipped = false
    // a palette or a menu coming up: its shapes painted as one picture at the strength the core names
    val fading = frame.fadeFrom < frame.fadeTo && frame.fade < 1f
    var layered = false
    for ((k, s) in shapes.withIndex()) {
        val i = if (first < 0) -1 else first + k
        if (fading && (i == frame.fadeFrom.toInt() || (layered && i == frame.fadeTo.toInt()))) {
            if (clipped) drawContext.canvas.restore()
            clipped = false
            if (i == frame.fadeFrom.toInt()) {
                drawContext.canvas.saveLayer(Rect(Offset.Zero, size), Paint().apply { alpha = frame.fade })
                layered = true
            } else {
                drawContext.canvas.restore()
                layered = false
            }
        }
        when (s) {
            is Shape.Rect -> drawRoundRect(
                argb(s.colour), Offset(s.x * d, s.y * d), Size(s.w * d, s.h * d), CornerRadius(s.radius * d),
            )
            is Shape.Outline -> {
                val w = s.width * d
                drawRoundRect(
                    argb(s.colour), Offset(s.x * d + w / 2, s.y * d + w / 2), Size(s.w * d - w, s.h * d - w),
                    CornerRadius(s.radius * d), style = Stroke(w),
                )
            }
            is Shape.Line -> drawLine(argb(s.colour), Offset(s.x0 * d, s.y0 * d), Offset(s.x1 * d, s.y1 * d), s.width * d)
            is Shape.Disc -> drawCircle(argb(s.colour), s.r * d, Offset(s.x * d, s.y * d))
            is Shape.Ring -> drawCircle(argb(s.colour), s.r * d, Offset(s.x * d, s.y * d), style = Stroke(s.width * d))
            is Shape.Text -> {
                val style = TextStyle(color = argb(s.colour), fontSize = s.size.dp.toSp(), fontFamily = inter)
                val layout: TextLayoutResult = measurer.measure(s.text, style, overflow = TextOverflow.Clip, softWrap = false, maxLines = 1)
                val p = textPlace(s, d, layout.size.width.toFloat(), layout.size.height.toFloat())
                clipRect(s.x * d - d, s.y * d - d, (s.x + s.w) * d + d, (s.y + s.h) * d + d) {
                    if (p.scaleX == 1f) {
                        drawText(layout, topLeft = Offset(p.x, p.y))
                    } else {
                        // squeezed sideways (the core fits it into its room), its height kept
                        scale(p.scaleX, 1f, pivot = Offset(p.pivotX, 0f)) { drawText(layout, topLeft = Offset(p.x, p.y)) }
                    }
                }
            }
            is Shape.TextUp -> {
                val style = TextStyle(color = argb(s.colour), fontSize = s.size.dp.toSp(), fontFamily = inter)
                val layout: TextLayoutResult = measurer.measure(s.text, style, overflow = TextOverflow.Clip, softWrap = false, maxLines = 1)
                val cx = (s.x + s.w / 2) * d
                val cy = (s.y + s.h / 2) * d
                clipRect(s.x * d - d, s.y * d - d, (s.x + s.w) * d + d, (s.y + s.h) * d + d) {
                    rotate(-90f, pivot = Offset(cx, cy)) {
                        drawText(layout, topLeft = Offset(cx - layout.size.width / 2f, cy - layout.size.height / 2f))
                    }
                }
            }
            is Shape.Glyph -> {
                // the picture on the whole pixel at or before the square's top left, the drawing
                // shifted inside it by the rest, so it lands where the core puts it
                val gx = s.x * d
                val gy = s.y * d
                val left = kotlin.math.floor(gx).toInt()
                val top = kotlin.math.floor(gy).toInt()
                val key = GlyphKey(
                    s.icon, kotlin.math.round(s.w * d * 8f).toInt().coerceIn(8, 512 * 8),
                    kotlin.math.round((gx - left) * 8f).toInt(), kotlin.math.round((gy - top) * 8f).toInt(),
                )
                val bitmap = pictures.icons.getOrPut(key) { iconBitmap(key) }
                val size = IntSize(bitmap.width, bitmap.height)
                drawImage(
                    bitmap, IntOffset.Zero, size, IntOffset(left, top), size,
                    colorFilter = ColorFilter.tint(argb(s.colour), BlendMode.SrcIn), filterQuality = FilterQuality.Medium,
                )
            }
            is Shape.Image -> {
                val have = pictures.images[s.id]
                if (have == null || have.first != s.version) {
                    vm.session.uiImage(s.id)?.let { img ->
                        val pixels = IntArray((img.width * img.height).toInt())
                        val b = img.rgba
                        for (i in pixels.indices) {
                            val k = i * 4
                            pixels[i] = ((b[k + 3].toInt() and 0xFF) shl 24) or ((b[k].toInt() and 0xFF) shl 16) or
                                ((b[k + 1].toInt() and 0xFF) shl 8) or (b[k + 2].toInt() and 0xFF)
                        }
                        val bm = Bitmap.createBitmap(pixels, img.width.toInt(), img.height.toInt(), Bitmap.Config.ARGB_8888)
                        pictures.images[s.id] = img.version to bm.asImageBitmap()
                    }
                }
                pictures.images[s.id]?.second?.let { bm ->
                    // to the nearest pixel: a picture set on whole pixels (a layer's thumbnail in its
                    // rim) mustn't fall a pixel short of its place by the units' rounding
                    drawImage(
                        bm, IntOffset.Zero, IntSize(bm.width, bm.height),
                        IntOffset(kotlin.math.round(s.x * d).toInt(), kotlin.math.round(s.y * d).toInt()),
                        IntSize(kotlin.math.round(s.w * d).toInt().coerceAtLeast(1), kotlin.math.round(s.h * d).toInt().coerceAtLeast(1)),
                        filterQuality = FilterQuality.Medium,
                    )
                }
            }
            is Shape.Checker -> {
                drawRect(argb(s.a), Offset(s.x * d, s.y * d), Size(s.w * d, s.h * d))
                val cell = s.cell.coerceAtLeast(1f)
                val cols = kotlin.math.ceil(s.w / cell).toInt().coerceAtMost(400)
                val rows = kotlin.math.ceil(s.h / cell).toInt().coerceAtMost(400)
                clipRect(s.x * d, s.y * d, (s.x + s.w) * d, (s.y + s.h) * d) {
                    for (j in 0 until rows) for (i in 0 until cols) {
                        if ((i + j) % 2 == 1) {
                            drawRect(argb(s.b), Offset((s.x + i * cell) * d, (s.y + j * cell) * d), Size(cell * d, cell * d))
                        }
                    }
                }
            }
            is Shape.Clip -> {
                if (clipped) drawContext.canvas.restore()
                drawContext.canvas.save()
                drawContext.canvas.clipRect(s.x * d, s.y * d, (s.x + s.w) * d, (s.y + s.h) * d)
                clipped = true
            }
            is Shape.Unclip -> if (clipped) {
                drawContext.canvas.restore()
                clipped = false
            }
        }
    }
    if (clipped) drawContext.canvas.restore()
    // (its shapes were the frame's last)
    if (layered) drawContext.canvas.restore()
}

/** An icon's mask as a white picture with its alpha, to tint. */
private fun iconBitmap(k: GlyphKey): ImageBitmap {
    val mask = iconMaskPlaced(k.icon, k.size8.toUInt(), k.fx.toUInt(), k.fy.toUInt())
    val w = mask.width.toInt().coerceAtLeast(1)
    val h = mask.height.toInt().coerceAtLeast(1)
    val pixels = IntArray(w * h) { i -> ((mask.alpha.getOrElse(i) { 0 }.toInt() and 0xFF) shl 24) or 0xFFFFFF }
    return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
}

/** The text field the core asks for, over its box, with the system's keyboard. */
@Composable
private fun Field(f: TextField, vm: CanvasViewModel, inter: FontFamily) {
    // characters counted as the core counts them, as the text's offsets
    val at = { t: String, k: UInt -> runCatching { t.offsetByCodePoints(0, k.toInt().coerceIn(0, t.codePointCount(0, t.length))) }.getOrDefault(t.length) }
    // a one-line field opens with the characters the core selects (a layer's name all selected)
    var value by remember(f.x, f.y) {
        val range = if (f.multiline) TextRange(f.text.length) else TextRange(at(f.text, f.selectFrom), at(f.text, f.selectTo))
        mutableStateOf(TextFieldValue(f.text, range))
    }
    // characters selected on the canvas (a drag over the text): the field selects them too
    var selectVersion by remember { mutableStateOf(f.selectVersion) }
    if (f.selectVersion != selectVersion) {
        selectVersion = f.selectVersion
        // the core's text too (a character typed from the text list)
        val t = f.text
        value = TextFieldValue(t, TextRange(at(t, f.selectFrom), at(t, f.selectTo)))
    }
    val focus = remember { FocusRequester() }
    val done = { commit: Boolean ->
        vm.session.fieldDone(commit)
        vm.changed()
    }
    // a text typed on the canvas shows its selected characters itself (the core draws them):
    // the field's own highlight stays clear
    val selection = if (f.multiline) {
        TextSelectionColors(handleColor = argb(f.caret), backgroundColor = Color.Transparent)
    } else {
        LocalTextSelectionColors.current
    }
    CompositionLocalProvider(LocalTextSelectionColors provides selection) {
        BasicTextField(
            value = value,
            onValueChange = { v ->
                val was = value
                value = v
                if (v.text != was.text) {
                    vm.session.setFieldText(v.text)
                }
                // the characters selected (counted in characters, as the core counts them): a text
                // typed on the canvas styles them
                if (v.selection != was.selection || v.text != was.text) {
                    val n = v.text.length
                    val from = v.text.codePointCount(0, v.selection.min.coerceIn(0, n))
                    val to = v.text.codePointCount(0, v.selection.max.coerceIn(0, n))
                    vm.session.setFieldSelection(from.toUInt(), to.toUInt())
                }
                // a text typed on the canvas grows its box as it goes: the frame is read again
                vm.changedIfInterface()
            },
            // a text typed on the canvas: Enter makes a new line
            singleLine = !f.multiline,
            textStyle = TextStyle(color = argb(f.colour), fontSize = with(androidx.compose.ui.platform.LocalDensity.current) { f.size.dp.toSp() }, fontFamily = inter),
            cursorBrush = SolidColor(argb(f.caret)),
            keyboardOptions = KeyboardOptions(
                keyboardType = if (f.numeric) KeyboardType.Decimal else KeyboardType.Text,
                imeAction = if (f.multiline) ImeAction.Default else ImeAction.Done,
            ),
            keyboardActions = KeyboardActions(onDone = { done(true) }),
            modifier = Modifier
                .offset(f.x.dp, f.y.dp)
                .size(f.w.dp, f.h.dp)
                .focusRequester(focus),
            decorationBox = { inner ->
                // (one line stands level with where its box's words stand when it isn't typed in)
                Box(
                    Modifier.size(f.w.dp, f.h.dp).padding(horizontal = 4.dp, vertical = if (f.multiline) 2.dp else 0.dp),
                    contentAlignment = if (f.multiline) Alignment.TopStart else Alignment.CenterStart,
                ) {
                    Canvas(Modifier.fillMaxSize()) { drawRect(argb(f.background)) }
                    inner()
                }
            },
        )
    }
    LaunchedEffect(f.x, f.y) { focus.requestFocus() }
}

/** A document's display name (its file's). */
private fun displayName(context: Context, uri: Uri): String {
    // (a file renamed, moved or deleted since may not be asked about any more: its address says the rest)
    val told = runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()
    return told ?: uri.lastPathSegment?.substringAfterLast('/') ?: ""
}

/** Opens the file at [uri], in turn. */
private fun openInTurn(context: Context, vm: CanvasViewModel, uri: Uri) {
    fileInTurn(vm, false, uri) { openFile(context, vm, uri) }
}

private suspend fun openFile(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = displayName(context, uri)
    withContext(Dispatchers.IO) { tellTime(context, vm, uri) }
    copiedOrTold(context, vm, uri, name) { path ->
        // kept readable (and writable) for File > Recent and saving back; one another app opened this app with
        // is lent until the app ends: saved back to meanwhile, not in File > Recent
        val lasting = lasts(context, uri)
        withContext(Dispatchers.Default) {
            vm.session.setLent(uri.toString(), !lasting)
            vm.session.openFileFrom(name, uri.toString(), path)
        }
    }
    vm.changed()
}

/**
 * Whether the file at [uri] may be read again after the app ended: the system is asked to keep it so (for
 * writing too, or, where only reading was given, for that).
 */
private fun lasts(context: Context, uri: Uri): Boolean {
    if (uri.scheme != "content") return true
    val read = Intent.FLAG_GRANT_READ_URI_PERMISSION
    for (flags in intArrayOf(read or Intent.FLAG_GRANT_WRITE_URI_PERMISSION, read)) {
        if (runCatching { context.contentResolver.takePersistableUriPermission(uri, flags) }.isSuccess) return true
    }
    return runCatching { context.contentResolver.persistedUriPermissions.any { it.uri == uri && it.isReadPermission } }.getOrDefault(false)
}

/** Removes the file at [uri], just made by the system's window, if nothing was written into it. */
private suspend fun removeEmpty(context: Context, uri: Uri) {
    withContext(Dispatchers.IO) {
        runCatching {
            if (fileNow(context, uri)?.size == 0L) {
                android.provider.DocumentsContract.deleteDocument(context.contentResolver, uri)
            }
        }
    }
}

/** Whether the copies an earlier run left (it was stopped while one was read) are gone. */
private var copiesCleared = false

/**
 * The file at [uri] as a file the core can read itself: copied in pieces into the app's cache, as one of a few
 * hundred MB doesn't fit the app's own memory. [use] gets the copy's path and what it gives is given back
 * (null: the file couldn't be read, [failed] told why, or [room] says there isn't the storage for its copy); the
 * copy goes then.
 * Called one after another ([filing]).
 */
private suspend fun <T : Any> copied(
    context: Context,
    uri: Uri,
    room: (Boolean) -> Unit = {},
    failed: (Throwable) -> Unit = {},
    use: suspend (String) -> T,
): T? {
    val copy = withContext(Dispatchers.IO) {
        val folder = java.io.File(context.cacheDir, "opening")
        if (!copiesCleared) {
            folder.deleteRecursively()
            copiesCleared = true
        }
        folder.mkdirs()
        room((fileNow(context, uri)?.size ?: 0) < folder.usableSpace)
        val file = runCatching { java.io.File.createTempFile("file", null, folder) }.onFailure(failed).getOrNull() ?: return@withContext null
        val whole = runCatching {
            context.contentResolver.openInputStream(uri)?.use { from -> file.outputStream().use { from.copyTo(it, 1 shl 16) } } != null
        }.onFailure(failed).getOrDefault(false)
        if (whole) file else null.also { file.delete() }
    } ?: return null
    return try {
        use(copy.absolutePath)
    } finally {
        withContext(kotlinx.coroutines.NonCancellable + Dispatchers.IO) { copy.delete() }
    }
}

/** [copied], the user told when the file ([name]) couldn't be read. */
private suspend fun copiedOrTold(context: Context, vm: CanvasViewModel, uri: Uri, name: String, use: suspend (String) -> Any) {
    var room = true
    var why: Throwable? = null
    if (copied(context, uri, { room = it }, { why = it }, use) == null) {
        // moved, renamed or deleted since, or no longer this app's to read
        val gone = why is java.io.FileNotFoundException || why is SecurityException
        val reason = if (room) why?.message.orEmpty() else "there isn't enough storage free for it"
        vm.session.openFailed(name, uri.toString(), reason, room && gone)
    }
}

/**
 * Edit > Paste and File > Create New from Clipboard: a picture on the system's clipboard (an image
 * another app copied) goes to the core; with none, Paste takes the app's own copy.
 */
private suspend fun pasteClipboard(context: Context, vm: CanvasViewModel, newDocument: Boolean, shown: Boolean) {
    val clip = runCatching { context.getSystemService(ClipboardManager::class.java)?.primaryClip }.getOrNull()
    val uri = clip?.let { c ->
        (0 until c.itemCount).mapNotNull { c.getItemAt(it).uri }.firstOrNull { u ->
            context.contentResolver.getType(u)?.startsWith("image/") == true
        }
    }
    val bytes = if (uri == null) {
        null
    } else {
        withContext(Dispatchers.IO) {
            runCatching { context.contentResolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull()
        }
    }
    val pasted = bytes != null && vm.session.pastePicture(bytes, newDocument)
    if (!pasted && !newDocument) vm.session.pasteOwn(shown)
    vm.changed()
}

/** The start of the names of the copies' pictures handed to the system's clipboard. */
private const val COPIED_PREFIX = "copied-"

/**
 * Preferences › Performance › Clipboard asks for copied pictures on the system's clipboard: the
 * core's PNG of what was just copied is written into the cache's folder the app's file provider
 * hands out (res/xml/shared_files.xml), the last one's file gone, and put there for other apps to
 * paste. Paste here still takes the app's own copy (the core knows its picture).
 */
private suspend fun copyPicture(context: Context, vm: CanvasViewModel) {
    val uri = withContext(Dispatchers.IO) {
        runCatching {
            val png = vm.session.copiedPicture() ?: return@runCatching null
            val folder = java.io.File(context.cacheDir, LogShare.SHARED_FOLDER).apply { mkdirs() }
            folder.listFiles { f -> f.name.startsWith(COPIED_PREFIX) }?.forEach { it.delete() }
            val file = java.io.File(folder, "$COPIED_PREFIX${System.currentTimeMillis()}.png")
            file.writeBytes(png)
            FileProvider.getUriForFile(context, LogShare.authority(context.packageName), file)
        }.getOrNull()
    }
    val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return
    runCatching {
        if (uri != null) {
            clipboard.setPrimaryClip(ClipData.newUri(context.contentResolver, "image", uri))
        } else {
            clipboard.clearPrimaryClip()
        }
    }
}

/** Why nothing came of a file too large for the app's own memory. */
private const val NO_MEMORY = "there isn't enough memory"

/** The files read and written: one at a time, in the order asked. */
private val filing = Mutex()

/**
 * Does [work] with the user's files after what was asked before it, in the model's scope: a screen
 * drawn anew meanwhile neither stops a write half way nor drops those that follow.
 */
private fun inTurn(vm: CanvasViewModel, work: suspend () -> Unit) {
    vm.viewModelScope.launch {
        filing.withLock {
            try {
                work()
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Throwable) {
                // (a mistake of the app's own, or its memory full: what is open stays, and is told)
                logProblem("a file's reading or writing", "$e")
                vm.session.tell("The file couldn't be read or written: ${if (e is OutOfMemoryError) NO_MEMORY else (e as? SessionException)?.said ?: e.message}")
                vm.changed()
            }
        }
    }
}

/**
 * [inTurn] for the file at [uri] being opened or, [saving], written: the core says so on the canvas until
 * it is done, and a second tap meanwhile does nothing.
 */
private fun fileInTurn(vm: CanvasViewModel, saving: Boolean, uri: Uri, work: suspend () -> Unit) {
    val place = uri.toString()
    if (!vm.session.fileBegins(saving, place)) return
    vm.changed()
    inTurn(vm) {
        try {
            work()
        } finally {
            vm.session.fileEnds(saving, place)
            vm.changed()
        }
    }
}

/** What the system says of a document now: its size and when it last changed, where it tells them. */
private class FileNow(val size: Long?, val time: Long?)

/** [FileNow] of the document at [uri]; null when there is none. */
private fun fileNow(context: Context, uri: Uri): FileNow? = runCatching {
    if (uri.scheme == "file") {
        uri.path?.let { java.io.File(it) }?.takeIf { it.exists() }?.let { FileNow(it.length(), it.lastModified()) }
    } else {
        context.contentResolver.query(uri, null, null, null, null)?.use { c ->
            fun number(column: String): Long? {
                val k = c.getColumnIndex(column)
                return if (k < 0 || c.isNull(k)) null else c.getLong(k)
            }
            if (c.moveToFirst()) {
                FileNow(
                    number(OpenableColumns.SIZE),
                    number(android.provider.DocumentsContract.Document.COLUMN_LAST_MODIFIED)?.takeIf { it > 0 },
                )
            } else {
                null
            }
        }
    }
}.getOrNull()

/** Tells the core when the document it is handed next was last changed. */
private fun tellTime(context: Context, vm: CanvasViewModel, uri: Uri) = vm.session.fileTime(fileNow(context, uri)?.time)

/**
 * Whether another program changed the document at [uri] (the one shown's own, or a work's [name])
 * since it was read or written here: the core asks what to do then, and it isn't written over.
 */
private suspend fun changedOutside(context: Context, vm: CanvasViewModel, uri: Uri, name: String, doc: ULong? = null): Boolean {
    val now = fileNow(context, uri) ?: return false
    val size = now.size?.toULong()
    val check = if (doc == null) {
        vm.session.changedOutside(name, size, now.time)
    } else {
        vm.session.documentChangedOutside(doc, size, now.time)
    }
    return when (check) {
        FileCheck.SAME -> false
        FileCheck.CHANGED -> true
        FileCheck.READ -> copied(context, uri) { path ->
            if (doc == null) vm.session.lookedAtFrom(name, path) else vm.session.documentLookedAtFrom(doc, path)
        } ?: false
    }
}

/** The app's own folder for the whole copies of saves being written (see [writeWhole]). */
private fun keptFolder(context: Context): String = java.io.File(context.filesDir, "saving").absolutePath

/**
 * Writes [bytes] to the document at [uri] ([name]: its file's name; [document]: a file this app
 * opens, not an export); null when written, else why not. Writing a document empties it first, and
 * nothing can be written beside it, so a whole copy is kept in the app's own files until the write
 * is done: one cut short (the app stopped, the storage full) is finished at the next start
 * ([finishKeptSaves]). Throws with the document untouched when the copy can't be kept.
 */
private fun writeWhole(context: Context, uri: Uri, name: String, document: Boolean, bytes: ByteArray): String? =
    writeKept(context, uri, keepSave(keptFolder(context), uri.toString(), name, document, bytes))

/**
 * [writeWhole] of the copy already kept ([kept]: its number): copied over in pieces, so that a very
 * large file needn't fit the app's memory.
 */
private fun writeKept(context: Context, uri: Uri, kept: ULong): String? {
    val folder = keptFolder(context)
    val out = try {
        context.contentResolver.openOutputStream(uri, "wt")
    } catch (e: Exception) {
        // not opened: the document is as it was
        saveDone(folder, kept)
        throw e
    }
    if (out == null) {
        saveDone(folder, kept)
        return "no file"
    }
    out.use { to -> java.io.File(keptSavePath(folder, kept)).inputStream().use { it.copyTo(to, 1 shl 16) } }
    saveDone(folder, kept)
    return null
}

/**
 * The saves an earlier run left cut short (their whole copies still kept): each is written to its
 * document again, unless another program changed that since. One that can't be written is opened from
 * its copy when it is a document, and the user is told either way.
 */
private suspend fun finishKeptSaves(context: Context, vm: CanvasViewModel) {
    val folder = keptFolder(context)
    val kept = withContext(Dispatchers.IO) { keptSaves(folder) }
    for (k in kept) {
        val name = k.name.ifEmpty { "A file" }
        val copy = java.io.File(keptSavePath(folder, k.id))
        if (withContext(Dispatchers.IO) { copy.canRead() }) {
            // changed by another program since: it stays as it is (null: it can't be read, nor written then)
            val changed = copied(context, k.location.toUri()) { now ->
                withContext(Dispatchers.IO) { !keptSaveContinues(folder, k.id, now) }
            } ?: false
            val written = !changed && withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(k.location.toUri(), "wt")
                        ?.use { to -> copy.inputStream().use { it.copyTo(to, 1 shl 16) } } != null
                }.getOrDefault(false)
            }
            // (the core reads the copy from its file: a large one doesn't fit the app's own memory)
            val opened = !written && k.document &&
                withContext(Dispatchers.Default) { vm.session.openKeptAt(k.name, copy.absolutePath) }
            when {
                written -> vm.session.tell("$name wasn't saved whole last time. Its save is finished now.")
                opened && changed -> vm.session.tell(
                    "$name wasn't saved whole last time and was changed by another program since: that file is as it was. " +
                        "What was being saved is open from the copy kept: save it as a file of its own.",
                )
                changed -> vm.session.tell("$name wasn't saved whole last time. It was changed by another program since and is as it was.")
                opened ->
                    vm.session.tell("$name wasn't saved whole last time. It is open from the copy kept: save it again.")
                else -> vm.session.tell("$name wasn't saved whole last time.")
            }
        }
        withContext(Dispatchers.IO) { saveDone(folder, k.id) }
    }
    if (kept.isNotEmpty()) vm.changed()
}

/** The most a colour file may be: what the core takes (COLOUR_FILE_LIMIT). */
private const val COLOUR_FILE_LIMIT = 8L * 1024 * 1024

/** A colour set or swatch file the user picked (the Color Set palette's Import color set). */
private suspend fun importColourSet(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = displayName(context, uri)
    val read = readLimited(context, uri, COLOUR_FILE_LIMIT)
    val bytes = read.bytes
    when {
        bytes != null -> vm.session.importColourSet(name, bytes)
        read.tooLarge -> vm.session.tell("$name is larger than a color set file can be.")
        else -> vm.session.tell("$name couldn't be read.")
    }
    vm.changed()
}

/** What went wrong, in the core's words alone (the exception's own message is "reason=..."). */
internal val SessionException.said: String
    get() = when (this) {
        is SessionException.File -> reason
        is SessionException.Window -> reason
    }

/** The shown colour set written to the file the user picked, of the kind its name says (Export color set). */
private suspend fun exportColourSet(context: Context, vm: CanvasViewModel, uri: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val bytes = vm.session.colourSetFile(displayName(context, uri))
            writeWhole(context, uri, displayName(context, uri), false, bytes)
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("${displayName(context, uri)} couldn't be saved: $error")
    vm.changed()
}

/** The most a workspace file may be: what the core takes (WORKSPACE_FILE_LIMIT). */
private const val WORKSPACE_FILE_LIMIT = 4L * 1024 * 1024

/** A workspace file the user picked (Window, Workspace, Import workspace file). */
private suspend fun importWorkspace(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = displayName(context, uri)
    val read = readLimited(context, uri, WORKSPACE_FILE_LIMIT)
    val bytes = read.bytes
    when {
        bytes != null -> vm.session.importWorkspace(name, bytes)
        read.tooLarge -> vm.session.tell("$name is larger than a workspace file can be.")
        else -> vm.session.tell("$name couldn't be read.")
    }
    vm.changed()
}

/** The workspace as it stands written to the file the user picked (Export workspace file). */
private suspend fun exportWorkspace(context: Context, vm: CanvasViewModel, uri: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val name = displayName(context, uri)
            writeWhole(context, uri, name, false, vm.session.workspaceFile(name))
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("${displayName(context, uri)} couldn't be saved: $error")
    vm.changed()
}

/** The most an auto action set may be: what the core takes (AUTO_ACTION_FILE_LIMIT). */
private const val AUTO_ACTION_FILE_LIMIT = 4L * 1024 * 1024

/** An auto action set's file the user picked (the Auto Action palette's Import set). */
private suspend fun importAutoActions(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = displayName(context, uri)
    val read = readLimited(context, uri, AUTO_ACTION_FILE_LIMIT)
    val bytes = read.bytes
    when {
        bytes != null -> vm.session.importAutoActions(name, bytes)
        read.tooLarge -> vm.session.tell("$name is larger than an auto action set can be.")
        else -> vm.session.tell("$name couldn't be read.")
    }
    vm.changed()
}

/** The auto action set shown written to the file the user picked (Export set). */
private suspend fun exportAutoActions(context: Context, vm: CanvasViewModel, uri: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val name = displayName(context, uri)
            writeWhole(context, uri, name, false, vm.session.autoActionFile(name))
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("${displayName(context, uri)} couldn't be saved: $error")
    vm.changed()
}

/** The most a tool file (or the .zip of them) may be: what the core takes (SUB_TOOL_FILE_LIMIT). */
private const val TOOL_FILE_LIMIT = 256L * 1024 * 1024

/** The most files taken in one go. */
private const val TOOL_FILES_AT_ONCE = 500

/** What was read of a file: its bytes, or why none. */
private class Read(val bytes: ByteArray?, val tooLarge: Boolean)

/** Reads [uri] whole, off the main thread, never more than [limit] bytes (a larger file is not read on). */
private suspend fun readLimited(context: Context, uri: Uri, limit: Long): Read = withContext(Dispatchers.IO) {
    runCatching {
        context.contentResolver.openInputStream(uri)?.use { input ->
            val out = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                if (out.size() + n > limit) return@use Read(null, true)
                out.write(buffer, 0, n)
            }
            Read(out.toByteArray(), false)
        } ?: Read(null, false)
    }.getOrDefault(Read(null, false))
}

/**
 * Sub tool files, tool group files, brush files or .zip archives of them (the picker's several
 * files, or what another app shared or opened with the app): read within bounds, handed to the core
 * together, which tells in one line what came in and where, and which files did not and why.
 */
internal suspend fun importToolFiles(context: Context, vm: CanvasViewModel, uris: List<Uri>) {
    val names = ArrayList<String>()
    val files = ArrayList<ByteArray>()
    val unread = ArrayList<String>()
    var held = 0L
    for (uri in uris.take(TOOL_FILES_AT_ONCE)) {
        val name = displayName(context, uri)
        val read = readLimited(context, uri, TOOL_FILE_LIMIT)
        val bytes = read.bytes
        when {
            bytes == null && read.tooLarge -> unread.add("$name: it is larger than the app takes.")
            bytes == null -> unread.add("$name: it couldn't be read.")
            held + bytes.size > TOOL_FILE_LIMIT -> unread.add("$name: not taken, the files are too large together.")
            else -> {
                held += bytes.size
                names.add(name)
                files.add(bytes)
            }
        }
    }
    if (uris.size > TOOL_FILES_AT_ONCE) unread.add("${uris.size - TOOL_FILES_AT_ONCE} more files: not taken, $TOOL_FILES_AT_ONCE at most at once.")
    // off the interface's thread: a large batch takes seconds (the core holds the session only to place it)
    withContext(Dispatchers.Default) { vm.session.importSubToolFiles(names, files, unread) }
    vm.changed()
}

/** Whether a shared or opened file is one of the tool files or an archive of them, by its name or type. */
private fun isToolFile(context: Context, uri: Uri): Boolean {
    val name = displayName(context, uri).lowercase()
    if (listOf(".sut", ".sutg", ".abr", ".zip").any { name.endsWith(it) }) return true
    val type = context.contentResolver.getType(uri)
    return type == "application/zip" || type == "application/x-zip" || type == "application/x-zip-compressed"
}

/**
 * Files another app shared to the app or opened with it, warm or cold: the tool files and archives
 * together as one import; any other file is opened as a document, one after the other.
 */
internal fun openSharedFiles(context: Context, vm: CanvasViewModel, uris: List<Uri>) {
    if (uris.isEmpty()) return
    val (tools, documents) = uris.partition { isToolFile(context, it) }
    if (tools.isNotEmpty()) inTurn(vm) { importToolFiles(context, vm, tools) }
    for (uri in documents) openInTurn(context, vm, uri)
}

/** Files the user picked made pages of the work shown (Story > Import Page(s)), in their order. */
private suspend fun importPages(context: Context, vm: CanvasViewModel, uris: List<Uri>) {
    for (uri in uris) {
        val name = displayName(context, uri)
        copiedOrTold(context, vm, uri, name) { path ->
            withContext(Dispatchers.Default) { vm.session.importPageFrom(name, path) }
        }
    }
    vm.changed()
}

/** The sub tool in hand written to the file the user picked (Export tool(s)). */
private suspend fun exportSubTool(context: Context, vm: CanvasViewModel, uri: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val bytes = vm.session.subToolFile()
            writeWhole(context, uri, displayName(context, uri), false, bytes)
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("${displayName(context, uri)} couldn't be saved: $error")
    vm.changed()
}

/**
 * Files dragged in from another app (split screen, a desktop window): each dropped one goes to the
 * core, which brings a sub tool file in and opens anything else.
 */
private fun dropped(context: Context, vm: CanvasViewModel, e: android.view.DragEvent): Boolean {
    when (e.action) {
        android.view.DragEvent.ACTION_DRAG_STARTED -> return e.clipDescription != null
        android.view.DragEvent.ACTION_DROP -> {
            val clip = e.clipData ?: return false
            (context as? android.app.Activity)?.requestDragAndDropPermissions(e)
            val uris = (0 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
            inTurn(vm) {
                for (uri in uris) {
                    val name = displayName(context, uri)
                    withContext(Dispatchers.IO) { tellTime(context, vm, uri) }
                    // most dropped files are lent for now only: those aren't in File > Recent, nor saved back to
                    val lasting = runCatching {
                        context.contentResolver.takePersistableUriPermission(
                            uri,
                            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                        )
                    }.isSuccess
                    copiedOrTold(context, vm, uri, name) { path ->
                        withContext(Dispatchers.Default) { vm.session.dropFileFrom(name, if (lasting) uri.toString() else "", path) }
                    }
                }
                vm.changed()
            }
            return uris.isNotEmpty()
        }
    }
    return true
}

/** A picture the user picked, handed to the core as a Color Match source. */
private suspend fun addPicture(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = displayName(context, uri)
    val bytes = withContext(Dispatchers.IO) {
        runCatching { context.contentResolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull()
    }
    if (bytes == null) vm.session.tell("$name couldn't be read.") else vm.session.addPicture(name, bytes)
    vm.changed()
}

/** Writes the document the core asked to have saved last to [uri], in turn. */
private fun save(context: Context, vm: CanvasViewModel, uri: Uri, asked: FileKind, known: Boolean = false) {
    val doc = vm.saving
    fileInTurn(vm, true, uri) { saveFile(context, vm, uri, asked, doc, known) }
}

private suspend fun saveFile(context: Context, vm: CanvasViewModel, uri: Uri, asked: FileKind, asking: ULong?, known: Boolean) {
    val name = displayName(context, uri)
    // the document it was asked for is written, whichever is shown by now. When the system stopped the app
    // while the place was picked, that is the one open again since, once it is; without one what is open
    // now is another
    val doc = asking ?: run {
        vm.left?.join()
        vm.session.resumedSave()
    }
    if (doc == null) {
        removeEmpty(context, uri)
        vm.session.tell("$name wasn't saved: the system stopped the app while its place was picked. Save it again.")
        vm.changed()
        return
    }
    // the document's own file, changed by another program since: the core asks, nothing is written
    val own = known && (asked == FileKind.PROJECT || asked == FileKind.CLIP)
    if (own && withContext(Dispatchers.IO) { changedOutside(context, vm, uri, "", doc) }) {
        vm.changed()
        return
    }
    // the document saved as either of its formats: the name chosen says which; back to its own file it
    // keeps its format, whatever the file is called (the core's rule)
    val kind = io.github.artcraftandroid.craftstudiopaint.core.writtenKind(asked, name, !known)
    // a name typed as a .clip's, which would lose something: the core asks first
    if (!known && kind == FileKind.CLIP && !vm.session.placeChosen(name, uri.toString(), kind)) {
        vm.changed()
        return
    }
    var gone = false
    val error = withContext(Dispatchers.IO) {
        try {
            val kept = vm.session.keepFile(keptFolder(context), uri.toString(), name, kind, doc)
            // kept readable and writable from before the write: a save cut short is finished at
            // the next start, File > Recent and saving back need it after
            runCatching {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            writeKept(context, uri, kept)
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            gone = known && e is java.io.FileNotFoundException
            e.message ?: "no file"
        } catch (e: RuntimeException) {
            // renamed, moved or deleted elsewhere: the leave to write it is gone too
            gone = known
            e.message ?: "no file"
        }
    }
    if (error == null) {
        withContext(Dispatchers.IO) { tellTime(context, vm, uri) }
        vm.session.savedAt(name, uri.toString(), kind)
    } else {
        vm.session.saveFailed(doc, name, uri.toString(), error, gone)
    }
    vm.changed()
}

/** The group in hand written to the tool group file the user picked (Export tool group). */
private suspend fun exportToolGroup(context: Context, vm: CanvasViewModel, uri: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val bytes = vm.session.toolGroupFile()
            writeWhole(context, uri, displayName(context, uri), false, bytes)
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("${displayName(context, uri)} couldn't be saved: $error")
    vm.changed()
}

/**
 * The canvas's timelapse made as a video in the app's own files, then copied to the one the user picked.
 * One that failed or was stopped leaves no empty file there.
 */
private suspend fun exportTimelapse(context: Context, vm: CanvasViewModel, uri: Uri) {
    val name = withContext(Dispatchers.IO) { displayName(context, uri) }
    val film = withContext(Dispatchers.IO) { vm.session.timelapseBegin() }
    vm.changed()
    val error = withContext(Dispatchers.IO) {
        val made = java.io.File(context.cacheDir, "timelapse.mp4")
        try {
            // (the picker makes the file, empty; one that was there before stays when this fails)
            val empty = runCatching {
                context.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize == 0L } ?: false
            }.getOrDefault(false)
            var done = false
            try {
                if (film != null) {
                    VideoWriter.write(film, made)
                    if (!film.stopped()) {
                        val out = context.contentResolver.openOutputStream(uri, "wt") ?: throw java.io.IOException("no file")
                        out.use { to -> made.inputStream().use { it.copyTo(to, 1 shl 16) } }
                        done = true
                    }
                }
            } finally {
                if (!done && empty) {
                    runCatching { android.provider.DocumentsContract.deleteDocument(context.contentResolver, uri) }
                }
            }
            null
        } catch (e: java.io.IOException) {
            e.message ?: "$e"
        } catch (e: RuntimeException) {
            e.message ?: "$e"
        } finally {
            made.delete()
        }
    }
    if (error != null) logProblem("making a timelapse", error)
    if (film != null) vm.session.timelapseEnds(name, error)
    film?.destroy()
    vm.changed()
}

/** Each of the group in hand's sub tools written as a file of its own into the folder the user
 * picked (Export tool group, as separate files). */
/** Writes the export of [kind] into the folder [tree] as [name] (a batch export's file). */
private suspend fun saveInFolder(context: Context, vm: CanvasViewModel, tree: Uri, name: String, kind: FileKind) {
    val error = withContext(Dispatchers.IO) {
        try {
            val folder = android.provider.DocumentsContract.buildDocumentUriUsingTree(
                tree,
                android.provider.DocumentsContract.getTreeDocumentId(tree),
            )
            val file = android.provider.DocumentsContract.createDocument(
                context.contentResolver, folder, "application/octet-stream", name,
            ) ?: return@withContext "no file"
            // (it never passes through the app's own memory, which a large picture doesn't fit)
            val kept = try {
                vm.session.keepExport(keptFolder(context), file.toString(), name, kind)
            } catch (e: Exception) {
                // nothing to write: no empty file stays
                runCatching { android.provider.DocumentsContract.deleteDocument(context.contentResolver, file) }
                throw e
            }
            writeKept(context, file, kept)
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("$name couldn't be saved: $error")
    vm.session.savedInFolder(error == null)
    vm.changed()
}

/**
 * The document named [name] inside the folder [tree] the user picked ([name] may lead with folders
 * of its own: "Comic/page0001.clip"); with [make], the folders and the file made when missing. Null
 * when there is none.
 */
private fun documentIn(context: Context, tree: Uri, name: String, make: Boolean): Uri? {
    val resolver = context.contentResolver
    val parts = name.split('/').filter { it.isNotEmpty() }
    if (parts.isEmpty()) return null
    var parent = android.provider.DocumentsContract.getTreeDocumentId(tree)
    for ((k, part) in parts.withIndex()) {
        val last = k == parts.size - 1
        val children = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, parent)
        var found: String? = null
        resolver.query(
            children,
            arrayOf(
                android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            ),
            null, null, null,
        )?.use { c ->
            while (c.moveToNext()) {
                if (c.getString(1) == part) {
                    found = c.getString(0)
                    break
                }
            }
        }
        val id = found ?: if (!make) {
            return null
        } else {
            val parentUri = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, parent)
            val mime = if (last) "application/octet-stream" else android.provider.DocumentsContract.Document.MIME_TYPE_DIR
            val made = android.provider.DocumentsContract.createDocument(resolver, parentUri, mime, part) ?: return null
            android.provider.DocumentsContract.getDocumentId(made)
        }
        if (last) return android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, id)
        parent = id
    }
    return null
}

/** What a write that waits for the user's answer gives back. */
private const val ASKED = "asked"

/** A work's file the core asked for written into the folder the user picked. */
private suspend fun writeInFolder(context: Context, vm: CanvasViewModel, tree: Uri, name: String) {
    val error = withContext(Dispatchers.IO) {
        try {
            // a work's file changed by another program since: the core asks, nothing is written
            val there = documentIn(context, tree, name, false)
            if (there != null && changedOutside(context, vm, there, name)) return@withContext ASKED
            val file = there ?: documentIn(context, tree, name, true) ?: return@withContext "no file"
            val kept = vm.session.keepFolderFile(keptFolder(context), file.toString(), name.substringAfterLast('/'), name)
            writeKept(context, file, kept).also { if (it == null) tellTime(context, vm, file) }
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != ASKED) {
        if (error != null) vm.session.tell("${name.substringAfterLast('/')} couldn't be saved: $error")
        vm.session.writtenInFolder(name, error == null)
    }
    vm.changed()
}

/** A work's page taken out: its file removed from the work's folder. */
private suspend fun removeInFolder(context: Context, tree: Uri, name: String) {
    withContext(Dispatchers.IO) {
        runCatching {
            documentIn(context, tree, name, false)?.let {
                android.provider.DocumentsContract.deleteDocument(context.contentResolver, it)
            }
        }
    }
}

/** A work's file read from the folder the user picked, handed to the core (null when unread). */
private suspend fun readInFolder(context: Context, vm: CanvasViewModel, tree: Uri, name: String) {
    val uri = withContext(Dispatchers.IO) {
        runCatching { documentIn(context, tree, name, false) }.getOrNull()?.also { tellTime(context, vm, it) }
    }
    val read = uri?.let {
        copied(context, it) { path -> withContext(Dispatchers.Default) { vm.session.readInFolderFrom(name, path) } }
    }
    if (read == null) vm.session.readInFolder(name, null)
    vm.changed()
}

private suspend fun exportSubTools(context: Context, vm: CanvasViewModel, tree: Uri) {
    val error = withContext(Dispatchers.IO) {
        try {
            val folder = android.provider.DocumentsContract.buildDocumentUriUsingTree(
                tree,
                android.provider.DocumentsContract.getTreeDocumentId(tree),
            )
            for (i in 0u until vm.session.groupSubToolCount()) {
                val name = vm.session.groupSubToolName(i)
                val bytes = vm.session.groupSubToolBytes(i)
                val file = android.provider.DocumentsContract.createDocument(
                    context.contentResolver, folder, "application/octet-stream", name,
                ) ?: return@withContext "no file"
                val failed = writeWhole(context, file, name, false, bytes)
                if (failed != null) return@withContext failed
            }
            null
        } catch (e: SessionException) {
            e.said
        } catch (e: java.io.IOException) {
            e.message
        } catch (e: RuntimeException) {
            e.message
        }
    }
    if (error != null) vm.session.tell("The sub tools couldn't be saved: $error")
    vm.changed()
}

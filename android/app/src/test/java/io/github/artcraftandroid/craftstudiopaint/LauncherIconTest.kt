package io.github.artcraftandroid.craftstudiopaint

import java.io.File
import javax.imageio.ImageIO
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.hypot
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/** The launcher icon's layers (tools/icons/app_icon.py makes them): the bear on black, in the safe circle. */
class LauncherIconTest {
    private val res = File("src/main/res")
    private val android = "http://schemas.android.com/apk/res/android"

    private fun xml(path: String): Element =
        DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(File(res, path)).documentElement

    private fun Element.children(): List<Element> =
        (0 until childNodes.length).map { childNodes.item(it) }.filterIsInstance<Element>()

    @Test
    fun theAdaptiveIconIsTheBearOnBlackWithAThemedLayer() {
        val layers = xml("mipmap-anydpi/ic_launcher.xml").children().associate { it.tagName to it.getAttributeNS(android, "drawable") }
        assertEquals(
            mapOf(
                "background" to "@color/ic_launcher_background",
                "foreground" to "@mipmap/ic_launcher_foreground",
                "monochrome" to "@drawable/ic_launcher_monochrome",
            ),
            layers,
        )
        val background = xml("values/themes.xml").children().single { it.getAttribute("name") == "ic_launcher_background" }
        assertEquals("#FF000000", background.textContent.trim())
        // the foreground is a picture now: a vector of the same name would clash with it
        assertFalse(File(res, "drawable/ic_launcher_foreground.xml").exists())
        // the themed layer: the bear's head and face in one colour, on the 108 dp grid
        val mono = xml("drawable/ic_launcher_monochrome.xml")
        assertEquals("108", mono.getAttributeNS(android, "viewportWidth"))
        val paths = mono.getElementsByTagName("path")
        assertEquals(2, paths.length)
        for (i in 0 until paths.length) {
            assertEquals("#FFFFFFFF", (paths.item(i) as Element).getAttributeNS(android, "fillColor"))
        }
    }

    @Test
    fun theForegroundIsDrawnForEveryDensityTheBearFillingTheSafeCircle() {
        for ((name, density) in listOf("mdpi" to 1.0, "hdpi" to 1.5, "xhdpi" to 2.0, "xxhdpi" to 3.0, "xxxhdpi" to 4.0)) {
            val png = ImageIO.read(File(res, "mipmap-$name/ic_launcher_foreground.png"))
            val side = (108 * density).roundToInt()
            assertEquals(name, side, png.width)
            assertEquals(name, side, png.height)
            // no launcher's mask cuts it: its ink within the 66 dp circle in the middle, a pixel's
            // leeway for the edge's soft pixels; its ears reach the circle
            val middle = side / 2.0
            val safe = 33 * density
            var inked = 0
            var reach = 0.0
            for (y in 0 until side) {
                for (x in 0 until side) {
                    if (png.getRGB(x, y) ushr 24 > 0) {
                        inked++
                        reach = maxOf(reach, hypot(x + 0.5 - middle, y + 0.5 - middle))
                    }
                }
            }
            assertTrue("$name: the ink reaches $reach px, the circle $safe", reach <= safe + 1.0)
            assertTrue("$name: the ink reaches $reach px, the circle $safe", reach >= safe - 1.5)
            assertTrue("$name: $inked px of ink", inked > side * side / 20)
        }
    }
}

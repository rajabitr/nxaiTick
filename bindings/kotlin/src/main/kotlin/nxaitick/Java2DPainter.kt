// A painter for the display list on Java2D: one image per layer, and the measurements the core
// asks for in the same font. The same shape serves an Android Canvas painter (see README.md).
package nxaitick

import java.awt.AlphaComposite
import java.awt.BasicStroke
import java.awt.Color
import java.awt.Font
import java.awt.Graphics2D
import java.awt.RenderingHints
import java.awt.font.FontRenderContext
import java.awt.font.TextLayout
import java.awt.geom.Path2D
import java.awt.geom.Rectangle2D
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlin.math.ceil

class Java2DPainter(val width: Float, val height: Float, val dpr: Float = 1f, fontName: String = "Menlo") {
    /** Font role 0: monospaced with tabular digits, so that a string is as wide as its pieces (protocol.md, MeasureText). */
    private val baseFont = Font(fontName, Font.PLAIN, 12).let { if (it.family == Font.DIALOG) Font(Font.MONOSPACED, Font.PLAIN, 12) else it }
    private val pw = ceil(width * dpr).toInt()
    private val ph = ceil(height * dpr).toInt()
    private val layers = List(3) { BufferedImage(pw, ph, BufferedImage.TYPE_INT_ARGB) }
    private val frc = FontRenderContext(null, true, true)
    private val fonts = HashMap<Float, Font>()

    private fun font(size: Float) = fonts.getOrPut(size) { baseFont.deriveFont(size) }

    /** The answer to a MeasureText: the advance width of [text] in the font of role [font]. */
    fun measure(font: Int, size: Float, text: String): Float = if (text.isEmpty()) 0f else TextLayout(text, font(size), frc).advance

    private fun color(rgba: Long) = Color((rgba shr 24).toInt() and 0xFF, (rgba shr 16).toInt() and 0xFF, (rgba shr 8).toInt() and 0xFF, rgba.toInt() and 0xFF)

    private fun stroke(width: Float, dash: Int, join: Int) = BasicStroke(
        width, BasicStroke.CAP_BUTT, join, 10f,
        when (dash) { 1 -> floatArrayOf(4f, 4f); 2 -> floatArrayOf(1f, 3f); else -> null }, 0f,
    )

    private fun graphics(layer: Int): Graphics2D = layers[layer].createGraphics().apply {
        setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
        setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
        setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON)
        setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE)
        scale(dpr.toDouble(), dpr.toDouble())
    }

    /** Paints a frame. The frame is checked first; one that breaks a rule paints nothing. */
    fun paint(display: ByteArray) {
        val ops = decodeDisplayList(display)
        var g: Graphics2D? = null
        for (op in ops) {
            if (op is DrawOp.Layer) {
                g?.dispose()
                g = null
                if (op.repaint) {
                    g = graphics(op.layer)
                    g.composite = AlphaComposite.Clear
                    g.fillRect(0, 0, pw, ph)
                    g.composite = AlphaComposite.SrcOver
                }
                continue
            }
            val c = g ?: continue
            when (op) {
                is DrawOp.RectBatch -> { c.color = color(op.rgba); op.rects.forEach { c.fill(Rectangle2D.Float(it.x, it.y, it.width, it.height)) } }
                is DrawOp.Lines -> {
                    c.color = color(op.rgba); c.stroke = stroke(op.width, op.dash, BasicStroke.JOIN_MITER)
                    for (s in op.segments) c.draw(Path2D.Float().apply { moveTo(s[0], s[1]); lineTo(s[2], s[3]) })
                }
                is DrawOp.Text -> {
                    if (op.text.isEmpty()) continue
                    val f = font(op.size)
                    val layout = TextLayout(op.text, f, frc)
                    val lm = f.getLineMetrics(op.text, frc)
                    val w = layout.advance
                    val x = op.x - when (op.align) { 1 -> w / 2; 2 -> w; else -> 0f }
                    val y = when (op.baseline) {
                        1 -> op.y + (lm.ascent - lm.descent) / 2
                        2 -> op.y + lm.ascent
                        3 -> op.y - lm.descent
                        else -> op.y
                    }
                    c.color = color(op.rgba)
                    layout.draw(c, x, y)
                }
                is DrawOp.ClipSet -> c.clip = Rectangle2D.Float(op.rect.x, op.rect.y, op.rect.width, op.rect.height)
                DrawOp.ClipClear -> c.clip = null
                is DrawOp.Polyline -> if (op.points.size >= 2) {
                    c.color = color(op.rgba); c.stroke = stroke(op.width, op.dash, BasicStroke.JOIN_ROUND)
                    c.draw(Path2D.Float().apply { moveTo(op.points[0].x, op.points[0].y); op.points.drop(1).forEach { lineTo(it.x, it.y) } })
                }
                is DrawOp.Polygon -> if (op.points.size >= 3) {
                    c.color = color(op.rgba)
                    c.fill(Path2D.Float(Path2D.WIND_NON_ZERO).apply { moveTo(op.points[0].x, op.points[0].y); op.points.drop(1).forEach { lineTo(it.x, it.y) }; closePath() })
                }
                is DrawOp.Path -> {
                    val path = Path2D.Float(Path2D.WIND_NON_ZERO)
                    var i = 0
                    for (v in op.verbs) {
                        val p = op.points
                        when (v) {
                            0 -> { path.moveTo(p[i].x, p[i].y); i += 1 }
                            1 -> { path.lineTo(p[i].x, p[i].y); i += 1 }
                            2 -> { path.quadTo(p[i].x, p[i].y, p[i + 1].x, p[i + 1].y); i += 2 }
                            3 -> { path.curveTo(p[i].x, p[i].y, p[i + 1].x, p[i + 1].y, p[i + 2].x, p[i + 2].y); i += 3 }
                            else -> path.closePath()
                        }
                    }
                    if (op.fill and 0xFF != 0L) { c.color = color(op.fill); c.fill(path) }
                    if (op.stroke and 0xFF != 0L) { c.color = color(op.stroke); c.stroke = stroke(op.width, op.dash, BasicStroke.JOIN_ROUND); c.draw(path) }
                }
                else -> {}
            }
        }
        g?.dispose()
    }

    /** The three layers composited, layer 0 at the bottom. */
    fun image(): BufferedImage {
        val out = BufferedImage(pw, ph, BufferedImage.TYPE_INT_ARGB)
        val g = out.createGraphics()
        layers.forEach { g.drawImage(it, 0, 0, null) }
        g.dispose()
        return out
    }

    fun writePng(file: File) { ImageIO.write(image(), "png", file) }
}

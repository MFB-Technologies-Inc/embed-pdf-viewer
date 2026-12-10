package com.embedpdf.compose

import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect as LocalRect
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.isSupported
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.setFrom
import androidx.compose.ui.graphics.toArgb
import com.embedpdf.AnnotationOverlayItem
import com.embedpdf.AnnotationPathSegmentClose
import com.embedpdf.AnnotationPathSegmentCubicTo
import com.embedpdf.AnnotationPathSegmentLineTo
import com.embedpdf.AnnotationPathSegmentMoveTo
import com.embedpdf.AnnotationPathSegmentQuadTo
import com.embedpdf.AnnotationSceneNode
import com.embedpdf.AnnotationSceneNodeEllipse
import com.embedpdf.AnnotationSceneNodeLine
import com.embedpdf.AnnotationSceneNodePath
import com.embedpdf.AnnotationSceneNodePoly
import com.embedpdf.AnnotationSceneNodeRectangle
import com.embedpdf.AnnotationSceneNodeText
import com.embedpdf.AnnotationScenePaint
import com.embedpdf.AnnotationViewEnv
import com.embedpdf.PageInfo
import com.embedpdf.StageVisiblePage
import com.embedpdf.models.AnnotationOverlayModel
import com.embedpdf.models.pageToLocal
import kotlin.math.sqrt
import com.embedpdf.Rect as PageRect

/**
 * Draws the annotations being made on one page a stage shows: a stroke while
 * it is drawn, a markup or placement preview, and a committed drawing until
 * the page's image shows it.
 *
 * The overlay loads its page into [model] while it shows, laid out for the
 * page's zoom and turn, and unloads it when it leaves the composition or
 * moves to another page. It draws what [AnnotationOverlayModel.items] holds,
 * mapped from page points by `StageVisiblePage.pageToLocal`, and maps the
 * page as shown onto its whole frame, so size it to the page and place it
 * over the page's image. It does not run [model]: one model serves every
 * page, so run its `start()` once, as `PdfReader` does. A committed drawing
 * leaves only once the model hears that the page's image changed, which
 * `PdfReaderModel`'s session wires for you.
 *
 * Each item draws at its opacity, its nodes turned by the item's frame
 * rotation about the frame's centre. Each node fills and then strokes as its
 * paint says, clipped to its clip rect. A node's blend mode blends it with
 * the page under the overlay: nodes of one blend mode draw together in their
 * own layer, so the order between nodes of different blend modes is the
 * order each mode first appears. A colour is read as CSS; one it can't read
 * draws nothing. Below API 29 a blend mode the platform can't draw draws as
 * normal. A hairline is 1 dp wide whatever the zoom.
 *
 * The overlay is decoration only. It has no semantics and takes no pointer
 * input, so a reader still forwards touches to the pointer hub.
 *
 * @param model the document's overlay model ([AnnotationOverlayModel]).
 * @param page the page as the stage reports it, turned as the stage turns
 *   it, view rotation included.
 * @param info the same page's [PageInfo], for its unrotated size.
 */
@Composable
public fun AnnotationOverlay(
    model: AnnotationOverlayModel,
    page: StageVisiblePage,
    info: PageInfo,
    modifier: Modifier = Modifier,
) {
    val ref = page.page
    val items by model.items(ref).collectAsState()
    val view = AnnotationViewEnv(zoom = page.transform.zoom, rotation = page.transform.rotation)
    // Performance: the zoom changes on every step of a pinch, so each step
    // cancels this effect and reads the page across the FFI again. It bites
    // when a pinch runs with many pages loaded. Keying on the zoom only once
    // the pinch settles cuts it to one read per pinch.
    LaunchedEffect(model, ref, view) { model.load(ref, view) }
    DisposableEffect(model, ref) { onDispose { model.unload(ref) } }
    val toLocal = remember(page, info) { page.pageToLocal(info) }
    AnnotationOverlayItems(items, toLocal, page.transform.viewWidth, modifier)
}

/**
 * Draws [items] over a frame that shows the page [toLocal] maps onto, a page
 * [viewWidth] local units wide.
 */
@Composable
internal fun AnnotationOverlayItems(
    items: List<AnnotationOverlayItem>,
    toLocal: android.graphics.Matrix,
    viewWidth: Double,
    modifier: Modifier = Modifier,
) {
    val blends = remember(items) { blendsIn(items) }
    val pageToLocal = remember(toLocal) { Matrix().apply { setFrom(toLocal) } }
    // Local units per page point, for a hairline's 1-unit width.
    val scale = remember(toLocal) {
        val values = FloatArray(9).also(toLocal::getValues)
        sqrt(values[0] * values[0] + values[3] * values[3])
    }
    Spacer(
        modifier.drawBehind {
            if (items.isEmpty() || viewWidth <= 0) return@drawBehind
            // Pixels per local unit: the page as shown fills the frame.
            val unit = (size.width / viewWidth).toFloat()
            // Performance: every move of a gesture reads the page's items
            // across the FFI again and this repaints every node of every
            // item, and a long ink stroke grows by one path per sample, so a
            // repaint costs the whole stroke. It bites on a long stroke,
            // which stutters. A `Path` cached per item id, rebuilt only for
            // the item whose nodes changed, cuts a repaint to the moving item.
            for (blend in blends) {
                // A layer of its own per mode: what it holds blends with the
                // page under the overlay as one.
                val layered = blend != BlendMode.SrcOver
                if (layered) drawContext.canvas.saveLayer(LocalRect(Offset.Zero, size), Paint().apply { blendMode = blend })
                for (item in items) drawItem(item, blend, unit, pageToLocal, scale)
                if (layered) drawContext.canvas.restore()
            }
        },
    )
}

/** Draws the nodes of [item] that blend as [blend]. */
private fun DrawScope.drawItem(item: AnnotationOverlayItem, blend: BlendMode, unit: Float, pageToLocal: Matrix, scale: Float) {
    val nodes = item.nodes.filter { blendMode(it.paint.blend) == blend }
    if (nodes.isEmpty()) return
    // The item fades as one, so its nodes don't show through each other.
    val faded = item.opacity < 1
    if (faded) {
        drawContext.canvas.saveLayer(
            LocalRect(Offset.Zero, size),
            Paint().apply { alpha = item.opacity.toFloat().coerceIn(0f, 1f) },
        )
    }
    withTransform({
        scale(unit, unit, Offset.Zero)
        transform(pageToLocal)
        if (item.frameRotation != 0.0) {
            val frame = item.frame
            val centre = Offset((frame.x + frame.width / 2).toFloat(), (frame.y + frame.height / 2).toFloat())
            // Clockwise, as CSS `rotate()` turns the web's ghost.
            rotate(item.frameRotation.toFloat(), centre)
        }
    }) {
        for (node in nodes) drawNode(node, blend, scale)
    }
    if (faded) drawContext.canvas.restore()
}

/**
 * Draws [node], filled and then stroked, in a scope already mapped to page
 * points, blending as [blend] with what its blend layer already holds, so
 * overlapping nodes of one mode blend with each other too.
 */
private fun DrawScope.drawNode(node: AnnotationSceneNode, blend: BlendMode, scale: Float) {
    val paint = node.paint
    val fill = paint.fill?.let(::cssColor)
    val stroke = paint.stroke?.let(::cssColor)
    if (fill == null && stroke == null) return
    val opacity = paint.opacity.toFloat().coerceIn(0f, 1f)
    clippedTo(node.clip) {
        if (node is AnnotationSceneNodeText) {
            drawText(node, fill ?: stroke!!, opacity, blend)
            return@clippedTo
        }
        val path = pathFor(node) ?: return@clippedTo
        path.fillType = if (paint.evenOdd) PathFillType.EvenOdd else PathFillType.NonZero
        val style = strokeStyle(paint, scale)
        // The node fades as one, so its stroke doesn't show through to its fill.
        val layered = opacity < 1 && fill != null && stroke != null
        if (layered) {
            val reach = style.width * style.miter / 2 + 1
            val bounds = path.getBounds().inflate(reach)
            // The faded node blends as one; inside, its stroke covers its fill.
            drawContext.canvas.saveLayer(bounds, Paint().apply { alpha = opacity; blendMode = blend })
        }
        val alpha = if (layered) 1f else opacity
        val mode = if (layered) BlendMode.SrcOver else blend
        if (fill != null) drawPath(path, fill, alpha, blendMode = mode)
        if (stroke != null) drawPath(path, stroke, alpha, style, blendMode = mode)
        if (layered) drawContext.canvas.restore()
    }
}

/** Runs [draw] clipped to [clip], a rect in page points, or unclipped without one. */
private inline fun DrawScope.clippedTo(clip: PageRect?, crossinline draw: DrawScope.() -> Unit) {
    if (clip == null) {
        draw()
    } else {
        clipRect(clip.x.toFloat(), clip.y.toFloat(), (clip.x + clip.width).toFloat(), (clip.y + clip.height).toFloat()) { draw() }
    }
}

/** [node]'s text with its baseline start at its `at`, turned its `rotation` degrees clockwise about `at`. */
private fun DrawScope.drawText(node: AnnotationSceneNodeText, color: Color, opacity: Float, blend: BlendMode) {
    drawIntoCanvas { canvas ->
        val native = canvas.nativeCanvas
        // A Compose paint sets the blend mode the platform way for each API level.
        val text = Paint().apply { blendMode = blend }.asFrameworkPaint().apply {
            isAntiAlias = true
            this.color = color.copy(alpha = color.alpha * opacity).toArgb()
            textSize = node.fontSize.toFloat()
        }
        native.save()
        native.translate(node.at.x.toFloat(), node.at.y.toFloat())
        if (node.rotation != 0.0) native.rotate(node.rotation.toFloat())
        native.drawText(node.text, 0f, 0f, text)
        native.restore()
    }
}

/**
 * The stroke [paint] asks for: a width in page points, or 1 local unit for
 * a hairline; joins miter at a limit of 10 unless it says otherwise.
 */
private fun strokeStyle(paint: AnnotationScenePaint, scale: Float): Stroke {
    val width = if (paint.hairline) (if (scale > 0) 1 / scale else 1f) else (paint.width ?: 1.0).toFloat()
    val cap = when (paint.lineCap) {
        "round" -> StrokeCap.Round
        "square" -> StrokeCap.Square
        else -> StrokeCap.Butt
    }
    val join = when (paint.join) {
        "round" -> StrokeJoin.Round
        "bevel" -> StrokeJoin.Bevel
        else -> StrokeJoin.Miter
    }
    return Stroke(width = width, miter = 10f, cap = cap, join = join, pathEffect = dashEffect(paint.dash))
}

/**
 * [dash] as a dash effect, or `null` for a solid line. An odd list repeats
 * to an even one, as CSS reads it; a list with a negative length or none
 * above zero is solid.
 */
private fun dashEffect(dash: List<Double>): PathEffect? {
    if (dash.isEmpty() || dash.any { it < 0 } || dash.none { it > 0 }) return null
    val lengths = if (dash.size % 2 == 0) dash else dash + dash
    return PathEffect.dashPathEffect(FloatArray(lengths.size) { lengths[it].toFloat() })
}

/**
 * The outline of [node] in page points, or `null` for a text node, which
 * draws its glyphs instead.
 */
internal fun pathFor(node: AnnotationSceneNode): Path? = when (node) {
    is AnnotationSceneNodeRectangle -> Path().apply { addRect(node.rect.toLocalRect()) }
    is AnnotationSceneNodeEllipse -> Path().apply { addOval(node.rect.toLocalRect()) }
    is AnnotationSceneNodeLine -> Path().apply {
        moveTo(node.a.x.toFloat(), node.a.y.toFloat())
        lineTo(node.b.x.toFloat(), node.b.y.toFloat())
    }
    is AnnotationSceneNodePoly -> Path().apply {
        node.points.forEachIndexed { i, point ->
            if (i == 0) moveTo(point.x.toFloat(), point.y.toFloat()) else lineTo(point.x.toFloat(), point.y.toFloat())
        }
        if (node.closed && node.points.isNotEmpty()) close()
    }
    is AnnotationSceneNodePath -> Path().apply {
        for (segment in node.segments) {
            when (segment) {
                is AnnotationPathSegmentMoveTo -> moveTo(segment.to.x.toFloat(), segment.to.y.toFloat())
                is AnnotationPathSegmentLineTo -> lineTo(segment.to.x.toFloat(), segment.to.y.toFloat())
                is AnnotationPathSegmentQuadTo -> quadraticTo(
                    segment.control.x.toFloat(), segment.control.y.toFloat(), segment.to.x.toFloat(), segment.to.y.toFloat(),
                )
                is AnnotationPathSegmentCubicTo -> cubicTo(
                    segment.control1.x.toFloat(), segment.control1.y.toFloat(),
                    segment.control2.x.toFloat(), segment.control2.y.toFloat(),
                    segment.to.x.toFloat(), segment.to.y.toFloat(),
                )
                is AnnotationPathSegmentClose -> close()
            }
        }
    }
    is AnnotationSceneNodeText -> null
}

private fun PageRect.toLocalRect(): LocalRect =
    LocalRect(x.toFloat(), y.toFloat(), (x + width).toFloat(), (y + height).toFloat())

/** The blend modes [items]' nodes use, each once, in the order each first appears. */
private fun blendsIn(items: List<AnnotationOverlayItem>): List<BlendMode> {
    val seen = ArrayList<BlendMode>()
    for (item in items) {
        for (node in item.nodes) {
            val blend = blendMode(node.paint.blend)
            if (blend !in seen) seen += blend
        }
    }
    return seen
}

/**
 * The Compose blend mode for [css], a CSS blend mode name: source over for
 * `normal`, for a name it doesn't know, and for a mode the platform can't
 * draw (below API 29, any but the Porter-Duff ones).
 */
internal fun blendMode(css: String?): BlendMode {
    val wanted = when (css?.trim()?.lowercase()) {
        "multiply" -> BlendMode.Multiply
        "screen" -> BlendMode.Screen
        "overlay" -> BlendMode.Overlay
        "darken" -> BlendMode.Darken
        "lighten" -> BlendMode.Lighten
        "color-dodge" -> BlendMode.ColorDodge
        "color-burn" -> BlendMode.ColorBurn
        "hard-light" -> BlendMode.Hardlight
        "soft-light" -> BlendMode.Softlight
        "difference" -> BlendMode.Difference
        "exclusion" -> BlendMode.Exclusion
        "hue" -> BlendMode.Hue
        "saturation" -> BlendMode.Saturation
        "color" -> BlendMode.Color
        "luminosity" -> BlendMode.Luminosity
        else -> BlendMode.SrcOver
    }
    return if (wanted.isSupported()) wanted else BlendMode.SrcOver
}

/** The node's paint, whatever its kind. */
private val AnnotationSceneNode.paint: AnnotationScenePaint
    get() = when (this) {
        is AnnotationSceneNodeRectangle -> paint
        is AnnotationSceneNodeEllipse -> paint
        is AnnotationSceneNodeLine -> paint
        is AnnotationSceneNodePoly -> paint
        is AnnotationSceneNodePath -> paint
        is AnnotationSceneNodeText -> paint
    }

/** The rect the node is clipped to, if any. */
private val AnnotationSceneNode.clip: PageRect?
    get() = when (this) {
        is AnnotationSceneNodeRectangle -> clip
        is AnnotationSceneNodeEllipse -> clip
        is AnnotationSceneNodeLine -> clip
        is AnnotationSceneNodePoly -> clip
        is AnnotationSceneNodePath -> clip
        is AnnotationSceneNodeText -> clip
    }

package com.embedpdf.models

import android.graphics.Matrix
import android.graphics.PointF
import android.graphics.RectF
import com.embedpdf.PageGeometry
import com.embedpdf.PageInfo
import com.embedpdf.Point
import com.embedpdf.RenderRotation
import com.embedpdf.Size
import com.embedpdf.StageVisiblePage
import com.embedpdf.fromDegrees

/**
 * The viewport point at [local], a point in this page's overlay with its
 * origin at the page's top left. Pass it to `StageCapability.viewportToPage`
 * for the page point.
 */
public fun StageVisiblePage.viewportPoint(local: PointF): Point = Point(screenX + local.x, screenY + local.y)

/**
 * The geometry of the page as the stage shows it. Its turn comes from
 * `transform.rotation`, which includes the stage's view rotation;
 * `PageInfo.geometry` has only the page's own rotation.
 *
 * @param info this page's [PageInfo], for its unrotated size.
 */
public fun StageVisiblePage.geometry(info: PageInfo): PageGeometry =
    PageGeometry(RenderRotation.fromDegrees(transform.rotation), Size(info.width, info.height))

/**
 * The point in unrotated page space at [local], a point in this page's
 * overlay with its origin at the page's top left. Both axes scale by the
 * page's width as shown over `transform.viewWidth`.
 *
 * When `transform.viewWidth` is not greater than zero, every [local] maps to
 * the page point at the top left of the page as shown, so the result is
 * finite for a page the stage has not sized.
 */
public fun StageVisiblePage.pagePoint(local: PointF, info: PageInfo): Point {
    val geometry = geometry(info)
    val scale = ratio(geometry.displaySize.width, transform.viewWidth)
    return geometry.toPage(Point(local.x * scale, local.y * scale))
}

/**
 * Where [pageRect], a rect in unrotated page space, sits in this page's
 * overlay, with the origin at the page's top left. The inverse of
 * [pagePoint].
 *
 * When the page's width as shown is not greater than zero, the result is an
 * empty rect at the origin, and it is too when `transform.viewWidth` is zero.
 */
public fun StageVisiblePage.localRect(pageRect: com.embedpdf.Rect, info: PageInfo): RectF {
    val geometry = geometry(info)
    val scale = ratio(transform.viewWidth, geometry.displaySize.width)
    val shown = geometry.toDisplay(pageRect)
    val left = (shown.x * scale).toFloat()
    val top = (shown.y * scale).toFloat()
    return RectF(left, top, left + (shown.width * scale).toFloat(), top + (shown.height * scale).toFloat())
}

/**
 * The transform from unrotated page space to this page's overlay, with the
 * origin at the page's top left: a point it maps lands where [localRect]
 * puts it. Concatenate it to draw page-space geometry in the overlay, in the
 * overlay's own units (dp in a stage reader). Its x scale is the overlay
 * units per page point.
 *
 * When the page's width as shown is not greater than zero, or
 * `transform.viewWidth` is zero, every point maps to the origin.
 *
 * A platform `Matrix`, as the module's other helpers return platform
 * geometry; Compose takes it with `Matrix.setFrom`.
 *
 * @param info this page's [PageInfo], for its unrotated size.
 */
public fun StageVisiblePage.pageToLocal(info: PageInfo): Matrix {
    val geometry = geometry(info)
    val s = ratio(transform.viewWidth, geometry.displaySize.width).toFloat()
    val w = (info.width * s).toFloat()
    val h = (info.height * s).toFloat()
    // Row-major: x' = values[0] x + values[1] y + values[2], y' = values[3] x + values[4] y + values[5].
    val values = when (geometry.rotation) {
        // (x, y) to (h - y, x), as `PageGeometry.toDisplay` turns a point.
        90 -> floatArrayOf(0f, -s, h, s, 0f, 0f)
        180 -> floatArrayOf(-s, 0f, w, 0f, -s, h)
        270 -> floatArrayOf(0f, s, 0f, -s, 0f, w)
        else -> floatArrayOf(s, 0f, 0f, 0f, s, 0f)
    }
    return Matrix().apply { setValues(values + floatArrayOf(0f, 0f, 1f)) }
}

/** `length / divisor`, or 0 when [divisor] is not greater than zero. */
private fun ratio(length: Double, divisor: Double): Double = if (divisor > 0) length / divisor else 0.0

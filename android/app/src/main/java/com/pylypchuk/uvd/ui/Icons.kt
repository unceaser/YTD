package com.pylypchuk.uvd.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** The same line icons as the desktop app (ui/icons/ there), drawn on a 24 x 24 grid. */
object UvdIcons {
    private fun icon(vararg paths: String): ImageVector =
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f).apply {
            for (path in paths) {
                addPath(
                    addPathNodes(path), stroke = SolidColor(Color.White), strokeLineWidth = 2f,
                    strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
                )
            }
        }.build()

    private fun circle(cx: Float, cy: Float, r: Float) = "M${cx - r},$cy a$r,$r 0 1,0 ${2 * r},0 a$r,$r 0 1,0 ${-2 * r},0"

    private fun rect(x: Float, y: Float, w: Float, h: Float, r: Float) =
        "M${x + r},$y h${w - 2 * r} a$r,$r 0 0 1 $r,$r v${h - 2 * r} a$r,$r 0 0 1 -$r,$r h-${w - 2 * r} a$r,$r 0 0 1 -$r,-$r v-${h - 2 * r} a$r,$r 0 0 1 $r,-$r z"

    val Alert by lazy { icon(circle(12f, 12f, 9f), "M12 7.5v5.5", "M12 16.5v.1") }
    val Back by lazy { icon("M19 12H5", "M11 6l-6 6 6 6") }
    val Check by lazy { icon("M5 12.5l4.5 4.5L19 7.5") }
    val Close by lazy { icon("M6 6l12 12", "M18 6L6 18") }
    val Download by lazy { icon("M12 4v11", "M7 11l5 5 5-5", "M5 20h14") }
    val Folder by lazy { icon("M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z") }
    val Image by lazy { icon(rect(3f, 5f, 18f, 14f, 3f), circle(8.5f, 10f, 1.5f), "M5 17l4.5-4.5 3.5 3.5 2.5-2.5 3.5 3.5") }
    val Music by lazy { icon("M9 18V6l10-2v12", circle(6.5f, 18f, 2.5f), circle(16.5f, 16f, 2.5f)) }
    val Open by lazy { icon("M8 5.5v13l10-6.5z") }
    val Paste by lazy { icon(rect(6f, 5f, 12f, 16f, 2f), "M9 5V3h6v2", "M9 11h6", "M9 15h4") }
    val Retry by lazy { icon("M4 12a8 8 0 1 0 2.6-5.9", "M4 4v5h5") }
    val Share by lazy { icon("M12 15V4", "M8 8l4-4 4 4", "M5 13v5a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-5") }
    val Sliders by lazy { icon("M4 7h10", "M18 7h2", circle(16f, 7f, 2f), "M4 17h2", "M10 17h10", circle(8f, 17f, 2f)) }
    val Trash by lazy { icon("M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13") }
    val Video by lazy { icon(rect(3f, 5f, 18f, 14f, 3f), "M10 9.5v5l4.5-2.5z") }
}

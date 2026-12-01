package com.pylypchuk.uvd.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import com.pylypchuk.uvd.R

/** The same palette as the desktop app. */
object Palette {
    val bg = Color(0xFF0D0E12)
    val surface = Color(0xFF15171D)
    val surface2 = Color(0xFF1C1F27)
    val surface3 = Color(0xFF262A35)
    val border = Color(0xFF272B36)
    val text = Color(0xFFEEF0F6)
    val muted = Color(0xFFA6ACBD)
    val accent = Color(0xFF7B6CFF)
    val accent2 = Color(0xFF3FB8FF)
    val ok = Color(0xFF3DDC97)
    val err = Color(0xFFFF6B6B)
    val warn = Color(0xFFFFB454)
    val gradient = Brush.horizontalGradient(listOf(accent, accent2))
}

private val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

private val Literata = FontFamily(
    Font(R.font.literata_regular, FontWeight.Normal),
    Font(R.font.literata_semibold, FontWeight.SemiBold),
    Font(R.font.literata_bold, FontWeight.Bold),
)

@Composable
fun UvdTheme(font: Int, content: @Composable () -> Unit) {
    val family = if (font == 1) Literata else Inter
    val base = Typography()
    fun TextStyle.with() = copy(fontFamily = family)
    val typography = Typography(
        displayLarge = base.displayLarge.with(), displayMedium = base.displayMedium.with(), displaySmall = base.displaySmall.with(),
        headlineLarge = base.headlineLarge.with(), headlineMedium = base.headlineMedium.with(), headlineSmall = base.headlineSmall.with(),
        titleLarge = base.titleLarge.with(), titleMedium = base.titleMedium.with(), titleSmall = base.titleSmall.with(),
        bodyLarge = base.bodyLarge.with(), bodyMedium = base.bodyMedium.with(), bodySmall = base.bodySmall.with(),
        labelLarge = base.labelLarge.with(), labelMedium = base.labelMedium.with(), labelSmall = base.labelSmall.with(),
    )
    val colors = darkColorScheme(
        primary = Palette.accent, onPrimary = Color.White, secondary = Palette.accent2,
        background = Palette.bg, onBackground = Palette.text,
        surface = Palette.surface, onSurface = Palette.text,
        surfaceVariant = Palette.surface2, onSurfaceVariant = Palette.muted,
        outline = Palette.border, error = Palette.err,
    )
    MaterialTheme(colorScheme = colors, typography = typography, content = content)
}

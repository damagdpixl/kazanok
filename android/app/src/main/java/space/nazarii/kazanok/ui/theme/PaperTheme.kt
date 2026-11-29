package space.nazarii.kazanok.ui.theme

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Every colour the UI draws with, one instance per mode. */
data class PaperPalette(
    val cream: Color,
    val paper: Color,
    val sand: Color,
    val ink: Color,
    val border: Color,
    val shadow: Color,
    val muted: Color,
    val dim: Color,
    val sage: Color,
    val sageDark: Color,
    val terra: Color,
    val terraInk: Color,
    val danger: Color,
    val onAccent: Color,
    val shadowOffset: Dp,
)

/** Light paper, tokens copied from web/index.html `theme: Стікери`. */
val LightPaper = PaperPalette(
    cream = Color(0xFFF6F1E7),
    paper = Color(0xFFFFFAF0),
    sand = Color(0xFFE8DFCC),
    ink = Color(0xFF22252A),
    border = Color(0xFF22252A),
    shadow = Color(0xFF22252A),
    muted = Color(0xFF565A50),
    dim = Color(0xFF6B6F63),
    sage = Color(0xFF6B7F5E),
    sageDark = Color(0xFF4F6044),
    terra = Color(0xFFC4643F),
    terraInk = Color(0xFFA9502C),
    danger = Color(0xFFA33A24),
    onAccent = Color(0xFFFFFAF0),
    shadowOffset = 10.dp,
)

/** Dark paper: the fixed six tokens from the handoff. Shadow is drawn as a slab, never blurred. */
val DarkPaper = PaperPalette(
    cream = Color(0xFF17181C),
    paper = Color(0xFF23252B),
    sand = Color(0xFF2C2F36),
    ink = Color(0xFFD9D2C3),
    border = Color(0xFF4F4A41),
    shadow = Color(0xFF0A0B0D),
    muted = Color(0xFFA39C8C),
    dim = Color(0xFFA39C8C),
    sage = Color(0xFF8FA07C),
    sageDark = Color(0xFF6B7F5E),
    terra = Color(0xFFD97B52),
    // Measured: #17181C on #C4643F was 4.43:1, under AA for the primary and segmented labels.
    terraInk = Color(0xFFD97B52),
    danger = Color(0xFFE06B5A),
    onAccent = Color(0xFF17181C),
    shadowOffset = 6.dp,
)

/** Derived from the background, so a hand-built palette cannot claim the wrong mode. */
val PaperPalette.isDark: Boolean get() = cream.luminance() < 0.5f

/**
 * Tokens as a state-backed singleton: `Paper.Ink` and friends keep working from `drawBehind`,
 * top-level vals and plain non-composable code, and still recompose when the palette changes.
 */
object Paper {
    private var palette by mutableStateOf(LightPaper)

    val Cream: Color get() = palette.cream
    val Paper: Color get() = palette.paper
    val Sand: Color get() = palette.sand
    val Ink: Color get() = palette.ink
    val Border: Color get() = palette.border
    val Shadow: Color get() = palette.shadow
    val Muted: Color get() = palette.muted
    val Dim: Color get() = palette.dim
    val Sage: Color get() = palette.sage
    val SageDark: Color get() = palette.sageDark
    val Terra: Color get() = palette.terra
    val TerraInk: Color get() = palette.terraInk
    val Danger: Color get() = palette.danger
    val OnAccent: Color get() = palette.onAccent

    /** Corner radius of stickers. */
    val radius = 3.dp

    /** Ink border width. */
    val border = 2.dp

    /** Hard card shadow offset. */
    val shadow: Dp get() = palette.shadowOffset

    val isDark: Boolean get() = palette.isDark

    /** The only writer is [PaperTheme]; MainActivity seeds it once before `setContent`. */
    fun applyPalette(p: PaperPalette) {
        palette = p
    }
}

/** Reduce-motion flag; animations snap when true. */
val LocalReduceMotion = staticCompositionLocalOf { false }

private fun display(size: TextUnit, line: TextUnit) = TextStyle(
    fontFamily = FontFamily.SansSerif,
    fontWeight = FontWeight.Black,
    fontSize = size,
    lineHeight = line,
    letterSpacing = (-0.5).sp,
)

private fun sans(
    size: TextUnit,
    line: TextUnit,
    weight: FontWeight = FontWeight.Normal,
    tracking: TextUnit = TextUnit.Unspecified,
) = TextStyle(
    fontFamily = FontFamily.SansSerif,
    fontWeight = weight,
    fontSize = size,
    lineHeight = line,
    letterSpacing = tracking,
)

private val PaperTypography = Typography(
    displayLarge = display(36.sp, 40.sp),
    displayMedium = display(33.sp, 38.sp),
    displaySmall = display(28.sp, 34.sp),
    headlineLarge = display(22.sp, 28.sp),
    headlineMedium = display(20.sp, 24.sp),
    headlineSmall = display(17.sp, 22.sp),
    titleLarge = display(17.sp, 22.sp),
    titleMedium = sans(15.sp, 20.sp, FontWeight.SemiBold),
    titleSmall = sans(14.sp, 18.sp, FontWeight.Bold),
    bodyLarge = sans(17.sp, 26.sp),
    bodyMedium = sans(15.sp, 22.sp),
    bodySmall = sans(13.sp, 18.sp),
    labelLarge = sans(16.sp, 20.sp, FontWeight.Black),
    labelMedium = sans(13.sp, 18.sp, FontWeight.ExtraBold, 1.3.sp),
    labelSmall = sans(12.5f.sp, 16.sp, FontWeight.Medium, 0.2.sp),
)

private val PaperShapes = Shapes(
    extraSmall = RoundedCornerShape(2.dp),
    small = RoundedCornerShape(Paper.radius),
    medium = RoundedCornerShape(Paper.radius),
    large = RoundedCornerShape(6.dp),
    extraLarge = RoundedCornerShape(6.dp),
)

/** Material roles for the active palette; the base scheme supplies that mode's container defaults. */
private fun paperScheme(p: PaperPalette): ColorScheme =
    (if (p.isDark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.terraInk,
        onPrimary = p.onAccent,
        primaryContainer = p.terra,
        onPrimaryContainer = p.paper,
        inversePrimary = p.terra,
        secondary = p.sageDark,
        onSecondary = p.onAccent,
        secondaryContainer = p.sand,
        onSecondaryContainer = p.ink,
        tertiary = p.sage,
        onTertiary = p.onAccent,
        tertiaryContainer = p.sand,
        onTertiaryContainer = p.ink,
        background = p.cream,
        onBackground = p.ink,
        surface = p.paper,
        onSurface = p.ink,
        surfaceVariant = p.sand,
        onSurfaceVariant = p.muted,
        surfaceTint = Color.Transparent,
        inverseSurface = p.ink,
        inverseOnSurface = p.paper,
        error = p.danger,
        onError = p.onAccent,
        errorContainer = p.sand,
        onErrorContainer = p.danger,
        outline = p.border,
        outlineVariant = p.dim,
        scrim = p.shadow.copy(alpha = 0.45f),
    )

/** Paper theme: cream/ink or charcoal scheme, black display type, 3 dp shapes. */
@Composable
fun PaperTheme(darkTheme: Boolean, content: @Composable () -> Unit) {
    val palette = if (darkTheme) DarkPaper else LightPaper
    SideEffect { Paper.applyPalette(palette) }
    MaterialTheme(
        colorScheme = paperScheme(palette),
        typography = PaperTypography,
        shapes = PaperShapes,
        content = content,
    )
}

/** Page canvas with the 22 dp ink dot grid (7.5 % alpha, 1.2 dp dots). */
@Composable
fun PaperBackground(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .drawBehind {
                drawRect(Paper.Cream)
                val pitch = 22.dp.toPx()
                val radius = 1.2.dp.toPx()
                val dot = Paper.Ink.copy(alpha = 0.075f)
                var y = pitch / 2f
                while (y < size.height) {
                    var x = pitch / 2f
                    while (x < size.width) {
                        drawCircle(dot, radius, Offset(x, y))
                        x += pitch
                    }
                    y += pitch
                }
            },
        content = content,
    )
}

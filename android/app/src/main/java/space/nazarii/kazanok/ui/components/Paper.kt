package space.nazarii.kazanok.ui.components

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import space.nazarii.kazanok.ui.theme.LocalReduceMotion
import space.nazarii.kazanok.ui.theme.Paper

/** Visual weight of a [PaperButton]. */
enum class BtnKind { Primary, Ghost, Danger }

/** Height class of a [PaperButton]. */
enum class BtnSize { Normal, Small, Icon }

/** Overshoot of the reference: cubic-bezier(.34, 1.56, .64, 1). */
private val Overshoot = CubicBezierEasing(0.34f, 1.56f, 0.64f, 1f)

/** Hard ink slab behind a sticker; translation only, never blur. */
@Composable
internal fun BoxScope.InkSlab(x: Dp, y: Dp = x, shape: Shape) {
    Box(
        Modifier
            .matchParentSize()
            .graphicsLayer {
                translationX = x.toPx()
                translationY = y.toPx()
            }
            .background(Paper.Shadow, shape),
    )
}

/** 0..1 press progress, 90 ms, hard cut under reduce motion. */
@Composable
internal fun pressProgress(interaction: MutableInteractionSource, enabled: Boolean): Float {
    val pressed by interaction.collectIsPressedAsState()
    val spec: AnimationSpec<Float> =
        if (LocalReduceMotion.current) snap() else tween(90, easing = FastOutSlowInEasing)
    return animateFloatAsState(if (pressed && enabled) 1f else 0f, spec, label = "press").value
}

/** Paper card: hard ink slab, 2 dp ink border, straight edges, 2 dp press travel. */
@Composable
fun PaperCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    padding: Dp = 16.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val press = pressProgress(interaction, onClick != null)
    val shape = RoundedCornerShape(Paper.radius)
    Box(modifier.padding(end = Paper.shadow, bottom = Paper.shadow)) {
        InkSlab(Paper.shadow, shape = shape)
        Column(
            Modifier
                .fillMaxWidth()
                .graphicsLayer {
                    translationX = (2 * press).dp.toPx()
                    translationY = (2 * press).dp.toPx()
                }
                .clip(shape)
                .background(Paper.Paper)
                .border(Paper.border, Paper.Ink, shape)
                .then(
                    if (onClick != null) {
                        Modifier.clickable(interaction, indication = null, role = Role.Button, onClick = onClick)
                    } else {
                        Modifier
                    },
                )
                .padding(padding),
            content = content,
        )
    }
}

/** Square ink chassis with a plate that slides 2 dp over it on press. */
@Composable
fun PaperButton(
    text: String,
    onClick: () -> Unit,
    kind: BtnKind = BtnKind.Primary,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
    size: BtnSize = BtnSize.Normal,
    contentDescription: String? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    val press = pressProgress(interaction, enabled)
    val chassis = if (enabled) Paper.Ink else Paper.Dim
    val plate = when {
        !enabled -> Paper.Sand
        kind == BtnKind.Primary -> Paper.TerraInk
        kind == BtnKind.Danger -> Paper.Danger
        else -> Paper.Paper
    }
    val textColor = when {
        !enabled -> Paper.Muted
        kind == BtnKind.Ghost -> Paper.Ink
        else -> Paper.OnAccent
    }
    val small = size == BtnSize.Small
    val icon = size == BtnSize.Icon
    val chassisHeight = if (small) 42.dp else 48.dp
    val textInset = if (small) 14.dp else 20.dp
    Box(modifier.padding(end = 4.dp, bottom = 4.dp)) {
        Box(
            Modifier
                .matchParentSize()
                .graphicsLayer {
                    translationX = 4.dp.toPx()
                    translationY = 4.dp.toPx()
                }
                .background(Paper.Shadow, RectangleShape),
        )
        Box(
            modifier = Modifier
                .then(if (icon) Modifier.size(48.dp) else Modifier.defaultMinSize(minHeight = chassisHeight))
                .clip(RectangleShape)
                .background(chassis, RectangleShape)
                .clickable(interaction, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
                .semantics { if (contentDescription != null) this.contentDescription = contentDescription },
            contentAlignment = Alignment.Center,
        ) {
            Box(
                Modifier
                    // matchParentSize, not fillMaxSize: in an unbounded column the plate has no
                    // height of its own and the label lands ink-on-ink on the chassis.
                    .matchParentSize()
                    .background(plate, RoundedCornerShape(Paper.radius))
                    .border(2.dp, chassis, RoundedCornerShape(Paper.radius))
                    .graphicsLayer {
                        translationX = (2 * press).dp.toPx()
                        translationY = (2 * press).dp.toPx()
                    },
            )
            Text(
                text = text,
                color = textColor,
                fontSize = if (icon) 20.sp else 15.5.sp,
                fontWeight = FontWeight.Black,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
                modifier = Modifier
                    .padding(horizontal = if (icon) 0.dp else textInset)
                    .graphicsLayer {
                        translationX = (2 * press).dp.toPx()
                        translationY = (2 * press).dp.toPx()
                    },
            )
        }
    }
}

/** Small sand pill; [accent] renders it in terracotta. */
@Composable
fun Pill(text: String, accent: Boolean = false) {
    val shape = RoundedCornerShape(2.dp)
    Row(
        Modifier
            .clip(shape)
            .background(if (accent) Paper.TerraInk else Paper.Sand)
            .border(Paper.border, Paper.Ink, shape)
            .padding(horizontal = 10.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text,
            color = if (accent) Paper.Paper else Paper.Ink,
            fontSize = 13.sp,
            fontWeight = FontWeight.ExtraBold,
            maxLines = 1,
        )
    }
}

/** Sand tray with a terracotta island that slides x+width in 220 ms. */
@Composable
fun Segmented(
    options: List<String>,
    selected: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (options.isEmpty()) return
    val shape = RoundedCornerShape(2.dp)
    val inset = 2.dp
    val height = 44.dp
    val interactions = remember(options.size) { List(options.size) { MutableInteractionSource() } }
    val spec: AnimationSpec<Dp> = if (LocalReduceMotion.current) snap() else tween(220, easing = Overshoot)
    BoxWithConstraints(modifier.padding(end = 4.dp, bottom = 4.dp)) {
        val index = selected.coerceIn(0, options.lastIndex)
        val slot = (maxWidth - inset * 2) / options.size
        val islandX by animateDpAsState(inset + slot * index, spec, label = "islandX")
        val islandW by animateDpAsState(slot, spec, label = "islandW")
        Box(
            Modifier
                .matchParentSize()
                .graphicsLayer {
                    translationX = 4.dp.toPx()
                    translationY = 4.dp.toPx()
                }
                .background(Paper.Shadow, shape),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(height)
                .clip(shape)
                .background(Paper.Sand)
                .border(Paper.border, Paper.Border, shape),
        ) {
            Box(
                Modifier
                    .offset(islandX, inset)
                    .width(islandW)
                    .height(height - inset * 2)
                    .background(Paper.TerraInk, shape),
            )
            Row(Modifier.fillMaxSize()) {
                options.forEachIndexed { i, option ->
                    val active = i == index
                    Box(
                        Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .selectable(
                                selected = active,
                                interactionSource = interactions[i],
                                indication = null,
                                role = Role.Tab,
                            ) { onSelect(i) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = option,
                            color = if (active) Paper.OnAccent else Paper.Ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}

/** Centered emoji, title, muted line and optional ghost action. */
@Composable
fun EmptyState(
    emoji: String,
    title: String,
    line: String,
    action: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(emoji, color = Paper.Ink, fontSize = 34.sp)
        Spacer(Modifier.height(10.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.headlineSmall,
            color = Paper.Ink,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = line,
            style = MaterialTheme.typography.bodyMedium,
            color = Paper.Muted,
            textAlign = TextAlign.Center,
        )
        if (action != null && onAction != null) {
            Spacer(Modifier.height(18.dp))
            PaperButton(action, onAction, BtnKind.Ghost)
        }
    }
}

/** 50 dp text field: cream fill, ink border, terracotta border while focused. */
@Composable
fun PaperInput(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    keyboard: KeyboardType = KeyboardType.Text,
    password: Boolean = false,
    singleLine: Boolean = true,
) {
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val shape = RoundedCornerShape(Paper.radius)
    Column(modifier) {
        Text(
            text = label.uppercase(),
            fontSize = 12.5f.sp,
            fontWeight = FontWeight.ExtraBold,
            letterSpacing = 1.2.sp,
            color = Paper.Muted,
            modifier = Modifier.padding(start = 2.dp, bottom = 6.dp),
        )
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 50.dp)
                .clip(shape)
                .background(Paper.Cream)
                .border(Paper.border, if (focused) Paper.Terra else Paper.Ink, shape)
                .padding(horizontal = 14.dp, vertical = 15.dp),
            textStyle = TextStyle(color = Paper.Ink, fontSize = 16.sp, fontWeight = FontWeight.SemiBold),
            keyboardOptions = KeyboardOptions(keyboardType = keyboard),
            singleLine = singleLine,
            visualTransformation = if (password) PasswordVisualTransformation() else VisualTransformation.None,
            interactionSource = interaction,
            cursorBrush = SolidColor(Paper.Ink),
        )
    }
}

/** Room the fixed tab bar takes, plus the gesture inset when the window goes edge to edge. */
@Composable
fun tabBarRoom(): Dp = 70.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()

/** 44 dp touch target with the 28 dp paper check inside it. */
@Composable
fun PaperCheck(checked: Boolean, modifier: Modifier = Modifier, onCheckedChange: (Boolean) -> Unit) {
    val interaction = remember { MutableInteractionSource() }
    val press = pressProgress(interaction, true)
    Box(
        modifier
            .size(44.dp)
            .clickable(interaction, indication = null, role = Role.Checkbox) { onCheckedChange(!checked) }
            .semantics { contentDescription = if (checked) "✓" else "" },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .size(28.dp)
                .graphicsLayer {
                    translationX = (press * 2).dp.toPx()
                    translationY = (press * 2).dp.toPx()
                }
                .clip(CircleShape)
                .background(if (checked) Paper.Sage else Paper.Paper)
                .border(Paper.border, Paper.Ink, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) {
                Text(
                    text = "✓",
                    color = if (Paper.isDark) Paper.OnAccent else Paper.Paper,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Black,
                )
            }
        }
    }
}

/** 1 dp separator: ink at 14 %, never a grey line. */
@Composable
fun Hairline(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(1.dp).background(Paper.Ink.copy(alpha = 0.14f)))
}

/** Bottom sheet in paper: flat scrim, 6 dp top corners, ink drag handle. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PaperSheet(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(
        onDismissRequest = onClose,
        containerColor = Paper.Paper,
        contentColor = Paper.Ink,
        scrimColor = Paper.Shadow.copy(alpha = 0.45f),
        tonalElevation = 0.dp,
        shape = RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp),
        dragHandle = {
            Box(
                Modifier
                    .padding(vertical = 10.dp)
                    .size(width = 44.dp, height = 4.dp)
                    .background(Paper.Ink),
            )
        },
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.headlineLarge,
            color = Paper.Ink,
            modifier = Modifier.padding(horizontal = 22.dp),
        )
        Spacer(Modifier.height(8.dp))
        content()
    }
}

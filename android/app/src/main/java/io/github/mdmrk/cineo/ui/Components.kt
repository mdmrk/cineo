package io.github.mdmrk.cineo.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.sp
import io.github.mdmrk.cineo.R
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val PRESSED_SCALE = 0.95f

fun Modifier.pressable(interaction: MutableInteractionSource, onClick: () -> Unit): Modifier =
    this.focusRing() then PressScaleElement(interaction).clickable(interactionSource = interaction, indication = null, onClick = onClick)

private data class PressScaleElement(val interaction: InteractionSource) : ModifierNodeElement<PressScaleNode>() {
    override fun create() = PressScaleNode(interaction)

    override fun update(node: PressScaleNode) = node.follow(interaction)
}

private class PressScaleNode(private var interaction: InteractionSource) : Modifier.Node(), LayoutModifierNode {
    private val scale = Animatable(1f)
    private var watching: Job? = null

    override fun onAttach() = watch()

    fun follow(interaction: InteractionSource) {
        if (interaction == this.interaction) return
        this.interaction = interaction
        if (isAttached) watch()
    }

    private fun watch() {
        watching?.cancel()
        watching = coroutineScope.launch {
            scale.snapTo(1f)
            val presses = mutableListOf<PressInteraction.Press>()
            interaction.interactions.collect { change ->
                when (change) {
                    is PressInteraction.Press -> presses.add(change)
                    is PressInteraction.Release -> presses.remove(change.press)
                    is PressInteraction.Cancel -> presses.remove(change.press)
                }
                val target = if (presses.isEmpty()) 1f else PRESSED_SCALE
                launch { scale.animateTo(target) }
            }
        }
    }

    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val placeable = measurable.measure(constraints)
        return layout(placeable.width, placeable.height) {
            placeable.placeWithLayer(0, 0) {
                scaleX = scale.value
                scaleY = scale.value
            }
        }
    }
}

@Composable
fun Chip(label: String, selected: Boolean, onClick: () -> Unit) {
    Text(
        label,
        style = MaterialTheme.typography.bodyMedium,
        color = if (selected) Brand.Background else Brand.Text,
        maxLines = 1,
        modifier = Modifier
            .clip(Brand.Shape)
            .background(if (selected) Brand.TextBright else Brand.Surface)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .heightIn(min = ChipHeight)
            .wrapContentHeight(Alignment.CenterVertically)
            .padding(horizontal = 12.dp),
    )
}

private val ChipHeight = 36.dp

@Composable
fun PrimaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    Button(
        onClick = onClick,
        modifier = modifier.focusRing(),
        enabled = enabled,
        shape = Brand.Shape,
        colors = ButtonDefaults.buttonColors(containerColor = Brand.Accent, contentColor = Brand.OnAccent),
        content = content,
    )
}

@Composable
fun SecondaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    ink: Color = Brand.TextBright,
    contentPadding: PaddingValues = ButtonDefaults.ContentPadding,
    content: @Composable RowScope.() -> Unit,
) {
    Button(
        onClick = onClick,
        modifier = modifier.focusRing(),
        enabled = enabled,
        shape = Brand.Shape,
        colors = ButtonDefaults.buttonColors(containerColor = Brand.Surface, contentColor = ink),
        contentPadding = contentPadding,
        content = content,
    )
}

@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    trailing: String? = null,
    inset: Dp = 16.dp,
    action: (@Composable () -> Unit)? = null,
) {
    Column(modifier.padding(horizontal = inset), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                title,
                style = SectionStyle,
                color = Brand.TextBright,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (trailing != null) {
                Text(
                    trailing,
                    style = MaterialTheme.typography.labelSmall,
                    color = Brand.TextFaint,
                    maxLines = 1,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            action?.invoke()
        }
        HorizontalDivider(color = Brand.Rule)
    }
}

private val SectionStyle @Composable get() = MaterialTheme.typography.titleMedium.copy(fontSize = 16.sp)

val PageTitleStyle @Composable get() = MaterialTheme.typography.headlineSmall

@Composable
fun Rating(rating: String, style: TextStyle, color: Color) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        CineoIcon(Icon.STAR, filled = true, tint = Brand.Accent, size = style.fontSize)
        Text(stringResource(R.string.imdb_rating, rating), style = style, color = color)
    }
}

@Composable
fun CineoField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    leading: Icon? = null,
    trailing: (@Composable () -> Unit)? = null,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val focus = LocalFocusManager.current
    val exits = if (!LocalTv.current) Modifier else Modifier.focusRing().onPreviewKeyEvent { event ->
        val exit = fieldExit(event.nativeKeyEvent.keyCode, value.isEmpty()) ?: return@onPreviewKeyEvent false
        if (event.type == KeyEventType.KeyDown) focus.moveFocus(exit)
        true
    }
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.then(exits),
        singleLine = true,
        shape = Brand.Shape,
        placeholder = { Text(placeholder, color = Brand.TextFaint, maxLines = 1) },
        leadingIcon = leading?.let { { CineoIcon(it, tint = Brand.TextDim) } },
        trailingIcon = trailing,
        textStyle = MaterialTheme.typography.bodyLarge,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = Brand.Surface,
            unfocusedContainerColor = Brand.Panel,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            cursorColor = Brand.Accent,
            focusedTextColor = Brand.TextBright,
            unfocusedTextColor = Brand.TextBright,
        ),
    )
}

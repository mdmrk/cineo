package io.github.mdmrk.cineo.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val PRESSED_SCALE = 0.95f

fun Modifier.pressable(interaction: MutableInteractionSource, onClick: () -> Unit): Modifier =
    this then PressScaleElement(interaction).clickable(interactionSource = interaction, indication = null, onClick = onClick)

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
    FilterChip(
        selected = selected,
        onClick = onClick,
        label = { Text(label) },
        colors = FilterChipDefaults.filterChipColors(
            selectedContainerColor = Brand.Accent,
            selectedLabelColor = Brand.OnAccent,
        ),
    )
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
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier,
        singleLine = true,
        shape = RoundedCornerShape(12.dp),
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

package io.github.mdmrk.cineo.ui

import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.view.KeyEvent
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusEventModifierNode
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.FocusState
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

val LocalTv = staticCompositionLocalOf { false }

internal val TvEdgeX = 48.dp
internal val TvEdgeY = 27.dp
private val RingWidth = 3.dp

fun isTv(uiMode: Int, leanback: Boolean): Boolean =
    leanback || uiMode and Configuration.UI_MODE_TYPE_MASK == Configuration.UI_MODE_TYPE_TELEVISION

fun isTv(context: Context): Boolean =
    isTv(context.resources.configuration.uiMode, context.packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK))

internal class FocusMemory(private val last: MutableState<String?>, restoring: Boolean) {
    private var restore by mutableStateOf(last.value.takeIf { restoring })

    val restoring get() = restore != null

    fun wants(key: String) = restore == key

    fun focused(key: String) {
        last.value = key
        restore = null
    }
}

@Composable
internal fun rememberFocusMemory(first: String? = null): FocusMemory {
    val tv = LocalTv.current
    val last = rememberSaveable { mutableStateOf(first) }
    return remember(last) { FocusMemory(last, restoring = tv) }
}

@Composable
internal fun rememberRequester(memory: FocusMemory, key: String): FocusRequester {
    val requester = remember { FocusRequester() }
    if (memory.wants(key)) LaunchedEffect(Unit) { requester.requestFocus() }
    return requester
}

internal fun Modifier.keepFocus(memory: FocusMemory, key: String, requester: FocusRequester): Modifier =
    this.focusRequester(requester).onFocusChanged { if (it.hasFocus) memory.focused(key) }

@Composable
internal fun screenEdge(): PaddingValues =
    if (LocalTv.current) PaddingValues(horizontal = TvEdgeX, vertical = TvEdgeY) else PaddingValues(0.dp)

internal enum class PlayerKey { SEEK_BACK, SEEK_FORWARD, TOGGLE, SHOW, HIDE }

internal fun playerKey(code: Int, controls: Boolean, seeking: Boolean): PlayerKey? = when (code) {
    KeyEvent.KEYCODE_DPAD_LEFT -> PlayerKey.SEEK_BACK.takeIf { seeking || !controls }
    KeyEvent.KEYCODE_DPAD_RIGHT -> PlayerKey.SEEK_FORWARD.takeIf { seeking || !controls }
    KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER ->
        PlayerKey.TOGGLE.takeIf { !controls }
    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN -> PlayerKey.SHOW.takeIf { !controls }
    KeyEvent.KEYCODE_BACK -> PlayerKey.HIDE.takeIf { controls }
    else -> null
}

internal fun fieldExit(code: Int, empty: Boolean): FocusDirection? = when (code) {
    KeyEvent.KEYCODE_DPAD_UP -> FocusDirection.Up
    KeyEvent.KEYCODE_DPAD_DOWN -> FocusDirection.Down
    KeyEvent.KEYCODE_DPAD_LEFT -> FocusDirection.Left.takeIf { empty }
    KeyEvent.KEYCODE_DPAD_RIGHT -> FocusDirection.Right.takeIf { empty }
    else -> null
}

fun Modifier.focusRing(): Modifier = this then FocusRingElement

private data object FocusRingElement : ModifierNodeElement<FocusRingNode>() {
    override fun create() = FocusRingNode()

    override fun update(node: FocusRingNode) = Unit
}

private class FocusRingNode :
    Modifier.Node(),
    FocusEventModifierNode,
    DrawModifierNode,
    CompositionLocalConsumerModifierNode {
    private var focused = false

    override fun onFocusEvent(focusState: FocusState) {
        if (focused == focusState.isFocused) return
        focused = focusState.isFocused
        invalidateDraw()
    }

    override fun ContentDrawScope.draw() {
        drawContent()
        if (focused && currentValueOf(LocalTv)) drawRing()
    }
}

internal object TvIndication : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = TvIndicationNode(interactionSource)

    override fun equals(other: Any?) = other === this

    override fun hashCode() = System.identityHashCode(this)
}

private class TvIndicationNode(private val interactions: InteractionSource) : Modifier.Node(), DrawModifierNode {
    private var focused = false

    override fun onAttach() {
        coroutineScope.launch {
            interactions.interactions.collect { change ->
                when (change) {
                    is FocusInteraction.Focus -> focused = true
                    is FocusInteraction.Unfocus -> focused = false
                    else -> return@collect
                }
                invalidateDraw()
            }
        }
    }

    override fun ContentDrawScope.draw() {
        drawContent()
        if (focused) drawRing()
    }
}

private fun ContentDrawScope.drawRing() {
    val stroke = RingWidth.toPx()
    drawRoundRect(
        Brand.TextBright,
        topLeft = Offset(stroke / 2, stroke / 2),
        size = Size(size.width - stroke, size.height - stroke),
        cornerRadius = CornerRadius(Brand.Radius.toPx()),
        style = Stroke(stroke),
    )
}

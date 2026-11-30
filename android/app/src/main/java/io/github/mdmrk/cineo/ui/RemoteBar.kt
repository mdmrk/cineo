package io.github.mdmrk.cineo.ui

import android.os.SystemClock
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.NowPlayingView
import io.github.mdmrk.cineo.rust.RemoteCommandView
import io.github.mdmrk.cineo.rust.RemoteFailure
import io.github.mdmrk.cineo.rust.RemotePeerView
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val BAR_TICK_MS = 1000L
private val BarCorner = 16.dp
private val BarShape = RoundedCornerShape(BarCorner)
private const val SHEET_FADE_UNTIL = 0.25f
private const val SHEET_FLING_VELOCITY = 1000f
private const val SHEET_OPEN_AT = 0.3f
private val SheetSpring = spring<Float>(stiffness = Spring.StiffnessMediumLow)
private const val PLAY_OPTICAL_EM = 0.05f

@Stable
class RemoteSheet(open: Boolean) {
    internal val shown = Animatable(if (open) 1f else 0f)
    internal var from by mutableStateOf<Rect?>(null)
    val visible by derivedStateOf { shown.value > 0f }
}

@Composable
fun rememberRemoteSheet(open: Boolean): RemoteSheet {
    val sheet = remember { RemoteSheet(open) }
    LaunchedEffect(open) { sheet.shown.animateTo(if (open) 1f else 0f, SheetSpring) }
    return sheet
}

fun Modifier.remoteSheet(sheet: RemoteSheet): Modifier = graphicsLayer {
    val shown = sheet.shown.value
    val from = sheet.from ?: Rect(0f, size.height, size.width, size.height)
    val top = lerp(from.top, 0f, shown)
    translationY = top
    alpha = (shown / SHEET_FADE_UNTIL).coerceIn(0f, 1f)
    clip = true
    shape = SheetShape(
        lerp(from.left, 0f, shown),
        lerp(from.right, size.width, shown),
        lerp(from.bottom, size.height, shown) - top,
        lerp(BarCorner.toPx(), 0f, shown),
    )
}

private fun lerp(start: Float, stop: Float, fraction: Float): Float = start + (stop - start) * fraction

private class SheetShape(val left: Float, val right: Float, val height: Float, val radius: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        Outline.Rounded(RoundRect(left, 0f, right, height, CornerRadius(radius)))
}

private data class BarState(val peer: RemotePeerView, val playing: NowPlayingView, val fetchedAtMs: Long)

@Composable
fun RemoteBar(peer: RemotePeerView?, cineo: Cineo, sheet: RemoteSheet, onOpen: () -> Unit) {
    val context = LocalContext.current
    var playing by remember(peer) { mutableStateOf<NowPlayingView?>(null) }
    var fetchedAtMs by remember(peer) { mutableLongStateOf(0L) }
    val tick = remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    val scope = rememberCoroutineScope()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(peer) {
        if (peer == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            var polls = BarPolls()
            while (true) {
                if (localNetworkAllowed(context)) {
                    try {
                        playing = cineo.remoteSend(null).playing
                        fetchedAtMs = SystemClock.elapsedRealtime()
                        polls = polls.answered(playing != null)
                    } catch (e: RemoteFailure) {
                        polls = polls.failed()
                        if (!polls.keepsShowing) playing = null
                    }
                } else {
                    playing = null
                }
                delay(polls.delayMs)
            }
        }
    }
    val moving = playing?.let { !it.paused && !it.loading } == true
    LaunchedEffect(moving) {
        while (moving) {
            tick.longValue = SystemClock.elapsedRealtime()
            delay(BAR_TICK_MS)
        }
    }
    val shown = if (peer != null) playing?.let { BarState(peer, it, fetchedAtMs) } else null
    AnimatedContent(
        targetState = shown,
        contentKey = { it != null },
        transitionSpec = {
            (fadeIn(tween(220)) + slideInVertically(tween(260)) { it / 2 }) togetherWith
                (fadeOut(tween(160)) + slideOutVertically(tween(200)) { it / 2 }) using
                SizeTransform(clip = false)
        },
        label = "remote-bar",
    ) { state ->
        if (state == null) return@AnimatedContent
        BarCard(
            state = state,
            sheet = sheet,
            nowMs = { tick.longValue },
            onOpen = onOpen,
            onToggle = {
                val now = state.playing
                playing = now.copy(paused = !now.paused)
                fetchedAtMs = SystemClock.elapsedRealtime()
                scope.launch {
                    try {
                        playing = cineo.remoteSend(RemoteCommandView.Pause(!now.paused)).playing?.copy(paused = !now.paused)
                    } catch (e: RemoteFailure) {
                        playing = now
                    }
                }
            },
        )
    }
}

@Composable
private fun BarCard(state: BarState, sheet: RemoteSheet, nowMs: () -> Long, onOpen: () -> Unit, onToggle: () -> Unit) {
    val now = state.playing
    val height = LocalWindowInfo.current.containerSize.height.toFloat()
    val scope = rememberCoroutineScope()
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .draggable(
                state = rememberDraggableState { delta ->
                    val travel = (sheet.from?.top ?: height).coerceAtLeast(1f)
                    scope.launch { sheet.shown.snapTo((sheet.shown.value - delta / travel).coerceIn(0f, 1f)) }
                },
                orientation = Orientation.Vertical,
                onDragStopped = { velocity ->
                    val opens = velocity < -SHEET_FLING_VELOCITY ||
                        (velocity <= SHEET_FLING_VELOCITY && sheet.shown.value > SHEET_OPEN_AT)
                    if (opens) onOpen() else sheet.shown.animateTo(0f, SheetSpring)
                },
            )
            .onGloballyPositioned { sheet.from = it.boundsInRoot() }
            .shadow(8.dp, BarShape)
            .clip(BarShape)
            .background(Brand.Surface)
            .clickable(onClick = onOpen),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(start = 10.dp, end = 4.dp, top = 8.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                Modifier.size(40.dp).clip(RoundedCornerShape(10.dp)).background(Brand.Accent.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                CineoIcon(Icon.DEVICE_DESKTOP, filled = true, tint = Brand.Accent, size = 22.sp)
            }
            Column(Modifier.weight(1f)) {
                Text(
                    now.title,
                    color = Brand.TextBright,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    stringResource(if (now.loading) R.string.remote_bar_loading else R.string.remote_bar_playing, state.peer.name),
                    color = Brand.TextDim,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = onToggle) {
                PlayPauseIcon(now.paused, Brand.TextBright)
            }
        }
        Box(
            Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, bottom = 8.dp)
                .height(3.dp)
                .clip(CircleShape)
                .background(Brand.Rule)
                .drawBehind {
                    val position = guessedPosition(now, nowMs() - state.fetchedAtMs)
                    val fraction = if (now.durationS > 0) (position / now.durationS).toFloat().coerceIn(0f, 1f) else 0f
                    drawRect(Brand.Accent, size = size.copy(width = size.width * fraction))
                },
        )
    }
}

@Composable
internal fun PlayPauseIcon(paused: Boolean, tint: Color, size: TextUnit = 24.sp) {
    AnimatedContent(
        targetState = paused,
        contentAlignment = Alignment.Center,
        transitionSpec = {
            (fadeIn(tween(150)) + scaleIn(tween(150), initialScale = 0.7f)) togetherWith
                (fadeOut(tween(120)) + scaleOut(tween(120), targetScale = 0.7f))
        },
        label = "play-pause",
    ) { showPlay ->
        CineoIcon(
            if (showPlay) Icon.PLAYER_PLAY else Icon.PLAYER_PAUSE,
            modifier = if (showPlay) Modifier.offset { IntOffset((size.toPx() * PLAY_OPTICAL_EM).roundToInt(), 0) } else Modifier,
            filled = true,
            tint = tint,
            size = size,
            label = stringResource(if (showPlay) R.string.play else R.string.pause),
        )
    }
}

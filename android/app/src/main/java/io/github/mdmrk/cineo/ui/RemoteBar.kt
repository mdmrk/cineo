package io.github.mdmrk.cineo.ui

import android.os.SystemClock
import androidx.compose.animation.core.animate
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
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
private val BarShape = RoundedCornerShape(12.dp)
private val BAR_OPEN_DRAG = 40.dp
private const val BAR_OPEN_VELOCITY = 1000f

@Composable
fun RemoteBar(peer: RemotePeerView?, cineo: Cineo, onOpen: () -> Unit) {
    if (peer == null) return
    val context = LocalContext.current
    var playing by remember(peer) { mutableStateOf<NowPlayingView?>(null) }
    var fetchedAtMs by remember(peer) { mutableLongStateOf(0L) }
    var nowMs by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    val scope = rememberCoroutineScope()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(peer) {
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
    val now = playing
    LaunchedEffect(now != null && !now.paused) {
        while (now != null && !now.paused) {
            nowMs = SystemClock.elapsedRealtime()
            delay(BAR_TICK_MS)
        }
    }
    if (now == null) return
    val open = with(LocalDensity.current) { BAR_OPEN_DRAG.toPx() }
    var dragged by remember { mutableFloatStateOf(0f) }
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .offset { IntOffset(0, dragged.roundToInt()) }
            .draggable(
                state = rememberDraggableState { delta -> dragged = (dragged + delta).coerceIn(-open * 2, 0f) },
                orientation = Orientation.Vertical,
                onDragStopped = { velocity ->
                    if (dragged < -open || velocity < -BAR_OPEN_VELOCITY) onOpen()
                    animate(dragged, 0f) { value, _ -> dragged = value }
                },
            )
            .clip(BarShape)
            .background(Brand.Surface)
            .clickable(onClick = onOpen),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(start = 14.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            CineoIcon(Icon.DEVICE_DESKTOP, tint = Brand.Accent, size = 22.sp)
            Column(Modifier.weight(1f)) {
                Text(
                    now.title,
                    color = Brand.TextBright,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    stringResource(if (now.loading) R.string.remote_bar_loading else R.string.remote_bar_playing, peer.name),
                    color = Brand.TextDim,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                )
            }
            IconButton(onClick = {
                playing = now.copy(paused = !now.paused)
                fetchedAtMs = SystemClock.elapsedRealtime()
                scope.launch {
                    try {
                        playing = cineo.remoteSend(RemoteCommandView.Pause(!now.paused)).playing?.copy(paused = !now.paused)
                    } catch (e: RemoteFailure) {
                        playing = now
                    }
                }
            }) {
                CineoIcon(
                    if (now.paused) Icon.PLAYER_PLAY else Icon.PLAYER_PAUSE,
                    filled = true,
                    tint = Brand.TextBright,
                    label = stringResource(if (now.paused) R.string.play else R.string.pause),
                )
            }
        }
        val position = guessedPosition(now, nowMs - fetchedAtMs)
        val fraction = if (now.durationS > 0) (position / now.durationS).toFloat().coerceIn(0f, 1f) else 0f
        Box(Modifier.fillMaxWidth().height(2.dp).background(Brand.Rule)) {
            Box(Modifier.fillMaxWidth(fraction).height(2.dp).background(Brand.Accent))
        }
    }
}

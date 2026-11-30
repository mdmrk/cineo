package io.github.mdmrk.cineo.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.app.ActivityCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.ComputerView
import io.github.mdmrk.cineo.rust.NowPlayingView
import io.github.mdmrk.cineo.rust.RemoteCommandView
import io.github.mdmrk.cineo.rust.RemoteFailure
import io.github.mdmrk.cineo.rust.RemotePeerView
import io.github.mdmrk.cineo.rust.RemoteStatusView
import io.github.mdmrk.cineo.rust.RemoteTrackView
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val POLL_MS = 1000L
private const val SETTLE_MS = 400L
private const val TICK_MS = 250L
private const val VOLUME_STEP = 5.0
private const val SEEK_STEP_S = 10.0
private const val DELAY_STEP_S = 0.1
private val PULL_TO_CLOSE = 120.dp
private const val PULL_CLOSE_VELOCITY = 1500f
private val SPEEDS = listOf(0.5, 0.75, 1.0, 1.25, 1.5, 2.0)
private val PickerPadding = PaddingValues(start = 14.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)

@Composable
fun RemoteScreen(peer: RemotePeerView, computers: List<ComputerView>, cineo: Cineo, onBack: () -> Unit) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(localNetworkAllowed(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = localNetworkAllowed(context)
        onPauseOrDispose {}
    }
    var status by remember { mutableStateOf<RemoteStatusView?>(null) }
    var failure by remember { mutableStateOf<RemoteFailure?>(null) }
    var fetchedAtMs by remember { mutableLongStateOf(0L) }
    var nowMs by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    var pending by remember { mutableStateOf(emptyList<Expected>()) }
    val scope = rememberCoroutineScope()
    val refresh: suspend (RemoteCommandView?) -> Unit = { command ->
        try {
            val fresh = cineo.remoteSend(command)
            val now = SystemClock.elapsedRealtime()
            status = fresh
            fetchedAtMs = now
            pending = stillExpected(pending, fresh.playing, now)
            failure = null
        } catch (e: RemoteFailure) {
            failure = e
        }
    }
    val fresh = status?.playing
    val shown = fresh?.withExpected(pending)
    val position = when {
        shown == null -> 0.0
        pending.any { it.command is RemoteCommandView.SeekTo } -> shown.positionS
        else -> guessedPosition(shown, nowMs - fetchedAtMs)
    }
    val send = { command: RemoteCommandView ->
        if (shown != null) {
            pending = pending + Expected(absolute(command, shown.copy(positionS = position)), SystemClock.elapsedRealtime() + EXPECT_MS)
        }
        scope.launch {
            refresh(command)
            delay(SETTLE_MS)
            refresh(null)
        }
        Unit
    }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(allowed, peer) {
        if (!allowed) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                refresh(null)
                delay(POLL_MS)
            }
        }
    }
    val moving = shown != null && !shown.paused && !shown.loading
    LaunchedEffect(moving) {
        while (moving) {
            nowMs = SystemClock.elapsedRealtime()
            delay(TICK_MS)
        }
    }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val volumeKeys = Modifier.onPreviewKeyEvent { event ->
        val step = when (event.key) {
            Key.VolumeUp -> VOLUME_STEP
            Key.VolumeDown -> -VOLUME_STEP
            else -> return@onPreviewKeyEvent false
        }
        val playing = shown ?: return@onPreviewKeyEvent false
        if (event.type == KeyEventType.KeyDown) {
            val from = if (playing.muted) 0.0 else playing.volume
            send(RemoteCommandView.Volume((from + step).coerceIn(0.0, 100.0)))
        }
        true
    }
    val closeAt = with(LocalDensity.current) { PULL_TO_CLOSE.toPx() }
    val close by rememberUpdatedState(onBack)
    var pulled by remember { mutableFloatStateOf(0f) }
    val pull = remember {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (pulled <= 0f || available.y >= 0f) return Offset.Zero
                val used = available.y.coerceAtLeast(-pulled)
                pulled += used
                return Offset(0f, used)
            }

            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (available.y <= 0f || source != NestedScrollSource.UserInput) return Offset.Zero
                pulled += available.y
                return Offset(0f, available.y)
            }

            override suspend fun onPreFling(available: Velocity): Velocity {
                if (pulled <= 0f) return Velocity.Zero
                if (pulled > closeAt || available.y > PULL_CLOSE_VELOCITY) {
                    close()
                } else {
                    animate(pulled, 0f) { value, _ -> pulled = value }
                }
                return available
            }
        }
    }
    Column(
        Modifier
            .fillMaxSize()
            .offset { IntOffset(0, pulled.roundToInt()) }
            .background(Brand.Background)
            .safeDrawingPadding()
            .nestedScroll(pull)
            .focusRequester(focus)
            .then(volumeKeys)
            .focusable(),
    ) {
        Box(Modifier.fillMaxWidth().padding(8.dp), contentAlignment = Alignment.Center) {
            IconButton(onClick = onBack, modifier = Modifier.align(Alignment.CenterStart)) {
                CineoIcon(Icon.CHEVRON_DOWN, tint = Brand.TextBright, label = stringResource(R.string.back))
            }
            Box(Modifier.padding(horizontal = 48.dp)) {
                ComputerPicker(peer, computers) { cineo.remoteChoose(it.choice) }
            }
        }
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            when {
                !allowed -> LocalNetworkNeeded { allowed = it }
                failure != null && status == null -> Message(Icon.ALERT_CIRCLE, failureText(failure!!))
                status == null -> Message(Icon.DEVICE_DESKTOP, stringResource(R.string.remote_connecting))
                shown == null -> {
                    failure?.let { Warning(failureText(it)) }
                    Message(Icon.DEVICE_DESKTOP, stringResource(R.string.remote_nothing))
                }
                shown.loading -> {
                    failure?.let { Warning(failureText(it)) }
                    Loading(shown.title, peer.name) { send(RemoteCommandView.Stop) }
                }
                else -> {
                    failure?.let { Warning(failureText(it)) }
                    Playing(shown, position, send)
                }
            }
        }
    }
}

@Composable
private fun ComputerPicker(peer: RemotePeerView, computers: List<ComputerView>, onChoose: (ComputerView) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val several = computers.size > 1
    Box {
        Row(
            Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(enabled = several) { open = true }
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            CineoIcon(Icon.DEVICE_DESKTOP, tint = Brand.Accent, size = 20.sp)
            Text(
                peer.name,
                color = Brand.TextBright,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (several) CineoIcon(Icon.CHEVRON_DOWN, tint = Brand.TextDim, size = 18.sp)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            computers.forEach { computer ->
                DropdownMenuItem(
                    text = { Text(computer.name, maxLines = 1) },
                    leadingIcon = {
                        Box(Modifier.size(20.dp)) {
                            if (computer.active) CineoIcon(Icon.CHECK, tint = Brand.Accent, size = 20.sp)
                        }
                    },
                    onClick = {
                        open = false
                        if (!computer.active) onChoose(computer)
                    },
                )
            }
        }
    }
}

@Composable
private fun Loading(title: String, computer: String, onStop: () -> Unit) {
    val pulse = rememberInfiniteTransition(label = "remote-loading")
    val alpha by pulse.animateFloat(
        initialValue = 0.35f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Reverse),
        label = "alpha",
    )
    Column(
        Modifier.fillMaxWidth().padding(top = 64.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        CineoIcon(Icon.DEVICE_DESKTOP, tint = Brand.Accent, size = 56.sp, modifier = Modifier.alpha(alpha))
        Text(
            title,
            color = Brand.TextBright,
            style = MaterialTheme.typography.titleLarge,
            textAlign = TextAlign.Center,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            stringResource(R.string.remote_bar_loading, computer),
            color = Brand.TextDim,
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        StopButton(onStop)
    }
}

@Composable
private fun StopButton(onStop: () -> Unit) {
    OutlinedButton(
        onClick = onStop,
        border = BorderStroke(1.dp, Brand.Danger.copy(alpha = 0.6f)),
    ) {
        CineoIcon(Icon.PLAYER_STOP, filled = true, tint = Brand.Danger, size = 18.sp)
        Text(stringResource(R.string.remote_stop), color = Brand.Danger, modifier = Modifier.padding(start = 8.dp))
    }
}

@Composable
private fun Message(icon: Icon, text: String) {
    Column(
        Modifier.fillMaxWidth().padding(top = 64.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        CineoIcon(icon, tint = Brand.TextDim, size = 56.sp)
        Text(text, color = Brand.TextDim, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
    }
}

@Composable
private fun Warning(text: String) {
    Text(text, color = Brand.Warning, style = MaterialTheme.typography.bodySmall, textAlign = TextAlign.Center)
}

@Composable
private fun LocalNetworkNeeded(onAllowed: (Boolean) -> Unit) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    var refused by remember { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        refused = !granted
        onAllowed(granted)
    }
    LaunchedEffect(Unit) { ask.launch(LOCAL_NETWORK) }
    Message(Icon.WORLD, stringResource(R.string.remote_local_network))
    TextButton(onClick = {
        if (refused && activity != null && !ActivityCompat.shouldShowRequestPermissionRationale(activity, LOCAL_NETWORK)) {
            context.startActivity(
                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)),
            )
        } else {
            ask.launch(LOCAL_NETWORK)
        }
    }) { Text(stringResource(R.string.private_network_allow), color = Brand.Accent) }
}

@Composable
private fun failureText(failure: RemoteFailure): String = remoteFailureText(LocalContext.current, failure)

internal fun remoteFailureText(context: Context, failure: RemoteFailure): String = when (failure) {
    is RemoteFailure.Rejected -> context.getString(R.string.remote_failed_rejected, failure.status.toInt())
    else -> context.getString(
        when (failure) {
            is RemoteFailure.WrongKey -> R.string.remote_failed_key
            is RemoteFailure.Clock -> R.string.remote_failed_clock
            is RemoteFailure.Unreadable, is RemoteFailure.Invalid -> R.string.remote_failed_unreadable
            else -> R.string.remote_failed_unreachable
        },
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Playing(playing: NowPlayingView, playedS: Double, send: (RemoteCommandView) -> Unit) {
    var seeking by remember { mutableStateOf<Float?>(null) }
    var volume by remember { mutableStateOf<Float?>(null) }
    val step = SEEK_STEP_S.toInt()
    Text(
        playing.title,
        color = Brand.TextBright,
        style = MaterialTheme.typography.titleLarge,
        textAlign = TextAlign.Center,
        maxLines = 3,
        overflow = TextOverflow.Ellipsis,
    )
    Column(Modifier.fillMaxWidth().widthIn(max = 560.dp)) {
        val position = seeking ?: playedS.toFloat()
        SeekBar(
            position = position,
            duration = playing.durationS.toFloat().coerceAtLeast(0f),
            cached = emptyList(),
            onDrag = { seeking = it },
            onDone = {
                seeking?.let { target -> send(RemoteCommandView.SeekTo(target.toDouble())) }
                seeking = null
            },
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(clock(position.toDouble()), color = Brand.TextBright, style = MaterialTheme.typography.labelMedium)
            Text(clock(playing.durationS), color = Brand.TextDim, style = MaterialTheme.typography.labelMedium)
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(32.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { send(RemoteCommandView.SeekBy(-SEEK_STEP_S)) }, modifier = Modifier.size(56.dp)) {
            CineoIcon(Icon.REWIND_BACKWARD_10, tint = Brand.TextBright, size = 36.sp, label = pluralStringResource(R.plurals.seek_back, step, step))
        }
        IconButton(
            onClick = { send(RemoteCommandView.Pause(!playing.paused)) },
            modifier = Modifier.size(80.dp).clip(CircleShape).background(Brand.Accent),
        ) {
            PlayPauseIcon(playing.paused, Brand.OnAccent, 40.sp)
        }
        IconButton(onClick = { send(RemoteCommandView.SeekBy(SEEK_STEP_S)) }, modifier = Modifier.size(56.dp)) {
            CineoIcon(Icon.REWIND_FORWARD_10, tint = Brand.TextBright, size = 36.sp, label = pluralStringResource(R.plurals.seek_forward, step, step))
        }
    }
    Row(
        Modifier.fillMaxWidth().widthIn(max = 560.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        val muted = playing.muted
        IconButton(onClick = { send(RemoteCommandView.Mute(!muted)) }) {
            CineoIcon(
                if (muted || playing.volume <= 0.0) Icon.VOLUME_OFF else Icon.VOLUME,
                tint = Brand.TextBright,
                label = stringResource(if (muted) R.string.remote_unmute else R.string.remote_mute),
            )
        }
        val slider = remember { SliderState(0f, trackRange = 0f..100f) }
        slider.value = volume ?: if (muted) 0f else playing.volume.toFloat()
        Slider(
            state = slider,
            onValueChange = { volume = it },
            onValueChangeFinished = {
                volume?.let { target -> send(RemoteCommandView.Volume(target.roundToInt().toDouble())) }
                volume = null
            },
            modifier = Modifier.weight(1f),
            colors = SliderDefaults.colors(thumbColor = Brand.Accent, activeTrackColor = Brand.Accent),
        )
        IconButton(onClick = { send(RemoteCommandView.Fullscreen(!playing.fullscreen)) }) {
            CineoIcon(
                if (playing.fullscreen) Icon.MINIMIZE else Icon.MAXIMIZE,
                tint = Brand.TextBright,
                label = stringResource(if (playing.fullscreen) R.string.remote_exit_fullscreen else R.string.remote_fullscreen),
            )
        }
    }
    FlowRow(
        Modifier.fillMaxWidth().widthIn(max = 560.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        TrackPicker(
            label = stringResource(R.string.player_audio),
            icon = Icon.LANGUAGE,
            tracks = playing.audio,
            offLabel = null,
            onPick = { send(RemoteCommandView.Audio(it)) },
        )
        TrackPicker(
            label = stringResource(R.string.player_subtitles),
            icon = Icon.BADGE_CC,
            tracks = playing.subtitles,
            offLabel = stringResource(R.string.subtitles_off),
            onPick = { send(RemoteCommandView.Subtitle(it)) },
        )
        SpeedPicker(playing.speed) { send(RemoteCommandView.Speed(it)) }
    }
    if (playing.subtitles.any { it.selected }) {
        SubtitleDelay(playing.subtitleDelayS) { send(RemoteCommandView.SubtitleDelay(it)) }
    }
    Spacer(Modifier.height(8.dp))
    StopButton { send(RemoteCommandView.Stop) }
}

@Composable
private fun TrackPicker(
    label: String,
    icon: Icon,
    tracks: List<RemoteTrackView>,
    offLabel: String?,
    onPick: (Long?) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val choices = buildList {
        if (offLabel != null) add(Triple(offLabel, tracks.none { it.selected }, null as Long?))
        tracks.forEach { track ->
            add(Triple(track.label ?: stringResource(R.string.track, track.number.toInt()), track.selected, track.id))
        }
    }
    val current = choices.firstOrNull { it.second }?.first ?: label
    Box {
        OutlinedButton(
            onClick = { open = true },
            enabled = tracks.isNotEmpty(),
            modifier = Modifier.semantics { contentDescription = "$label: $current" },
            contentPadding = PickerPadding,
        ) {
            CineoIcon(icon, tint = Brand.TextBright, size = 18.sp)
            Text(
                current,
                color = Brand.TextBright,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = 6.dp).widthIn(max = 96.dp),
            )
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            choices.forEach { (text, selected, id) ->
                DropdownMenuItem(
                    text = { Text(text, maxLines = 1) },
                    leadingIcon = {
                        Box(Modifier.size(20.dp)) {
                            if (selected) CineoIcon(Icon.CHECK, tint = Brand.Accent, size = 20.sp)
                        }
                    },
                    onClick = {
                        open = false
                        onPick(id)
                    },
                )
            }
        }
    }
}

@Composable
private fun SpeedPicker(speed: Double, onPick: (Double) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val label = @Composable { value: Double ->
        if (value == 1.0) stringResource(R.string.remote_speed_normal) else "${value}×"
    }
    Box {
        OutlinedButton(onClick = { open = true }, contentPadding = PickerPadding) {
            CineoIcon(Icon.GAUGE, tint = Brand.TextBright, size = 18.sp)
            Text(speedText(speed), color = Brand.TextBright, modifier = Modifier.padding(start = 6.dp))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            SPEEDS.forEach { value ->
                DropdownMenuItem(
                    text = { Text(label(value)) },
                    leadingIcon = {
                        Box(Modifier.size(20.dp)) {
                            if (value == speed) CineoIcon(Icon.CHECK, tint = Brand.Accent, size = 20.sp)
                        }
                    },
                    onClick = {
                        open = false
                        onPick(value)
                    },
                )
            }
        }
    }
}

internal fun speedText(speed: Double): String =
    (if (speed == speed.toLong().toDouble()) speed.toLong().toString() else speed.toString()) + "×"

@Composable
private fun SubtitleDelay(delayS: Double, onSet: (Double) -> Unit) {
    val rounded = (delayS * 10).roundToInt() / 10.0
    val title = stringResource(R.string.remote_subtitle_delay)
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(title, color = Brand.TextDim, style = MaterialTheme.typography.labelMedium)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton(
                onClick = { onSet(rounded - DELAY_STEP_S) },
                modifier = Modifier.size(48.dp).semantics { contentDescription = "$title −0.1 s" },
                contentPadding = PaddingValues(0.dp),
            ) { CineoIcon(Icon.MINUS, tint = Brand.TextBright, size = 20.sp) }
            TextButton(
                onClick = { onSet(0.0) },
                enabled = rounded != 0.0,
                modifier = Modifier.widthIn(min = 96.dp),
            ) {
                Text(
                    "%+.1f s".format(rounded),
                    color = if (rounded == 0.0) Brand.TextDim else Brand.Accent,
                    style = MaterialTheme.typography.titleMedium,
                )
            }
            OutlinedButton(
                onClick = { onSet(rounded + DELAY_STEP_S) },
                modifier = Modifier.size(48.dp).semantics { contentDescription = "$title +0.1 s" },
                contentPadding = PaddingValues(0.dp),
            ) { CineoIcon(Icon.PLUS, tint = Brand.TextBright, size = 20.sp) }
        }
    }
}

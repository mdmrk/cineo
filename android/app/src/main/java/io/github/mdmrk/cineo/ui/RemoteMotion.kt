package io.github.mdmrk.cineo.ui

import io.github.mdmrk.cineo.rust.NowPlayingView
import io.github.mdmrk.cineo.rust.RemoteCommandView
import kotlin.math.abs

internal const val MAX_GUESS_MS = 3000L
internal const val EXPECT_MS = 2000L
private const val SEEK_SETTLED_S = 2.0
private const val HIDE_AFTER_FAILURES = 3
private val BAR_DELAYS_MS = longArrayOf(2000L, 2000L, 5000L, 15000L, 30000L)
private const val BAR_IDLE_MS = 8000L

internal fun guessedPosition(playing: NowPlayingView, elapsedMs: Long): Double {
    if (playing.paused || playing.loading) return playing.positionS
    val ahead = playing.positionS + elapsedMs.coerceIn(0L, MAX_GUESS_MS) / 1000.0 * playing.speed
    return if (playing.durationS > 0) ahead.coerceAtMost(playing.durationS) else ahead
}

internal data class Expected(val command: RemoteCommandView, val untilMs: Long)

internal fun NowPlayingView.expecting(command: RemoteCommandView): NowPlayingView = when (command) {
    is RemoteCommandView.Pause -> copy(paused = command.paused)
    is RemoteCommandView.Mute -> copy(muted = command.muted)
    is RemoteCommandView.Volume -> copy(volume = command.percent, muted = muted && command.percent <= 0.0)
    is RemoteCommandView.Speed -> copy(speed = command.speed)
    is RemoteCommandView.SubtitleDelay -> copy(subtitleDelayS = command.seconds)
    is RemoteCommandView.Audio -> copy(audio = audio.map { it.copy(selected = it.id == command.id) })
    is RemoteCommandView.Subtitle -> copy(subtitles = subtitles.map { it.copy(selected = it.id == command.id) })
    is RemoteCommandView.SeekTo -> copy(positionS = within(command.seconds))
    is RemoteCommandView.SeekBy -> copy(positionS = within(positionS + command.seconds))
    is RemoteCommandView.Fullscreen -> copy(fullscreen = command.on)
    RemoteCommandView.Stop -> this
}

private fun NowPlayingView.within(seconds: Double): Double =
    if (durationS > 0) seconds.coerceIn(0.0, durationS) else seconds.coerceAtLeast(0.0)

internal fun NowPlayingView.shows(command: RemoteCommandView): Boolean = when (command) {
    is RemoteCommandView.SeekTo -> abs(positionS - within(command.seconds)) < SEEK_SETTLED_S
    is RemoteCommandView.SeekBy -> false
    else -> expecting(command) == this
}

internal fun absolute(command: RemoteCommandView, shown: NowPlayingView): RemoteCommandView = when (command) {
    is RemoteCommandView.SeekBy -> RemoteCommandView.SeekTo(shown.within(shown.positionS + command.seconds))
    else -> command
}

internal fun stillExpected(pending: List<Expected>, fresh: NowPlayingView?, nowMs: Long): List<Expected> =
    if (fresh == null) emptyList() else pending.filter { it.untilMs > nowMs && !fresh.shows(it.command) }

internal fun NowPlayingView.withExpected(pending: List<Expected>): NowPlayingView =
    pending.fold(this) { shown, expected -> shown.expecting(expected.command) }

internal data class BarPolls(val failures: Int = 0, val idle: Boolean = false) {
    fun answered(playing: Boolean) = BarPolls(0, idle = !playing)
    fun failed() = BarPolls(failures + 1)
    val keepsShowing: Boolean get() = failures < HIDE_AFTER_FAILURES
    val delayMs: Long get() = if (idle) BAR_IDLE_MS else BAR_DELAYS_MS[failures.coerceAtMost(BAR_DELAYS_MS.lastIndex)]
}

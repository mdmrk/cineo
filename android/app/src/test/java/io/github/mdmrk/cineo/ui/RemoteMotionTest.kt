package io.github.mdmrk.cineo.ui

import io.github.mdmrk.cineo.rust.NowPlayingView
import io.github.mdmrk.cineo.rust.RemoteCommandView
import io.github.mdmrk.cineo.rust.RemoteTrackView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RemoteMotionTest {
    private val playing = NowPlayingView(
        title = "Dune",
        loading = false,
        paused = false,
        positionS = 100.0,
        durationS = 600.0,
        volume = 70.0,
        muted = false,
        speed = 1.0,
        subtitleDelayS = 0.0,
        fullscreen = false,
        audio = listOf(RemoteTrackView(1, 1u, "en", true), RemoteTrackView(2, 2u, "es", false)),
        subtitles = listOf(RemoteTrackView(3, 1u, "es", true)),
    )

    @Test
    fun thePositionMovesOnBetweenAnswersAtTheComputersSpeed() {
        assertEquals(101.5, guessedPosition(playing, 1500), 1e-9)
        assertEquals(103.0, guessedPosition(playing.copy(speed = 2.0), 1500), 1e-9)
        assertEquals(100.0 + MAX_GUESS_MS / 1000.0, guessedPosition(playing, 60_000), 1e-9)
        assertEquals(600.0, guessedPosition(playing.copy(positionS = 599.0), 2500), 1e-9)
        assertEquals(100.0, guessedPosition(playing.copy(paused = true), 1500), 1e-9)
        assertEquals(100.0, guessedPosition(playing.copy(loading = true), 1500), 1e-9)
        assertEquals(100.0, guessedPosition(playing, -500), 1e-9)
    }

    @Test
    fun aSentCommandShowsAtOnce() {
        assertTrue(playing.expecting(RemoteCommandView.Pause(true)).paused)
        assertTrue(playing.expecting(RemoteCommandView.Mute(true)).muted)
        assertEquals(1.5, playing.expecting(RemoteCommandView.Speed(1.5)).speed, 0.0)
        assertEquals(-0.2, playing.expecting(RemoteCommandView.SubtitleDelay(-0.2)).subtitleDelayS, 0.0)
        assertEquals(listOf(false, true), playing.expecting(RemoteCommandView.Audio(2)).audio.map { it.selected })
        assertEquals(listOf(false), playing.expecting(RemoteCommandView.Subtitle(null)).subtitles.map { it.selected })
        assertEquals(600.0, playing.expecting(RemoteCommandView.SeekTo(900.0)).positionS, 0.0)
        assertEquals(0.0, playing.expecting(RemoteCommandView.SeekBy(-300.0)).positionS, 0.0)
        assertTrue(playing.expecting(RemoteCommandView.Fullscreen(true)).fullscreen)
        assertEquals(playing, playing.expecting(RemoteCommandView.Stop))
    }

    @Test
    fun raisingTheVolumeUnmutesLikeTheComputerDoes() {
        val muted = playing.copy(muted = true)
        assertFalse(muted.expecting(RemoteCommandView.Volume(40.0)).muted)
        assertTrue(muted.expecting(RemoteCommandView.Volume(0.0)).muted)
        assertEquals(40.0, muted.expecting(RemoteCommandView.Volume(40.0)).volume, 0.0)
    }

    @Test
    fun anOldAnswerDoesNotUndoWhatWasJustSent() {
        val pending = listOf(Expected(RemoteCommandView.Pause(true), untilMs = 2000))
        val stale = stillExpected(pending, playing, nowMs = 100)
        assertEquals(pending, stale)
        assertTrue(playing.withExpected(stale).paused)
        assertEquals(emptyList<Expected>(), stillExpected(pending, playing.copy(paused = true), nowMs = 500))
        assertEquals(emptyList<Expected>(), stillExpected(pending, playing, nowMs = 2000))
        assertEquals(emptyList<Expected>(), stillExpected(pending, null, nowMs = 100))
    }

    @Test
    fun relativeSeeksAreHeldAsTheirTargetUntilTheComputerGetsThere() {
        val first = absolute(RemoteCommandView.SeekBy(10.0), playing)
        assertEquals(RemoteCommandView.SeekTo(110.0), first)
        val pending = listOf(Expected(first, untilMs = 2000))
        val second = absolute(RemoteCommandView.SeekBy(10.0), playing.withExpected(pending))
        assertEquals(RemoteCommandView.SeekTo(120.0), second)
        assertEquals(pending, stillExpected(pending, playing, nowMs = 100))
        assertEquals(emptyList<Expected>(), stillExpected(pending, playing.copy(positionS = 110.4), nowMs = 100))
        assertEquals(RemoteCommandView.Pause(true), absolute(RemoteCommandView.Pause(true), playing))
    }

    @Test
    fun theBarOutlastsOneMissedAnswerAndAsksLessOftenWhileTheComputerIsAway() {
        val start = BarPolls()
        assertTrue(start.keepsShowing)
        assertEquals(2000L, start.delayMs)
        val once = start.failed()
        assertTrue(once.keepsShowing)
        val gone = once.failed().failed()
        assertFalse(gone.keepsShowing)
        assertEquals(15000L, gone.delayMs)
        assertEquals(30000L, gone.failed().failed().failed().delayMs)
        assertEquals(BarPolls(), gone.answered(playing = true))
    }

    @Test
    fun theBarAsksLessOftenWhileNothingPlaysOnTheComputer() {
        val idle = BarPolls().answered(playing = false)
        assertEquals(8000L, idle.delayMs)
        assertTrue(idle.keepsShowing)
        assertEquals(2000L, idle.answered(playing = true).delayMs)
        assertEquals(2000L, idle.failed().delayMs)
    }
}

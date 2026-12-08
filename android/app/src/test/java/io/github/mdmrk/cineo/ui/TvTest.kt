package io.github.mdmrk.cineo.ui

import android.content.res.Configuration
import android.view.KeyEvent
import androidx.compose.ui.focus.FocusDirection
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TvTest {
    @Test
    fun aTvIsKnownByItsUiModeOrTheLeanbackFeature() {
        val night = Configuration.UI_MODE_NIGHT_YES
        assertTrue(isTv(Configuration.UI_MODE_TYPE_TELEVISION or night, leanback = false))
        assertTrue(isTv(Configuration.UI_MODE_TYPE_NORMAL, leanback = true))
        assertFalse(isTv(Configuration.UI_MODE_TYPE_NORMAL or night, leanback = false))
    }

    @Test
    fun withTheControlsHiddenTheRemoteDrivesTheVideo() {
        fun key(code: Int) = playerKey(code, controls = false, seeking = false)
        assertEquals(PlayerKey.SEEK_BACK, key(KeyEvent.KEYCODE_DPAD_LEFT))
        assertEquals(PlayerKey.SEEK_FORWARD, key(KeyEvent.KEYCODE_DPAD_RIGHT))
        assertEquals(PlayerKey.TOGGLE, key(KeyEvent.KEYCODE_DPAD_CENTER))
        assertEquals(PlayerKey.SHOW, key(KeyEvent.KEYCODE_DPAD_UP))
        assertEquals(PlayerKey.SHOW, key(KeyEvent.KEYCODE_DPAD_DOWN))
        assertNull(key(KeyEvent.KEYCODE_BACK))
        assertNull(key(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE))
    }

    @Test
    fun withTheControlsShownTheRemoteMovesTheFocusUnlessASeekIsHeld() {
        assertNull(playerKey(KeyEvent.KEYCODE_DPAD_LEFT, controls = true, seeking = false))
        assertNull(playerKey(KeyEvent.KEYCODE_DPAD_CENTER, controls = true, seeking = false))
        assertEquals(PlayerKey.SEEK_BACK, playerKey(KeyEvent.KEYCODE_DPAD_LEFT, controls = true, seeking = true))
        assertEquals(PlayerKey.HIDE, playerKey(KeyEvent.KEYCODE_BACK, controls = true, seeking = false))
    }

    @Test
    fun theRemoteCanLeaveATextField() {
        for (empty in listOf(true, false)) {
            assertEquals(FocusDirection.Up, fieldExit(KeyEvent.KEYCODE_DPAD_UP, empty))
            assertEquals(FocusDirection.Down, fieldExit(KeyEvent.KEYCODE_DPAD_DOWN, empty))
            assertNull(fieldExit(KeyEvent.KEYCODE_DPAD_CENTER, empty))
        }
        assertEquals(FocusDirection.Left, fieldExit(KeyEvent.KEYCODE_DPAD_LEFT, empty = true))
        assertNull(fieldExit(KeyEvent.KEYCODE_DPAD_LEFT, empty = false))
    }

    @Test
    fun aHeldSeekAddsUpAndStaysInsideTheVideo() {
        val once = SeekHold().dragBy(10.0, position = 100.0, duration = 125.0)
        assertEquals(110.0, once.drag)
        assertEquals(125.0, once.dragBy(10.0, 100.0, 125.0).dragBy(10.0, 100.0, 125.0).drag)
        assertEquals(0.0, SeekHold().dragBy(-10.0, position = 5.0, duration = 125.0).drag)
        assertNull(SeekHold().dragBy(10.0, position = 5.0, duration = 0.0).drag)
    }

    @Test
    fun theManifestOffersCineoToTvsWithoutLeavingPhonesOut() {
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue("android.intent.category.LEANBACK_LAUNCHER" in manifest)
        assertTrue("android:banner=\"@drawable/tv_banner\"" in manifest)
        for (feature in listOf("android.software.leanback", "android.hardware.touchscreen", "android.hardware.camera")) {
            assertTrue(feature, "android:name=\"$feature\" android:required=\"false\"" in manifest)
        }
    }
}

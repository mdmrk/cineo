package io.github.mdmrk.cineo

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NotificationAskTest {
    @Test
    fun theFirstPlaybackOnAndroid13AsksOnce() {
        assertTrue(askForNotifications(granted = false, askedBefore = false))
    }

    @Test
    fun laterPlaybacksDoNotAskAgainAfterARefusal() {
        assertFalse(askForNotifications(granted = false, askedBefore = true))
    }

    @Test
    fun aGrantedPermissionIsNotAskedFor() {
        assertFalse(askForNotifications(granted = true, askedBefore = false))
    }
}

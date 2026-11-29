package io.github.mdmrk.cineo

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NotificationAskTest {
    @Test
    fun theFirstPlaybackOnAndroid13AsksOnce() {
        assertTrue(askForNotifications(sdk = 33, granted = false, askedBefore = false))
    }

    @Test
    fun laterPlaybacksDoNotAskAgainAfterARefusal() {
        assertFalse(askForNotifications(sdk = 37, granted = false, askedBefore = true))
    }

    @Test
    fun aGrantedPermissionIsNotAskedFor() {
        assertFalse(askForNotifications(sdk = 37, granted = true, askedBefore = false))
    }

    @Test
    fun beforeAndroid13ThereIsNothingToAsk() {
        assertFalse(askForNotifications(sdk = 32, granted = false, askedBefore = false))
    }
}

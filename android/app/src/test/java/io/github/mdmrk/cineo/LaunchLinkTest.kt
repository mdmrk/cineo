package io.github.mdmrk.cineo

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LaunchLinkTest {
    private val view = "android.intent.action.VIEW"
    private val link = "cineo:///sync/AAAQ-EAYE-AUDA-OCAJ-BIFQ-YDIO-B4KA-47NG"

    @Test
    fun aViewIntentGivesItsLink() {
        assertEquals(link, launchLink(view, link, restored = false))
    }

    @Test
    fun aRecreatedActivityDoesNotTakeItsLaunchLinkAgain() {
        assertNull(launchLink(view, link, restored = true))
    }

    @Test
    fun otherActionsGiveNoLink() {
        assertNull(launchLink("android.intent.action.MAIN", link, restored = false))
        assertNull(launchLink(null, link, restored = false))
    }

    @Test
    fun aViewIntentWithoutDataGivesNoLink() {
        assertNull(launchLink(view, null, restored = false))
    }
}

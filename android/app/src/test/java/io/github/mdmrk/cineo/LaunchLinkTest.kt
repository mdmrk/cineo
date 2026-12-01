package io.github.mdmrk.cineo

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.w3c.dom.Element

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

    @Test
    fun aLinkFromAnotherAppReachesTheOneRunningScreen() {
        val manifest = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder()
            .parse(File("src/main/AndroidManifest.xml"))
        val activities = manifest.getElementsByTagName("activity")
        val main = (0 until activities.length).map { activities.item(it) as Element }
            .single { it.getAttributeNS(ANDROID, "name") == ".MainActivity" }
        assertEquals("singleTask", main.getAttributeNS(ANDROID, "launchMode"))
    }

    private companion object {
        const val ANDROID = "http://schemas.android.com/apk/res/android"
    }
}

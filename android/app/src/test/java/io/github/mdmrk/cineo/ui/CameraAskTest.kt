package io.github.mdmrk.cineo.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class CameraAskTest {
    @Test
    fun grantedCameraIsUsed() {
        assertEquals(PermissionStep.USE, permissionStep(granted = true, refused = true, rationale = false))
    }

    @Test
    fun firstTapAsks() {
        assertEquals(PermissionStep.ASK, permissionStep(granted = false, refused = false, rationale = false))
    }

    @Test
    fun refusedOnceAsksAgain() {
        assertEquals(PermissionStep.ASK, permissionStep(granted = false, refused = true, rationale = true))
    }

    @Test
    fun refusedForGoodOpensAppSettings() {
        assertEquals(PermissionStep.SETTINGS, permissionStep(granted = false, refused = true, rationale = false))
    }
}

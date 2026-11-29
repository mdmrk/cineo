package io.github.mdmrk.cineo.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ScanLensTest {
    @Test
    fun backCameraIsPreferred() {
        assertEquals(ScanLens.BACK, scanLens(hasBack = true, hasFront = true))
        assertEquals(ScanLens.BACK, scanLens(hasBack = true, hasFront = false))
    }

    @Test
    fun frontCameraWhenThereIsNoBackCamera() {
        assertEquals(ScanLens.FRONT, scanLens(hasBack = false, hasFront = true))
    }

    @Test
    fun noLensWithoutCameras() {
        assertNull(scanLens(hasBack = false, hasFront = false))
    }
}

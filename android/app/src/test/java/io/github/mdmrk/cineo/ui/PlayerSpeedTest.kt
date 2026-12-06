package io.github.mdmrk.cineo.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class PlayerSpeedTest {
    @Test
    fun theSpeedMenuNamesNormalSpeedAndTheRestByTheirFactor() {
        val labels = SPEEDS.map { speedLabel(it, "Normal") }
        assertEquals(listOf("0.5×", "0.75×", "Normal", "1.25×", "1.5×", "2×"), labels)
    }
}

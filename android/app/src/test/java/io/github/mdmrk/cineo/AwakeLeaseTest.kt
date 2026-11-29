package io.github.mdmrk.cineo

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AwakeLeaseTest {
    private var now = 0L
    private val lease = AwakeLease(LEASE_MS) { now }

    @Test
    fun theFirstCallTakesTheLease() {
        assertTrue(lease.due(held = false))
    }

    @Test
    fun statusTicksWhileHeldDoNotRenewIt() {
        lease.due(held = false)
        var renewals = 0
        repeat(4 * 60) {
            now += 250
            if (lease.due(held = true)) renewals++
        }
        assertEquals(0, renewals)
    }

    @Test
    fun itIsRenewedHalfwayThroughTheLease() {
        lease.due(held = false)
        now += LEASE_MS / 2 - 1
        assertFalse(lease.due(held = true))
        now += 1
        assertTrue(lease.due(held = true))
        now += 1
        assertFalse(lease.due(held = true))
    }

    @Test
    fun aLockThatIsNoLongerHeldIsTakenAgain() {
        lease.due(held = false)
        now += 250
        assertTrue(lease.due(held = false))
    }

    @Test
    fun afterEndingTheNextCallTakesItAgain() {
        lease.due(held = false)
        lease.ended()
        now += 250
        assertTrue(lease.due(held = true))
    }

    private companion object {
        const val LEASE_MS = 10 * 60 * 1000L
    }
}

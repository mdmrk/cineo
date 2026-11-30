package io.github.mdmrk.cineo

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Test

class StartupTest {
    @Test
    fun openingDoesNotBlockTheCaller() {
        val release = CountDownLatch(1)
        val worker = Executors.newSingleThreadExecutor()
        try {
            val startup = Startup(CoroutineScope(Job()), worker.asCoroutineDispatcher(), "loading") {
                release.await(5, TimeUnit.SECONDS)
                "ready"
            }
            assertEquals("loading", startup.state.value)
            release.countDown()
            runBlocking { withTimeout(5_000) { startup.state.first { it == "ready" } } }
        } finally {
            worker.shutdownNow()
        }
    }
}

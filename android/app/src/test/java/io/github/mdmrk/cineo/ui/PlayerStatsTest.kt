package io.github.mdmrk.cineo.ui

import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.DecoderView
import io.github.mdmrk.cineo.rust.PlayerStatsView
import io.github.mdmrk.cineo.rust.TorrentView
import io.github.mdmrk.cineo.rust.VideoSizeView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PlayerStatsTest {
    private val mb = 1024uL * 1024uL

    private fun playing(dropped: ULong? = null) = PlayerStatsView(
        networkBytesPerSec = 1024.0 * 1024.0,
        bufferedS = 12.5,
        resolution = VideoSizeView(1920u, 1080u),
        videoCodec = "hevc",
        videoBitsPerSec = 5_200_000.0,
        decoder = DecoderView.Software,
        droppedFrames = dropped,
    )

    private fun streaming(peers: UInt, downloaded: ULong, size: ULong) =
        TorrentView.Streaming(peers, 2uL * mb, downloaded, size)

    private val empty = PlayerStatsView(null, null, null, null, null, null, null)

    private fun rows(torrent: TorrentView?, stats: PlayerStatsView) =
        statRows(torrent, stats, { done, total -> "$done of $total" }, "Software")

    @Test
    fun byteCountsScaleToReadableUnitsAsOnTheDesktop() {
        assertEquals("512 B", bytes(512.0))
        assertEquals("1.5 KB", bytes(1536.0))
        assertEquals("2.5 MB", bytes(2.5 * 1024 * 1024))
        assertEquals("3072.0 GB", bytes(3.0 * 1024 * 1024 * 1024 * 1024))
    }

    @Test
    fun statsShowTorrentAndPlayerFiguresWithTheirTrendsAsOnTheDesktop() {
        val rows = rows(streaming(12u, 256uL * mb, 1024uL * mb), playing())
        assertEquals(
            listOf(
                "2.0 MB/s",
                "12",
                "256.0 MB of 1.0 GB (25%)",
                "1.0 MB/s",
                "12.50 s",
                "1920×1080",
                "hevc · 5.2 Mb/s",
                "Software",
            ),
            rows.map { it.value },
        )
        assertEquals(
            listOf(Metric.DOWNLOAD, null, null, Metric.NETWORK, Metric.BUFFER, null, null, null),
            rows.map { it.trend },
        )
        assertEquals(R.string.stats_codec, rows[6].label)
        assertTrue(rows(TorrentView.Starting, empty).isEmpty())
    }

    @Test
    fun stalledPeersAndDroppedFramesAreFlagged() {
        val rows = rows(streaming(0u, 0uL, 0uL), playing(dropped = 3uL))
        assertEquals(listOf("0", "3"), rows.filter { it.warn }.map { it.value })
        assertEquals("0 B of 0 B", rows[2].value)
    }

    @Test
    fun trendsFollowEachFigureOnceASecond() {
        val trends = StatsTrends()
            .sample(streaming(1u, 0uL, 0uL), playing(), 0)
            .sample(null, playing(), 500)
            .sample(null, empty, 1000)
        assertEquals(listOf(2.0 * 1024 * 1024), trends.download.samples)
        assertEquals(listOf(1024.0 * 1024), trends.network.samples)
        assertEquals(listOf(12.5), trends.buffer.samples)
    }

    @Test
    fun aHistoryKeepsOneSampleASecondForAMinute() {
        var history = StatsHistory()
            .sample(10.0, 0)
            .sample(99.0, 500)
            .sample(null, 1000)
            .sample(20.0, 1000)
        assertEquals(listOf(10.0, 20.0), history.samples)
        for (second in 2 until 100) history = history.sample(second.toDouble(), second * 1000L)
        assertEquals(SAMPLES, history.samples.size)
        assertEquals(40.0, history.samples.first(), 0.0)
        assertEquals(99.0, history.peak, 0.0)
    }
}

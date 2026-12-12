package io.github.mdmrk.cineo.ui

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.DecoderView
import io.github.mdmrk.cineo.rust.PlayerStatsView
import io.github.mdmrk.cineo.rust.TorrentView
import java.util.Locale

private const val SAMPLE_MS = 1000L
internal const val SAMPLES = 60

data class StatsHistory(val samples: List<Double> = emptyList(), val lastMs: Long? = null) {
    fun sample(value: Double?, nowMs: Long): StatsHistory {
        if (value == null) return this
        if (lastMs != null && nowMs - lastMs < SAMPLE_MS) return this
        return StatsHistory((samples + value.coerceAtLeast(0.0)).takeLast(SAMPLES), nowMs)
    }

    val peak: Double get() = samples.fold(0.0) { peak, value -> maxOf(peak, value) }
}

enum class Metric { DOWNLOAD, NETWORK, BUFFER }

data class StatsTrends(
    val download: StatsHistory = StatsHistory(),
    val network: StatsHistory = StatsHistory(),
    val buffer: StatsHistory = StatsHistory(),
) {
    fun sample(torrent: TorrentView?, stats: PlayerStatsView, nowMs: Long) = StatsTrends(
        download.sample((torrent as? TorrentView.Streaming)?.downloadBytesPerSec?.toDouble(), nowMs),
        network.sample(stats.networkBytesPerSec, nowMs),
        buffer.sample(stats.bufferedS, nowMs),
    )

    fun of(metric: Metric) = when (metric) {
        Metric.DOWNLOAD -> download
        Metric.NETWORK -> network
        Metric.BUFFER -> buffer
    }
}

data class StatRow(@StringRes val label: Int, val value: String, val warn: Boolean = false, val trend: Metric? = null)

fun statRows(
    torrent: TorrentView?,
    stats: PlayerStatsView,
    of: (String, String) -> String,
    software: String,
): List<StatRow> = buildList {
    if (torrent is TorrentView.Streaming) {
        val done = torrent.downloaded.toDouble()
        val total = torrent.size.toDouble()
        add(StatRow(R.string.stats_download, "${bytes(torrent.downloadBytesPerSec.toDouble())}/s", trend = Metric.DOWNLOAD))
        add(StatRow(R.string.stats_peers, torrent.peers.toString(), warn = torrent.peers == 0u))
        var progress = of(bytes(done), bytes(total))
        if (total > 0.0) progress += " (%.0f%%)".format(Locale.ROOT, (done / total).coerceIn(0.0, 1.0) * 100)
        add(StatRow(R.string.stats_downloaded, progress))
    }
    stats.networkBytesPerSec?.let { add(StatRow(R.string.stats_network, "${bytes(it)}/s", trend = Metric.NETWORK)) }
    stats.bufferedS?.let { add(StatRow(R.string.stats_buffered, "%.2f s".format(Locale.ROOT, it), trend = Metric.BUFFER)) }
    stats.resolution?.let { add(StatRow(R.string.stats_resolution, "${it.width}×${it.height}")) }
    val video = listOfNotNull(stats.videoCodec, stats.videoBitsPerSec?.let { "%.1f Mb/s".format(Locale.ROOT, it / 1_000_000) })
    if (video.isNotEmpty()) add(StatRow(R.string.stats_codec, video.joinToString(" · ")))
    stats.decoder?.let {
        val name = when (it) {
            is DecoderView.Software -> software
            is DecoderView.Hardware -> it.name
        }
        add(StatRow(R.string.stats_decoder, name))
    }
    stats.droppedFrames?.let { add(StatRow(R.string.stats_dropped, it.toString(), warn = it > 0uL)) }
}

fun bytes(count: Double): String {
    val units = listOf("B", "KB", "MB", "GB")
    var value = count.coerceAtLeast(0.0)
    var unit = 0
    while (value >= 1024.0 && unit < units.size - 1) {
        value /= 1024.0
        unit++
    }
    return if (unit == 0) "%.0f %s".format(Locale.ROOT, value, units[unit]) else "%.1f %s".format(Locale.ROOT, value, units[unit])
}

private val PanelWidth = 340.dp
private val Pad = 10.dp
private val LabelWidth = 116.dp
private val RowHeight = 16.dp
private val Gap = 8.dp
private val TrendWidth = 72.dp
private val TrendHeight = 10.dp
private val Close = 14.dp
private val FontSize = 12.sp
private val Background = Color(20, 20, 20).copy(alpha = 0.8f)

@Composable
fun StatsPanel(
    torrent: TorrentView?,
    stats: PlayerStatsView,
    trends: StatsTrends,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val of = stringResource(R.string.stats_of)
    val software = stringResource(R.string.stats_software)
    val rows = statRows(torrent, stats, { done, total -> of.format(done, total) }, software)
    if (rows.isEmpty()) return
    Box(
        modifier
            .widthIn(max = PanelWidth)
            .fillMaxWidth()
            .clip(Brand.Shape)
            .background(Background)
            .padding(Pad),
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(end = Close + Gap)) {
            rows.forEach { StatLine(it, trends) }
        }
        Box(
            Modifier
                .align(Alignment.TopEnd)
                .size(Close)
                .clickable(onClick = onClose),
            contentAlignment = Alignment.Center,
        ) {
            CineoIcon(Icon.X, size = 12.sp, tint = Brand.TextDim, label = stringResource(R.string.close))
        }
    }
}

@Composable
private fun StatLine(row: StatRow, trends: StatsTrends) {
    Row(Modifier.height(RowHeight), verticalAlignment = Alignment.CenterVertically) {
        Text(
            stringResource(row.label),
            color = Brand.TextBright,
            fontFamily = Inter,
            fontWeight = FontWeight.SemiBold,
            fontSize = FontSize,
            maxLines = 1,
            overflow = TextOverflow.Clip,
            modifier = Modifier.width(LabelWidth - Gap),
        )
        Spacer(Modifier.width(Gap))
        row.trend?.let {
            Trend(trends.of(it))
            Spacer(Modifier.width(Gap))
        }
        Text(
            row.value,
            color = if (row.warn) Brand.Warning else Brand.Text,
            fontFamily = Inter,
            fontSize = FontSize,
            maxLines = 1,
            overflow = TextOverflow.Clip,
        )
    }
}

@Composable
private fun Trend(history: StatsHistory) {
    Canvas(Modifier.size(TrendWidth, TrendHeight)) {
        drawRect(Color.White.copy(alpha = 10f / 255f))
        val peak = history.peak
        if (history.samples.size < 2 || peak <= 0.0) return@Canvas
        val step = size.width / (SAMPLES - 1)
        val start = size.width - step * (history.samples.size - 1)
        val points = history.samples.mapIndexed { i, value ->
            Offset(start + step * i, size.height - size.height * (value / peak).toFloat())
        }
        val line = Path().apply {
            moveTo(points.first().x, points.first().y)
            points.drop(1).forEach { lineTo(it.x, it.y) }
        }
        val area = Path().apply {
            moveTo(points.first().x, size.height)
            points.forEach { lineTo(it.x, it.y) }
            lineTo(points.last().x, size.height)
            close()
        }
        drawPath(area, Brand.Accent.copy(alpha = 40f / 255f))
        drawPath(line, Brand.Accent, style = Stroke(width = 1.dp.toPx()))
    }
}

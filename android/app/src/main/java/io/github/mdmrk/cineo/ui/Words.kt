package io.github.mdmrk.cineo.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.NoticeView
import io.github.mdmrk.cineo.rust.PlaybackFailureView
import io.github.mdmrk.cineo.rust.ProblemView
import io.github.mdmrk.cineo.rust.RowView
import io.github.mdmrk.cineo.rust.SourceKind

@Composable
fun problemText(problem: ProblemView): String = when (problem) {
    is ProblemView.AlreadyInstalled -> stringResource(R.string.problem_already_installed)
    is ProblemView.ConfigurationRequired -> stringResource(R.string.problem_configuration_required)
    is ProblemView.InvalidAddonUrl -> stringResource(R.string.problem_invalid_url, problem.reason)
    is ProblemView.NoMetaAddon -> stringResource(R.string.problem_no_meta)
    is ProblemView.UnsupportedFilter -> stringResource(R.string.problem_unsupported_filter)
    is ProblemView.Request -> problem.reason
}

@Composable
fun unsupportedSourceText(kind: SourceKind): String =
    stringResource(R.string.notice_unsupported_source, sourceName(kind))

@Composable
private fun sourceName(kind: SourceKind): String = stringResource(
    when (kind) {
        SourceKind.HTTP -> R.string.source_http
        SourceKind.OTHER_URL -> R.string.source_url
        SourceKind.YOU_TUBE -> R.string.source_youtube
        SourceKind.TORRENT -> R.string.source_torrent
        SourceKind.EXTERNAL -> R.string.source_external
        SourceKind.ARCHIVE -> R.string.source_archive
        SourceKind.USENET -> R.string.source_usenet
    },
)

@Composable
fun catalogTitle(row: RowView): String = catalogTitle(row.name, row.contentType)

@Composable
fun catalogTitle(name: String, contentType: String): String {
    val kind = when (contentType) {
        "movie" -> stringResource(R.string.type_movie)
        "series" -> stringResource(R.string.type_series)
        "channel" -> stringResource(R.string.type_channel)
        "tv" -> stringResource(R.string.type_tv)
        else -> contentType
    }
    return stringResource(R.string.catalog_title, name, kind)
}

@Composable
fun noticeParts(notice: NoticeView): Pair<String, String?> = when (notice) {
    is NoticeView.AddonUnavailable -> stringResource(R.string.notice_addon_unavailable_short) to notice.reason
    is NoticeView.UnsupportedScheme -> stringResource(R.string.notice_unsupported_scheme, notice.scheme) to null
    is NoticeView.TorrentsOff -> stringResource(R.string.notice_torrents_off) to null
    is NoticeView.UnsupportedSource -> unsupportedSourceText(notice.kind) to null
    is NoticeView.PlaybackFailed -> {
        val title = when {
            notice.pickAnother -> R.string.notice_pick_another_short
            notice.failure is PlaybackFailureView.Torrent -> R.string.notice_torrent_failed_short
            else -> R.string.notice_playback_failed_short
        }
        val reason = when (val failure = notice.failure) {
            is PlaybackFailureView.Player -> failure.reason
            is PlaybackFailureView.Torrent -> failure.reason
        }
        stringResource(title) to reason
    }
    is NoticeView.UnexpectedEngineAddress -> stringResource(R.string.notice_engine_address) to null
    is NoticeView.SubtitleFailed -> stringResource(R.string.notice_subtitle_failed_short) to notice.reason
    is NoticeView.SaveFailed -> stringResource(R.string.notice_save_failed_short) to notice.reason
    is NoticeView.StoreClosed -> stringResource(R.string.notice_store_closed) to null
    is NoticeView.InvalidLink -> stringResource(R.string.notice_invalid_link) to null
}

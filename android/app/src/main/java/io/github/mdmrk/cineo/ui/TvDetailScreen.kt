package io.github.mdmrk.cineo.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.DetailView
import io.github.mdmrk.cineo.rust.LibraryItemView
import io.github.mdmrk.cineo.rust.MetaStatus

@Composable
fun TvDetailScreen(
    detail: DetailView,
    resume: LibraryItemView?,
    images: Images,
    onResume: () -> Unit,
    onSelectVideo: (String) -> Unit,
    onPlay: (UInt, UInt) -> Unit,
    onFavorite: (Boolean) -> Unit,
) {
    val series = detail.videos.size > 1
    var choosing by rememberSaveable(detail.id) { mutableStateOf(false) }
    var returned by remember(detail.id) { mutableStateOf(false) }
    val toEpisodes = {
        choosing = false
        returned = true
    }
    BackHandler(enabled = series && choosing, onBack = toEpisodes)
    Box(Modifier.fillMaxSize().background(Brand.Background)) {
        NetImage(images, detail.background, windowWidth(), Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().background(Brand.Background.copy(alpha = 0.85f)))
        Row(
            Modifier.fillMaxSize().padding(start = TvEdgeX, end = TvEdgeX - 16.dp),
            horizontalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            About(detail, resume, onResume, onFavorite, Modifier.weight(0.4f).fillMaxHeight().padding(vertical = TvEdgeY))
            Box(Modifier.weight(0.6f).fillMaxHeight()) {
                if (series && !choosing) {
                    Episodes(detail, images, takeFocus = returned) {
                        onSelectVideo(it)
                        choosing = true
                    }
                } else {
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(vertical = TvEdgeY)) {
                        if (series) item(key = "to-episodes", contentType = "to-episodes") { ToEpisodes(toEpisodes) }
                        streams(detail, onComputer = false, onPlay = onPlay)
                    }
                }
            }
        }
    }
}

@Composable
private fun ToEpisodes(onClick: () -> Unit) {
    val start = remember { FocusRequester() }
    LaunchedEffect(Unit) { start.requestFocus() }
    SecondaryButton(onClick = onClick, modifier = Modifier.padding(horizontal = 16.dp).focusRequester(start)) {
        CineoIcon(Icon.ARROW_LEFT)
        Text(stringResource(R.string.episodes), modifier = Modifier.padding(start = 8.dp))
    }
}

@Composable
private fun About(
    detail: DetailView,
    resume: LibraryItemView?,
    onResume: () -> Unit,
    onFavorite: (Boolean) -> Unit,
    modifier: Modifier,
) {
    val start = remember { FocusRequester() }
    LaunchedEffect(Unit) { start.requestFocus() }
    val resumable = resume?.resumable == true
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically)) {
        Text(
            detail.name ?: detail.id,
            style = MaterialTheme.typography.headlineLarge,
            color = Brand.TextBright,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        val facts = listOfNotNull(detail.releaseInfo, detail.runtime, detail.imdbRating).joinToString(FACT_SEPARATOR)
        if (facts.isNotEmpty()) Text(facts, style = MaterialTheme.typography.bodyMedium, color = Brand.Text)
        detail.description?.let {
            Text(
                it,
                style = MaterialTheme.typography.bodyMedium,
                color = Brand.Text,
                maxLines = 8,
                overflow = TextOverflow.Ellipsis,
            )
        }
        (detail.meta as? MetaStatus.Failed)?.let {
            Text(problemText(it.problem), style = MaterialTheme.typography.bodySmall, color = Brand.Danger)
        }
        if (resumable) {
            PrimaryButton(onClick = onResume, modifier = Modifier.fillMaxWidth().focusRequester(start)) {
                CineoIcon(Icon.PLAYER_PLAY, filled = true)
                Text(stringResource(R.string.resume), modifier = Modifier.padding(start = 8.dp))
            }
        }
        SecondaryButton(
            onClick = { onFavorite(!detail.favorite) },
            modifier = (if (resumable) Modifier else Modifier.focusRequester(start)).fillMaxWidth(),
        ) {
            CineoIcon(Icon.HEART, filled = detail.favorite, tint = if (detail.favorite) Brand.Accent else Brand.TextBright)
            Text(
                stringResource(if (detail.favorite) R.string.favourite_remove else R.string.favourite_add),
                modifier = Modifier.padding(start = 8.dp),
            )
        }
    }
}

@Composable
private fun Episodes(detail: DetailView, images: Images, takeFocus: Boolean, onEpisode: (String) -> Unit) {
    val seasons = remember(detail.videos) { seasonsOf(detail.videos) }
    val current = detail.videos.firstOrNull { it.id == detail.selectedVideo }?.season?.toInt()
    var picked by rememberSaveable(detail.id) { mutableStateOf<Int?>(null) }
    val season = picked ?: current ?: seasons.firstOrNull()
    val episodes = remember(detail.videos, season) {
        detail.videos.filter { season == null || it.season?.toInt() == season }
    }
    val selected = episodes.indexOfFirst { it.id == detail.selectedVideo }
    val list = rememberLazyListState(initialFirstVisibleItemIndex = if (takeFocus) selected.coerceAtLeast(0) else 0)
    val start = remember { FocusRequester() }
    LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(vertical = TvEdgeY)) {
        item(key = "header", contentType = "header") { EpisodesHeader(seasons, season) { picked = it } }
        itemsIndexed(episodes, key = { index, _ -> "episode-$season-$index" }, contentType = { _, _ -> "episode" }) { index, video ->
            val returnHere = takeFocus && picked == null && index == selected
            Box(if (returnHere) Modifier.focusRequester(start) else Modifier) {
                Episode(video, index == selected, images) { onEpisode(video.id) }
            }
            if (returnHere) LaunchedEffect(Unit) { start.requestFocus() }
        }
    }
}

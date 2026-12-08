package io.github.mdmrk.cineo.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.CatalogView
import io.github.mdmrk.cineo.rust.PosterView

private const val LOAD_MORE_WITHIN = 6
private const val BACK = "back"

@Composable
fun CatalogScreen(
    catalog: CatalogView,
    images: Images,
    onBack: () -> Unit,
    onOpen: (PosterView) -> Unit,
    onGenre: (String?) -> Unit,
    onLoadMore: () -> Unit,
    padding: PaddingValues,
) {
    val grid = rememberLazyGridState()
    val memory = rememberFocusMemory(first = BACK)
    val nearEnd by remember {
        derivedStateOf {
            val info = grid.layoutInfo
            val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            last >= info.totalItemsCount - LOAD_MORE_WITHIN
        }
    }
    LaunchedEffect(nearEnd, catalog.more, catalog.loading, catalog.items.size) {
        if (nearEnd && catalog.more && !catalog.loading) onLoadMore()
    }
    LazyVerticalGrid(
        state = grid,
        columns = GridCells.Adaptive(CardWidth),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
            start = 16.dp,
            end = 16.dp,
            top = padding.calculateTopPadding() + 8.dp,
            bottom = padding.calculateBottomPadding() + 16.dp,
        ),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header", span = { GridItemSpan(maxLineSpan) }, contentType = "header") {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(modifier = Modifier.keepFocus(memory, BACK, rememberRequester(memory, BACK)).focusRing(), onClick = onBack) {
                        CineoIcon(Icon.ARROW_LEFT, tint = Brand.TextBright, label = stringResource(R.string.back))
                    }
                    Column(Modifier.weight(1f)) {
                        Text(
                            catalogTitle(catalog.name, catalog.contentType),
                            style = PageTitleStyle,
                            color = Brand.TextBright,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(catalog.addonName, style = MaterialTheme.typography.bodySmall, color = Brand.TextDim)
                    }
                }
                if (catalog.genres.isNotEmpty()) Genres(catalog, onGenre)
                catalog.problem?.let { Text(problemText(it), color = Brand.Danger, style = MaterialTheme.typography.bodySmall) }
            }
        }
        items(catalog.items, key = { it.id }, contentType = { "poster" }) {
            val key = "item/${it.id}"
            Box(Modifier.keepFocus(memory, key, rememberRequester(memory, key))) { PosterCard(it, images, onOpen, CardWidth) }
        }
        if (catalog.loading) {
            item(key = "loading", span = { GridItemSpan(maxLineSpan) }, contentType = "loading") {
                Box(Modifier.fillMaxWidth().height(if (catalog.items.isEmpty()) 240.dp else 64.dp), contentAlignment = Alignment.Center) {
                    CineoLoading()
                }
            }
        }
    }
}

@Composable
private fun Genres(catalog: CatalogView, onGenre: (String?) -> Unit) {
    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (!catalog.genreRequired) {
            item(key = "all", contentType = "chip") {
                Chip(stringResource(R.string.all_genres), catalog.genre == null) { if (catalog.genre != null) onGenre(null) }
            }
        }
        items(catalog.genres, key = { it }, contentType = { "chip" }) { genre ->
            val selected = catalog.genre == genre
            Chip(genre, selected) { if (!selected) onGenre(genre) }
        }
    }
}

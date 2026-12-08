package io.github.mdmrk.cineo.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.PosterShape
import io.github.mdmrk.cineo.rust.PosterView
import io.github.mdmrk.cineo.rust.RowItems
import io.github.mdmrk.cineo.rust.RowView
import kotlinx.coroutines.delay

private const val HERO_DELAY_MS = 250L
private val HeroHeight = 190.dp
private val RowTitleHeight = 40.dp

private data class Hero(
    val name: String,
    val facts: String = "",
    val description: String? = null,
    val background: String? = null,
)

private fun hero(item: PosterView) = Hero(
    name = item.name,
    facts = (listOfNotNull(item.releaseInfo, item.imdbRating) + item.genres.take(2)).joinToString(FACT_SEPARATOR),
    description = item.description,
    background = item.background,
)

private class CardFocus(val memory: FocusMemory, val onHero: (Hero) -> Unit)

@OptIn(ExperimentalFoundationApi::class)
private object JustIntoView : BringIntoViewSpec

@OptIn(ExperimentalFoundationApi::class)
private class RowToTop(private val titlePx: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = offset - titlePx
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TvHomeScreen(
    view: AppView?,
    images: Images,
    onOpen: (PosterView) -> Unit,
    onOpenAddons: () -> Unit,
    library: LibraryActions,
    onSeeAll: (RowView) -> Unit,
) {
    val titlePx = with(LocalDensity.current) { RowTitleHeight.toPx() }
    val rowToTop = remember(titlePx) { RowToTop(titlePx) }
    val memory = rememberFocusMemory()
    var latest by remember { mutableStateOf<Hero?>(null) }
    var shown by remember { mutableStateOf<Hero?>(null) }
    LaunchedEffect(latest) {
        delay(HERO_DELAY_MS)
        shown = latest
    }
    val focus = remember(memory) { CardFocus(memory) { latest = it } }
    Column(Modifier.fillMaxSize()) {
        HeroPanel(shown ?: view?.featured?.let(::hero), images)
        CompositionLocalProvider(LocalBringIntoViewSpec provides rowToTop) {
            LazyColumn(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(top = 8.dp, bottom = TvEdgeY),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                val resume = view?.continueWatching.orEmpty()
                if (resume.isNotEmpty()) {
                    item(key = "continue", contentType = "row") {
                        TvRow(stringResource(R.string.continue_watching), memory) { first ->
                            itemsIndexed(resume, key = { _, item -> item.id }, contentType = { _, _ -> "card" }) { index, item ->
                                TvCard(
                                    key = "continue/${item.id}",
                                    hero = Hero(item.name),
                                    poster = item.poster,
                                    ratio = 2f / 3f,
                                    progress = item.progress,
                                    images = images,
                                    focus = focus,
                                    modifier = if (index == 0) Modifier.focusRequester(first) else Modifier,
                                ) { library.open(item) }
                            }
                        }
                    }
                }
                when {
                    view == null || (view.addons.isEmpty() && view.addonsLoading > 0u) -> item(key = "loading", contentType = "loading") {
                        Box(Modifier.fillMaxWidth().height(200.dp), contentAlignment = Alignment.Center) { CineoLoading() }
                    }
                    view.addons.isEmpty() -> item(key = "empty", contentType = "empty") {
                        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            EmptyText(stringResource(R.string.home_empty))
                            PrimaryButton(onClick = onOpenAddons, modifier = Modifier.padding(horizontal = 16.dp)) {
                                Text(stringResource(R.string.open_addons))
                            }
                        }
                    }
                    else -> items(view.board, key = { it.key }, contentType = { "row" }) { row ->
                        BoardRow(row, images, focus, onOpen) { onSeeAll(row) }
                    }
                }
            }
        }
    }
}

@Composable
private fun BoardRow(row: RowView, images: Images, focus: CardFocus, onOpen: (PosterView) -> Unit, onSeeAll: () -> Unit) {
    val seeAll = stringResource(R.string.see_all)
    TvRow(catalogTitle(row), focus.memory) { first ->
        when (val content = row.items) {
            is RowItems.Loading -> items(6, contentType = { "loading" }) {
                Placeholder(Modifier.width(CardWidth).aspectRatio(2f / 3f))
            }
            is RowItems.Failed -> item(key = "failed", contentType = "failed") { ErrorText(problemText(content.problem)) }
            is RowItems.Ready -> {
                itemsIndexed(content.items, key = { _, item -> "item/${item.id}" }, contentType = { _, _ -> "card" }) { index, item ->
                    TvCard(
                        key = "${row.key}/${item.id}",
                        hero = hero(item),
                        poster = item.poster,
                        ratio = when (item.shape) {
                            PosterShape.POSTER -> 2f / 3f
                            PosterShape.SQUARE -> 1f
                            PosterShape.LANDSCAPE -> 16f / 9f
                        },
                        progress = 0f,
                        images = images,
                        focus = focus,
                        modifier = if (index == 0) Modifier.focusRequester(first) else Modifier,
                    ) { onOpen(item) }
                }
                item(key = "see-all", contentType = "see-all") {
                    val key = "${row.key}/see-all"
                    SecondaryButton(
                        onClick = onSeeAll,
                        modifier = Modifier.keepFocus(focus.memory, key, rememberRequester(focus.memory, key)),
                    ) { Text(seeAll) }
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TvRow(title: String, memory: FocusMemory, content: LazyListScope.(first: FocusRequester) -> Unit) {
    val first = remember { FocusRequester() }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            title,
            style = MaterialTheme.typography.titleMedium,
            color = Brand.TextBright,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        CompositionLocalProvider(LocalBringIntoViewSpec provides JustIntoView) {
            LazyRow(
                modifier = if (memory.restoring) Modifier else Modifier.focusRestorer(first),
                contentPadding = PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) { content(first) }
        }
    }
}

@Composable
private fun TvCard(
    key: String,
    hero: Hero,
    poster: String?,
    ratio: Float,
    progress: Float,
    images: Images,
    focus: CardFocus,
    modifier: Modifier,
    onClick: () -> Unit,
) {
    val requester = rememberRequester(focus.memory, key)
    val interaction = remember { MutableInteractionSource() }
    val width = if (ratio > 1f) CardWidth * 1.8f else CardWidth
    Box(
        modifier
            .width(width)
            .keepFocus(focus.memory, key, requester)
            .onFocusChanged { if (it.isFocused) focus.onHero(hero) }
            .pressable(interaction, onClick),
    ) {
        Artwork(hero.name, poster, images, width, Modifier.aspectRatio(ratio))
        if (progress > 0f) {
            Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(4.dp).background(Color.Black.copy(alpha = 0.6f))) {
                Box(Modifier.fillMaxWidth(progress).fillMaxHeight().background(Brand.Accent))
            }
        }
    }
}

@Composable
private fun HeroPanel(hero: Hero?, images: Images) {
    Box(Modifier.fillMaxWidth().height(HeroHeight)) {
        if (hero == null) return@Box
        NetImage(images, hero.background, windowWidth(), Modifier.fillMaxSize(), alignment = Alignment.TopCenter)
        Box(
            Modifier.fillMaxSize().background(
                Brush.horizontalGradient(listOf(Brand.Background, Brand.Background.copy(alpha = 0.4f))),
            ),
        )
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.5f to Color.Transparent, 1f to Brand.Background)))
        Column(
            Modifier.align(Alignment.BottomStart).fillMaxWidth(0.7f).padding(start = 16.dp, top = TvEdgeY, bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                hero.name,
                style = MaterialTheme.typography.headlineMedium,
                color = Brand.TextBright,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (hero.facts.isNotEmpty()) {
                Text(hero.facts, style = MaterialTheme.typography.bodyMedium, color = Brand.Text, maxLines = 1)
            }
            hero.description?.let {
                Text(
                    it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Brand.Text,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

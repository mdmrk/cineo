package io.github.mdmrk.cineo.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.material3.IconButton
import kotlinx.coroutines.delay
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.InstallView
import io.github.mdmrk.cineo.rust.ProblemView
import androidx.compose.ui.platform.LocalUriHandler
import io.github.mdmrk.cineo.rust.PosterShape
import io.github.mdmrk.cineo.rust.PosterView
import io.github.mdmrk.cineo.rust.RowItems
import io.github.mdmrk.cineo.rust.RowView

val CardWidth = 108.dp
private val CardShape = Brand.Shape

@Composable
fun HomeScreen(
    view: AppView?,
    images: Images,
    onOpen: (PosterView) -> Unit,
    onOpenAddons: () -> Unit,
    library: LibraryActions,
    onSeeAll: (RowView) -> Unit,
    padding: PaddingValues,
) {
    val featured = view?.featured.orEmpty()
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = padding.calculateBottomPadding() + 24.dp),
        verticalArrangement = Arrangement.spacedBy(28.dp),
    ) {
        item(key = "featured", contentType = "featured") {
            if (featured.isNotEmpty()) {
                Featured(featured, images, onOpen)
            } else {
                Spacer(Modifier.height(padding.calculateTopPadding() + 16.dp))
            }
        }
        val resume = view?.continueWatching.orEmpty()
        if (resume.isNotEmpty()) {
            item(key = "continue", contentType = "continue") { ContinueWatching(resume, images, library) }
        }
        when {
            view == null || (view.addons.isEmpty() && view.addonsLoading > 0u) -> items(3, contentType = { "loading" }) { LoadingRow() }
            view.addons.isEmpty() -> item(key = "empty", contentType = "empty") {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    PageTitle(stringResource(R.string.page_home))
                    EmptyText(stringResource(R.string.home_empty))
                    PrimaryButton(onClick = onOpenAddons, modifier = Modifier.padding(horizontal = 16.dp)) {
                        Text(stringResource(R.string.open_addons))
                    }
                }
            }
            else -> items(view.board, key = { it.key }, contentType = { "catalog" }) { row -> CatalogRow(row, images, onOpen, onSeeAll) }
        }
    }
}

private const val FEATURED_TURN_MS = 8_000L

@Composable
private fun Featured(items: List<PosterView>, images: Images, onOpen: (PosterView) -> Unit) {
    val pager = rememberPagerState { items.size }
    val dragged by pager.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(pager, items.size, dragged) {
        if (items.size < 2 || dragged) return@LaunchedEffect
        while (true) {
            delay(FEATURED_TURN_MS)
            pager.animateScrollToPage((pager.currentPage + 1) % items.size)
        }
    }
    Box {
        HorizontalPager(pager, key = { items[it].id }) { FeaturedPage(items[it], images, onOpen) }
        if (items.size > 1) {
            Row(
                Modifier.align(Alignment.BottomEnd).padding(end = 20.dp, bottom = 38.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                repeat(items.size) { index ->
                    Box(
                        Modifier.size(20.dp, 3.dp)
                            .clip(RoundedCornerShape(2.dp))
                            .background(if (index == pager.currentPage) Brand.TextBright else Brand.TextFaint),
                    )
                }
            }
        }
    }
}

@Composable
private fun FeaturedPage(item: PosterView, images: Images, onOpen: (PosterView) -> Unit) {
    val width = windowWidth()
    Box(Modifier.fillMaxWidth().aspectRatio(0.72f).clickable { onOpen(item) }) {
        Placeholder(Modifier.fillMaxSize())
        NetImage(images, item.background, width * 2, Modifier.fillMaxSize(), alignment = Alignment.TopCenter)
        Box(
            Modifier.fillMaxSize().background(
                Brush.verticalGradient(
                    0f to Brand.Background.copy(alpha = 0.6f),
                    0.25f to Color.Transparent,
                    0.4f to Color.Transparent,
                    0.65f to Brand.Background.copy(alpha = 0.75f),
                    1f to Brand.Background,
                ),
            ),
        )
        Column(
            Modifier.align(Alignment.BottomStart).padding(start = 20.dp, end = 20.dp, bottom = 20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (item.logo != null) {
                NetImage(
                    images,
                    item.logo,
                    width,
                    Modifier.heightIn(max = 100.dp).widthIn(max = 280.dp),
                    contentDescription = item.name,
                    contentScale = ContentScale.Fit,
                    alignment = Alignment.BottomStart,
                )
            } else {
                Text(item.name, style = MaterialTheme.typography.headlineLarge, color = Brand.TextBright)
            }
            Facts(item)
            item.description?.let {
                Text(it, style = MaterialTheme.typography.bodyMedium, color = Brand.Text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            Button(
                onClick = { onOpen(item) },
                shape = Brand.Shape,
                colors = ButtonDefaults.buttonColors(containerColor = Brand.TextBright, contentColor = Brand.Background),
            ) {
                CineoIcon(Icon.INFO_CIRCLE, size = MaterialTheme.typography.titleMedium.fontSize)
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.details))
            }
        }
    }
}

@Composable
private fun Facts(item: PosterView) {
    val style = MaterialTheme.typography.bodySmall
    val parts = listOfNotNull<@Composable () -> Unit>(
        item.releaseInfo?.let { { Text(it, style = style, color = Brand.Text) } },
        item.imdbRating?.let { { Rating(it, style, Brand.Text) } },
        item.genres.take(2).takeIf { it.isNotEmpty() }?.let { { Text(it.joinToString(FACT_SEPARATOR), style = style, color = Brand.Text) } },
    )
    FactRow(parts, style)
}

const val FACT_SEPARATOR = "  ·  "

@Composable
fun FactRow(parts: List<@Composable () -> Unit>, style: androidx.compose.ui.text.TextStyle, color: Color = Brand.TextDim) {
    if (parts.isEmpty()) return
    Row(verticalAlignment = Alignment.CenterVertically) {
        parts.forEachIndexed { index, part ->
            if (index > 0) Text(FACT_SEPARATOR, style = style, color = color)
            part()
        }
    }
}

@Composable
fun CatalogRow(row: RowView, images: Images, onOpen: (PosterView) -> Unit, onSeeAll: ((RowView) -> Unit)? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionHeader(
            catalogTitle(row),
            trailing = row.addonName,
            action = onSeeAll?.let { open -> { SeeAll { open(row) } } },
        )
        when (val items = row.items) {
            is RowItems.Loading -> PlaceholderStrip()
            is RowItems.Failed -> ErrorText(problemText(items.problem))
            is RowItems.Ready -> LazyRow(
                contentPadding = PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(items.items, key = { it.id }, contentType = { "poster" }) { PosterCard(it, images, onOpen) }
            }
        }
    }
}

@Composable
private fun SeeAll(onClick: () -> Unit) {
    Text(
        stringResource(R.string.see_all),
        style = MaterialTheme.typography.labelLarge,
        color = Brand.TextDim,
        modifier = Modifier
            .padding(start = 4.dp)
            .clip(Brand.Shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
    )
}

@Composable
private fun LoadingRow() {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Placeholder(Modifier.padding(horizontal = 16.dp).size(160.dp, 18.dp).clip(CardShape))
        PlaceholderStrip()
    }
}

@Composable
private fun PlaceholderStrip() {
    LazyRow(
        contentPadding = PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        userScrollEnabled = false,
    ) {
        items(6) { Placeholder(Modifier.width(CardWidth).aspectRatio(2f / 3f).clip(CardShape)) }
    }
}

@Composable
fun PosterCard(item: PosterView, images: Images, onOpen: (PosterView) -> Unit, width: Dp? = null) {
    val ratio = when (item.shape) {
        PosterShape.POSTER -> 2f / 3f
        PosterShape.SQUARE -> 1f
        PosterShape.LANDSCAPE -> 16f / 9f
    }
    val shown = width ?: if (ratio > 1f) CardWidth * 1.8f else CardWidth
    val interaction = remember { MutableInteractionSource() }
    Column(
        (if (width == null) Modifier.width(shown) else Modifier.fillMaxWidth()).pressable(interaction) { onOpen(item) },
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Artwork(item.name, item.poster, images, shown, Modifier.aspectRatio(ratio))
        Text(
            item.name,
            style = MaterialTheme.typography.bodySmall,
            color = Brand.Text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun Artwork(name: String, url: String?, images: Images, width: Dp, modifier: Modifier = Modifier) {
    var failed by remember(url) { mutableStateOf(false) }
    Box(
        modifier.fillMaxWidth().clip(CardShape).background(
            Brush.linearGradient(listOf(Brand.SurfaceHover, Brand.Panel)),
        ),
    ) {
        if (url == null || failed) {
            Column(
                Modifier.align(Alignment.Center).padding(10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                CineoIcon(Icon.MOVIE, tint = Brand.TextFaint, size = MaterialTheme.typography.headlineSmall.fontSize)
                Text(
                    name,
                    style = MaterialTheme.typography.titleSmall,
                    color = Brand.Text,
                    textAlign = TextAlign.Center,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        NetImage(images, url, width, Modifier.fillMaxSize(), contentDescription = name) { failed = true }
    }
}

@Composable
fun InstallAddon(install: InstallView?, onInstall: (String) -> Unit) {
    var url by rememberSaveable { mutableStateOf("") }
    val busy = install is InstallView.Installing
    val submit = { if (!busy && url.isNotBlank()) onInstall(url.trim()) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionHeader(stringResource(R.string.addons_install))
        CineoField(
            value = url,
            onValueChange = { url = it },
            placeholder = "https://…/manifest.json",
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            leading = Icon.WORLD,
            trailing = {
                PrimaryButton(
                    onClick = submit,
                    enabled = !busy && url.isNotBlank(),
                    modifier = Modifier.padding(end = 6.dp),
                ) { Text(stringResource(R.string.install)) }
            },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { submit() }),
        )
        Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            when (install) {
                is InstallView.Installing -> Text(stringResource(R.string.installing), color = Brand.TextDim)
                is InstallView.Installed -> Text(
                    stringResource(R.string.installed_addon, install.name),
                    color = Brand.Success,
                )
                is InstallView.Failed -> {
                    Text(problemText(install.problem), color = Brand.Danger)
                    val problem = install.problem
                    if (problem is ProblemView.ConfigurationRequired) {
                        val uri = LocalUriHandler.current
                        SecondaryButton(onClick = { uri.openUri(problem.configureUrl) }) {
                            Text(stringResource(R.string.configure))
                        }
                    }
                }
                null -> Unit
            }
        }
    }
}

private const val NOTICE_MS = 8000L

@Composable
fun Notices(view: AppView?, aboveTabs: Boolean, onDismissNotice: () -> Unit) {
    val notice = view?.notice
    var expanded by remember(notice) { mutableStateOf(false) }
    LaunchedEffect(notice, expanded) {
        if (notice != null && !expanded) {
            delay(NOTICE_MS)
            onDismissNotice()
        }
    }
    Box(Modifier.fillMaxSize().safeDrawingPadding().padding(bottom = if (aboveTabs) 80.dp else 0.dp)) {
        AnimatedVisibility(
            visible = notice != null,
            enter = slideInVertically { it } + fadeIn(),
            exit = slideOutVertically { it } + fadeOut(),
            modifier = Modifier.align(Alignment.BottomCenter),
        ) {
            val (title, detail) = notice?.let { noticeParts(it) } ?: ("" to null)
            Row(
                Modifier
                    .padding(12.dp)
                    .fillMaxWidth()
                    .clip(Brand.Shape)
                    .background(Brand.SurfaceHover)
                    .clickable(enabled = detail != null) { expanded = !expanded }
                    .padding(start = 16.dp, top = 12.dp, bottom = 12.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CineoIcon(Icon.ALERT_CIRCLE, tint = Brand.Warning, size = MaterialTheme.typography.titleMedium.fontSize)
                Column(Modifier.weight(1f).animateContentSize(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(title, style = MaterialTheme.typography.bodyMedium, color = Brand.TextBright)
                    if (detail != null) {
                        Text(
                            if (expanded) detail else stringResource(R.string.show_details),
                            style = MaterialTheme.typography.bodySmall,
                            color = if (expanded) Brand.TextDim else Brand.Accent,
                        )
                    }
                }
                IconButton(onClick = onDismissNotice) {
                    CineoIcon(
                        Icon.X,
                        tint = Brand.TextDim,
                        size = MaterialTheme.typography.titleMedium.fontSize,
                        label = stringResource(R.string.dismiss),
                    )
                }
            }
        }
    }
}

@Composable
fun EmptyText(text: String, modifier: Modifier = Modifier) {
    Text(text, color = Brand.TextDim, style = MaterialTheme.typography.bodyMedium, modifier = modifier.padding(horizontal = 16.dp))
}

@Composable
fun ErrorText(text: String, modifier: Modifier = Modifier) {
    Text(text, color = Brand.Danger, style = MaterialTheme.typography.bodySmall, modifier = modifier.padding(horizontal = 16.dp))
}

@Composable
fun StartFailed(reason: String) {
    Scaffold { padding ->
        Text(
            stringResource(R.string.start_failed, reason),
            modifier = Modifier.padding(padding).padding(16.dp),
            color = MaterialTheme.colorScheme.error,
        )
    }
}

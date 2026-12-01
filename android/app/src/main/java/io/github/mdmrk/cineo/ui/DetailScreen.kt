package io.github.mdmrk.cineo.ui

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.sp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.ComputerView
import kotlinx.coroutines.delay
import io.github.mdmrk.cineo.rust.DetailView
import io.github.mdmrk.cineo.rust.LibraryItemView
import io.github.mdmrk.cineo.rust.MetaStatus
import io.github.mdmrk.cineo.rust.SourceKind
import io.github.mdmrk.cineo.rust.StreamItems
import io.github.mdmrk.cineo.rust.StreamView
import io.github.mdmrk.cineo.rust.Tier
import io.github.mdmrk.cineo.rust.QualityView
import io.github.mdmrk.cineo.rust.Resolution
import io.github.mdmrk.cineo.rust.resolutionLabel
import io.github.mdmrk.cineo.rust.StreamSort
import io.github.mdmrk.cineo.rust.VideoView

private val Rounded = Brand.Shape

@Composable
fun DetailScreen(
    detail: DetailView,
    resume: LibraryItemView?,
    images: Images,
    onBack: () -> Unit,
    onResume: () -> Unit,
    onSelectVideo: (String) -> Unit,
    onPlay: (UInt, UInt) -> Unit,
    target: PlayTarget,
    onFavorite: (Boolean) -> Unit,
    filters: StreamFilterActions,
) {
    val readyCount = detail.streams.sumOf { (it.items as? StreamItems.Ready)?.streams?.size ?: 0 }
    val seasons = remember(detail.videos) {
        detail.videos.mapNotNull { it.season?.toInt() }.distinct().sortedWith(compareBy({ it == 0 }, { it }))
    }
    var pickedSeason by rememberSaveable(detail.id) { mutableStateOf<Int?>(null) }
    val season = pickedSeason
        ?: detail.videos.firstOrNull { it.id == detail.selectedVideo }?.season?.toInt()
        ?: seasons.firstOrNull()
    val episodes = remember(detail.videos, season) {
        detail.videos.filter { season == null || it.season?.toInt() == season }
    }
    Box(Modifier.fillMaxSize().background(Brand.Background)) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().fitInside(WindowInsetsRulers.Ime.current),
            contentPadding = PaddingValues(bottom = 32.dp),
        ) {
            item(key = "header", contentType = "header") { Header(detail, images) }
            section("actions") { Actions(resume, target.computer, onResume) }
            if (detail.cast.isNotEmpty()) {
                section("cast") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader(stringResource(R.string.cast))
                        Box(Modifier.padding(horizontal = 16.dp)) { Tags(detail.cast) }
                    }
                }
            }
            if (detail.meta is MetaStatus.Failed) {
                section("meta-failed") {
                    ErrorText(problemText((detail.meta as MetaStatus.Failed).problem))
                }
            }
            if (detail.videos.size > 1) {
                section("episodes") { EpisodesHeader(seasons, season) { pickedSeason = it } }
                itemsIndexed(episodes, key = { index, _ -> "episode-$season-$index" }, contentType = { _, _ -> "episode" }) { _, video ->
                    Episode(video, video.id == detail.selectedVideo, images) { onSelectVideo(video.id) }
                }
            }
            section("streams-title") {
                SectionHeader(stringResource(R.string.where_to_watch))
            }
            if (readyCount > 1) {
                section("stream-filters") { StreamFilters(detail, filters) }
            }
            if (detail.streams.isEmpty()) {
                section("no-streams") {
                    Note(stringResource(R.string.streams_unavailable))
                }
            }
            detail.streams.forEachIndexed { groupIndex, group ->
                section("group-$groupIndex", "group") {
                    Text(
                        group.addonName,
                        style = MaterialTheme.typography.titleSmall,
                        color = Brand.TextBright,
                        modifier = Modifier.padding(horizontal = 16.dp),
                    )
                }
                when (val items = group.items) {
                    is StreamItems.Loading -> items(2, key = { "loading-$groupIndex-$it" }, contentType = { "loading" }) {
                        Placeholder(Modifier.padding(top = SectionGap).padding(horizontal = 16.dp).fillMaxWidth().height(64.dp).clip(Rounded))
                    }
                    is StreamItems.Failed -> section("failed-$groupIndex", "note") {
                        ErrorText(problemText(items.problem))
                    }
                    is StreamItems.Ready -> {
                        if (items.streams.isEmpty()) {
                            section("empty-$groupIndex", "note") {
                                Note(stringResource(R.string.streams_empty))
                            }
                        }
                        if (items.streams.isNotEmpty() && items.order.isEmpty() && items.hidden.toInt() < items.streams.size) {
                            section("no-match-$groupIndex", "note") {
                                Note(stringResource(R.string.streams_no_match))
                            }
                        }
                        items(items.order, key = { "stream-$groupIndex-$it" }, contentType = { "stream" }) { index ->
                            Box(Modifier.padding(top = SectionGap)) {
                                StreamCard(
                                    items.streams[index.toInt()],
                                    group.addonName,
                                    target.computer != null,
                                ) {
                                    onPlay(groupIndex.toUInt(), index)
                                }
                            }
                        }
                        if (items.hidden > 0u) {
                            section("hidden-$groupIndex", "hidden") {
                                Text(
                                    stringResource(R.string.streams_hidden, items.hidden.toInt()),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = Brand.TextFaint,
                                    modifier = Modifier.padding(horizontal = 16.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 8.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            RoundButton(Icon.ARROW_LEFT, false, Brand.TextBright, stringResource(R.string.back), onBack)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (target.computers.isNotEmpty()) TargetButton(target)
                RoundButton(
                    Icon.HEART,
                    detail.favorite,
                    if (detail.favorite) Brand.Accent else Brand.TextBright,
                    stringResource(if (detail.favorite) R.string.favourite_remove else R.string.favourite_add),
                ) {
                    onFavorite(!detail.favorite)
                }
            }
        }
    }
}

private val SectionGap = 20.dp

private fun LazyListScope.section(key: String, contentType: String = key, content: @Composable () -> Unit) {
    item(key = key, contentType = contentType) { Box(Modifier.padding(top = SectionGap)) { content() } }
}

@Composable
private fun Note(text: String) {
    Text(text, color = Brand.TextDim, modifier = Modifier.padding(horizontal = 16.dp))
}

@Composable
private fun RoundButton(icon: Icon, filled: Boolean, tint: Color, label: String, onClick: () -> Unit) {
    IconButton(
        onClick = onClick,
        modifier = Modifier.clip(CircleShape).background(Brand.Scrim),
    ) {
        CineoIcon(icon, filled = filled, tint = tint, label = label)
    }
}

class PlayTarget(
    val computers: List<ComputerView>,
    val computer: String?,
    val onOpen: () -> Unit,
    val onPick: (ComputerView?) -> Unit,
)

@Composable
private fun TargetButton(target: PlayTarget) {
    var open by remember { mutableStateOf(false) }
    val casting = target.computer != null
    Box {
        IconButton(
            onClick = {
                target.onOpen()
                open = true
            },
            modifier = Modifier.clip(CircleShape).background(if (casting) Brand.Accent else Brand.Scrim),
        ) {
            CineoIcon(
                Icon.CAST,
                tint = if (casting) Brand.OnAccent else Brand.TextBright,
                label = stringResource(R.string.remote_play_where),
            )
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            TargetChoice(Icon.DEVICE_MOBILE, stringResource(R.string.remote_this_phone), !casting) {
                open = false
                target.onPick(null)
            }
            target.computers.forEach { computer ->
                TargetChoice(Icon.DEVICE_DESKTOP, computer.name, casting && computer.active) {
                    open = false
                    target.onPick(computer)
                }
            }
        }
    }
}

@Composable
private fun TargetChoice(icon: Icon, name: String, selected: Boolean, onClick: () -> Unit) {
    DropdownMenuItem(
        text = { Text(name, maxLines = 1, color = if (selected) Brand.Accent else Brand.Text) },
        leadingIcon = { CineoIcon(icon, tint = if (selected) Brand.Accent else Brand.TextDim, size = 20.sp) },
        trailingIcon = {
            Box(Modifier.size(20.dp)) {
                if (selected) CineoIcon(Icon.CHECK, tint = Brand.Accent, size = 20.sp)
            }
        },
        onClick = onClick,
    )
}

private val BackdropHeight = 300.dp
private val BackdropDim = Color.Black.copy(alpha = 1f - 150f / 255f)
private val PosterWidth = 120.dp

@Composable
private fun Header(detail: DetailView, images: Images) {
    val width = windowWidth()
    var expanded by rememberSaveable(detail.id) { mutableStateOf(false) }
    val background = detail.background
    Box(Modifier.fillMaxWidth()) {
        if (background != null) {
            Box(Modifier.fillMaxWidth().height(BackdropHeight)) {
                NetImage(images, background, width * 2, Modifier.fillMaxSize(), alignment = BiasAlignment(0f, -0.5f))
                Box(Modifier.fillMaxSize().background(BackdropDim))
                Box(
                    Modifier.fillMaxSize().background(
                        Brush.verticalGradient(0f to Color.Transparent, 0.25f to Color.Transparent, 1f to Brand.Background),
                    ),
                )
                Box(
                    Modifier.fillMaxHeight().fillMaxWidth(0.6f).background(
                        Brush.horizontalGradient(listOf(Brand.Background.copy(alpha = 0.85f), Color.Transparent)),
                    ),
                )
            }
        }
        Column(
            Modifier
                .statusBarsPadding()
                .padding(top = if (background != null) BackdropHeight * 0.4f else 56.dp)
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (detail.name == null && detail.meta is MetaStatus.Loading) {
                Box(Modifier.fillMaxWidth().height(240.dp), contentAlignment = Alignment.Center) { CineoLoading() }
                return@Column
            }
            val name = detail.name ?: detail.id
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Artwork(name, detail.poster, images, PosterWidth * 2, Modifier.width(PosterWidth).aspectRatio(2f / 3f))
                Column(
                    Modifier.weight(1f).padding(top = if (background != null) 16.dp else 0.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        buildAnnotatedString {
                            append(name)
                            detail.releaseInfo?.let {
                                withStyle(SpanStyle(color = Brand.TextDim, fontWeight = FontWeight.Normal, fontSize = 18.sp)) {
                                    append("  $it")
                                }
                            }
                        },
                        style = MaterialTheme.typography.headlineMedium,
                        color = Brand.TextBright,
                    )
                    if (detail.director.isNotEmpty()) {
                        Text(
                            buildAnnotatedString {
                                withStyle(SpanStyle(color = Brand.TextDim)) { append(stringResource(R.string.directed_by)) }
                                append(" ")
                                withStyle(SpanStyle(color = Brand.TextBright, fontWeight = FontWeight.SemiBold)) {
                                    append(detail.director.joinToString(", "))
                                }
                            },
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                    val style = MaterialTheme.typography.bodyMedium
                    FactRow(
                        listOfNotNull<@Composable () -> Unit>(
                            detail.runtime?.let { { Text(it, style = style, color = Brand.TextDim) } },
                            detail.imdbRating?.let { { Rating(it, style, Brand.TextDim) } },
                        ),
                        style,
                    )
                    if (detail.genres.isNotEmpty()) Tags(detail.genres)
                }
            }
            detail.description?.let {
                Text(
                    it,
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 15.sp, lineHeight = 22.sp),
                    color = Brand.Text,
                    maxLines = if (expanded) Int.MAX_VALUE else 4,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .animateContentSize()
                        .clickable { expanded = !expanded },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Tags(items: List<String>) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
        items.forEach {
            Text(
                it,
                style = MaterialTheme.typography.bodySmall,
                color = Brand.Text,
                modifier = Modifier.clip(Brand.Shape).background(Brand.Surface).padding(horizontal = 8.dp, vertical = 3.dp),
            )
        }
    }
}

@Composable
private fun Actions(resume: LibraryItemView?, computer: String?, onResume: () -> Unit) {
    if (resume == null || !resume.resumable) return
    Column(Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PrimaryButton(onClick = onResume, modifier = Modifier.fillMaxWidth()) {
            CineoIcon(
                if (computer != null) Icon.DEVICE_DESKTOP else Icon.PLAYER_PLAY,
                filled = true,
                size = MaterialTheme.typography.titleMedium.fontSize,
            )
            Spacer(Modifier.width(8.dp))
            Text(
                if (computer != null) stringResource(R.string.remote_resume_on, computer) else stringResource(R.string.resume),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Box(Modifier.fillMaxWidth().height(3.dp).clip(CircleShape).background(Brand.Surface)) {
            Box(Modifier.fillMaxWidth(resume.progress).fillMaxHeight().background(Brand.Accent))
        }
    }
}

@Composable
private fun EpisodesHeader(seasons: List<Int>, season: Int?, onSeason: (Int) -> Unit) {
    Column(Modifier.padding(bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        SectionHeader(stringResource(R.string.episodes))
        if (seasons.size > 1) {
            LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(seasons, key = { it }) { number ->
                    Chip(
                        if (number == 0) stringResource(R.string.specials)
                        else stringResource(R.string.season, number),
                        number == season,
                    ) { onSeason(number) }
                }
            }
        }
    }
}

@Composable
private fun Episode(video: VideoView, selected: Boolean, images: Images, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .background(if (selected) Brand.Surface else Color.Transparent)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(128.dp).aspectRatio(16f / 9f).clip(Brand.Shape).background(Brand.Surface)) {
            NetImage(images, video.thumbnail, 128.dp, Modifier.fillMaxSize())
            video.episode?.let {
                Text(
                    "$it",
                    style = MaterialTheme.typography.labelSmall,
                    color = Brand.TextBright,
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .padding(4.dp)
                        .background(Brand.Scrim, Brand.Shape)
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
        }
        Column(Modifier.weight(1f)) {
            Text(
                video.title,
                style = MaterialTheme.typography.bodyMedium,
                color = if (selected) Brand.Accent else Brand.TextBright,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            video.released?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Brand.TextDim) }
        }
    }
}

@Composable
private fun StreamCard(stream: StreamView, addonName: String, onComputer: Boolean, onPlay: () -> Unit) {
    val playable = stream.kind == SourceKind.HTTP || stream.kind == SourceKind.TORRENT
    Row(
        Modifier
            .padding(horizontal = 16.dp)
            .fillMaxWidth()
            .clip(Rounded)
            .background(Brand.Panel)
            .clickable(enabled = playable, onClick = onPlay)
            .padding(horizontal = 10.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            Modifier.size(32.dp).clip(CircleShape).background(if (playable) Brand.Accent else Brand.Surface),
            contentAlignment = Alignment.Center,
        ) {
            CineoIcon(
                if (onComputer) Icon.DEVICE_DESKTOP else Icon.PLAYER_PLAY,
                filled = true,
                tint = if (playable) Brand.OnAccent else Brand.TextFaint,
                size = 16.sp,
            )
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            val quality = stream.quality
            if (quality != null || stream.kind == SourceKind.HTTP) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (quality != null) {
                        QualityBadge(quality)
                        quality.flags.forEach { Tag(it, Brand.TextDim, Color.Transparent, Brand.Rule) }
                    }
                    if (stream.kind == SourceKind.HTTP) Tag(HTTP, Brand.TextDim, Color.Transparent, Brand.Rule)
                }
            }
            Text(
                stream.title ?: addonName,
                style = MaterialTheme.typography.titleSmall,
                color = if (playable) Brand.TextBright else Brand.TextDim,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            stream.name?.let {
                Text(it, style = MaterialTheme.typography.bodySmall, color = Brand.TextDim, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            val text = if (playable) stream.details.joinToString("\n").ifEmpty { null } else unsupportedSourceText(stream.kind)
            text?.let {
                Text(
                    it,
                    style = MaterialTheme.typography.bodySmall,
                    color = Brand.TextFaint,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

private const val HTTP = "HTTP"

private const val STREAM_SEARCH_DELAY_MS = 200L

class StreamFilterActions(
    val query: (String) -> Unit,
    val quality: (Resolution?) -> Unit,
    val addon: (UInt?) -> Unit,
    val sort: (StreamSort) -> Unit,
)

@Composable
private fun StreamFilters(detail: DetailView, actions: StreamFilterActions) {
    val filter = detail.filter
    var query by rememberSaveable(detail.id) { mutableStateOf(filter.query) }
    LaunchedEffect(query) {
        if (query != filter.query) {
            delay(STREAM_SEARCH_DELAY_MS)
            actions.query(query)
        }
    }
    val groups = detail.streams.withIndex().filter { (_, g) -> (g.items as? StreamItems.Ready)?.streams?.isNotEmpty() == true }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        CineoField(
            value = query,
            onValueChange = { query = it },
            placeholder = stringResource(R.string.streams_search),
            leading = Icon.SEARCH,
            trailing = if (query.isEmpty()) null else {
                {
                    IconButton(onClick = { query = "" }) {
                        CineoIcon(Icon.X, tint = Brand.TextDim, label = stringResource(R.string.clear))
                    }
                }
            },
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        )
        LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            item(contentType = "chip") {
                Chip(stringResource(R.string.streams_all), filter.quality == null && filter.addon == null) {
                    actions.quality(null)
                    actions.addon(null)
                }
            }
            items(detail.qualities, contentType = { "chip" }) { resolution ->
                val selected = filter.quality == resolution
                Chip(resolutionLabel(resolution), selected) { actions.quality(if (selected) null else resolution) }
            }
            if (groups.size > 1) {
                items(groups, contentType = { "chip" }) { (index, group) ->
                    val selected = filter.addon?.toInt() == index
                    Chip(group.addonName, selected) { actions.addon(if (selected) null else index.toUInt()) }
                }
            }
        }
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            item(contentType = "label") {
                Text(stringResource(R.string.sort_by), style = MaterialTheme.typography.labelMedium, color = Brand.TextDim)
            }
            items(StreamSort.entries, contentType = { "chip" }) { sort ->
                Chip(stringResource(sortLabel(sort)), filter.sort == sort) { actions.sort(sort) }
            }
        }
    }
}

private fun sortLabel(sort: StreamSort): Int = when (sort) {
    StreamSort.ADDON_ORDER -> R.string.sort_addon_order
    StreamSort.QUALITY -> R.string.sort_quality
    StreamSort.SEEDERS -> R.string.sort_seeders
    StreamSort.SIZE -> R.string.sort_size
}

@Composable
private fun QualityBadge(quality: QualityView) {
    val (ink, fill, border) = when (quality.tier) {
        Tier.ULTRA -> Triple(Brand.OnAccent, Brand.Accent, null)
        Tier.HIGH -> Triple(Brand.Accent, Color.Transparent, Brand.Accent.copy(alpha = 0.7f))
        Tier.STANDARD -> Triple(Brand.TextBright, Brand.Surface, null)
        Tier.LOW -> Triple(Brand.TextDim, Brand.Surface, null)
        Tier.CAM -> Triple(Brand.Warning, Color.Transparent, Brand.Warning)
    }
    Tag(resolutionLabel(quality.resolution), ink, fill, border)
}

@Composable
private fun Tag(text: String, ink: Color, fill: Color, border: Color?) {
    Text(
        text.uppercase(),
        style = TagStyle,
        color = ink,
        modifier = Modifier
            .clip(Brand.Shape)
            .background(fill)
            .then(if (border != null) Modifier.border(1.dp, border, Brand.Shape) else Modifier)
            .padding(horizontal = 5.dp, vertical = 1.dp),
    )
}

private val TagStyle @Composable get() = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp, letterSpacing = 0.6.sp)

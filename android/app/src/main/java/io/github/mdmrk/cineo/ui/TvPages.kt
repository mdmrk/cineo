package io.github.mdmrk.cineo.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R

private val RailWidth = 208.dp

@Composable
fun TvPages(page: Page, onPage: (Page) -> Unit, syncProblem: Boolean, content: @Composable (PaddingValues) -> Unit) {
    val start = remember { FocusRequester() }
    var inRail by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { start.requestFocus() }
    LaunchedEffect(page) { if (inRail) start.requestFocus() }
    Row(Modifier.fillMaxSize().background(Brand.Background)) {
        Column(
            Modifier
                .width(RailWidth)
                .fillMaxHeight()
                .background(Brand.Panel)
                .onFocusChanged { inRail = it.hasFocus }
                .focusProperties { onEnter = { start.requestFocus() } }
                .focusGroup()
                .padding(start = TvEdgeX, end = 12.dp, top = TvEdgeY, bottom = TvEdgeY),
            verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        ) {
            Page.entries.forEach { entry ->
                val selected = entry == page
                val problem = if (syncProblem && entry == Page.SETTINGS) stringResource(R.string.sync_problem) else null
                val ink = when {
                    problem != null -> Brand.Warning
                    selected -> Brand.TextBright
                    else -> Brand.TextDim
                }
                Row(
                    (if (selected) Modifier.focusRequester(start) else Modifier)
                        .fillMaxWidth()
                        .clip(Brand.Shape)
                        .background(if (selected) Brand.Surface else Color.Transparent)
                        .selectable(selected = selected, role = Role.Tab) { onPage(entry) }
                        .semantics { if (problem != null) stateDescription = problem }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    CineoIcon(entry.icon, filled = selected, tint = ink)
                    Text(
                        stringResource(entry.label),
                        color = ink,
                        style = MaterialTheme.typography.labelLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        Box(Modifier.weight(1f).fillMaxHeight().padding(end = TvEdgeX - 16.dp).fitInside(WindowInsetsRulers.Ime.current)) {
            content(PaddingValues(vertical = TvEdgeY))
        }
    }
}

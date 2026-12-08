package io.github.mdmrk.cineo.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.add
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import io.github.mdmrk.cineo.R

enum class Page(val label: Int, val icon: Icon) {
    HOME(R.string.page_home, Icon.HOME),
    SEARCH(R.string.page_search, Icon.SEARCH),
    LIBRARY(R.string.page_library, Icon.BOOKS),
    ADDONS(R.string.page_addons, Icon.PUZZLE),
    SETTINGS(R.string.page_settings, Icon.SETTINGS),
}

@Composable
fun Pages(
    page: Page,
    onPage: (Page) -> Unit,
    syncProblem: Boolean = false,
    bar: @Composable () -> Unit = {},
    content: @Composable (PaddingValues) -> Unit,
) {
    Scaffold(
        containerColor = Brand.Background,
        bottomBar = {
            Column {
            bar()
            NavigationBar(containerColor = Brand.Panel) {
                Page.entries.forEach { entry ->
                    val selected = entry == page
                    val problem = if (syncProblem && entry == Page.SETTINGS) stringResource(R.string.sync_problem) else null
                    NavigationBarItem(
                        selected = selected,
                        onClick = { onPage(entry) },
                        modifier = if (problem != null) Modifier.semantics { stateDescription = problem } else Modifier,
                        icon = {
                            BadgedBox(badge = { if (problem != null) Badge(containerColor = Brand.Warning) }) {
                                CineoIcon(entry.icon, filled = selected)
                            }
                        },
                        label = { Text(stringResource(entry.label), style = MaterialTheme.typography.labelSmall) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = Brand.TextBright,
                            selectedTextColor = Brand.TextBright,
                            unselectedIconColor = Brand.TextDim,
                            unselectedTextColor = Brand.TextDim,
                            indicatorColor = Brand.Surface,
                        ),
                    )
                }
            }
            }
        },
    ) { padding ->
        Box(Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize().fitInside(WindowInsetsRulers.Ime.current)) {
                content(padding)
            }
            Box(
                Modifier.fillMaxWidth()
                    .windowInsetsTopHeight(WindowInsets.statusBars.add(WindowInsets(top = 20.dp)))
                    .background(
                        Brush.verticalGradient(
                            0f to Brand.Background,
                            0.6f to Brand.Background.copy(alpha = 0.85f),
                            1f to Color.Transparent,
                        ),
                    ),
            )
        }
    }
}

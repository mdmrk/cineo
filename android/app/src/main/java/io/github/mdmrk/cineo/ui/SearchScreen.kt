package io.github.mdmrk.cineo.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.PosterView
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 500L

@Composable
fun SearchScreen(
    view: AppView?,
    images: Images,
    onSearch: (String) -> Unit,
    onOpen: (PosterView) -> Unit,
    padding: PaddingValues,
    takeFocus: Boolean = false,
    onFocusTaken: () -> Unit = {},
) {
    var query by rememberSaveable { mutableStateOf(view?.searchQuery.orEmpty()) }
    val focus = LocalFocusManager.current
    val field = remember { FocusRequester() }
    val list = rememberLazyListState()
    LaunchedEffect(takeFocus) { if (takeFocus) list.scrollToItem(0) }
    val tv = LocalTv.current
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(query) {
        if (query.trim() != view?.searchQuery) {
            delay(SEARCH_DELAY_MS)
            onSearch(query)
        }
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        state = list,
        contentPadding = PaddingValues(
            top = padding.calculateTopPadding() + 16.dp,
            bottom = padding.calculateBottomPadding() + 16.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        item(key = "field", contentType = "field") {
            LaunchedEffect(takeFocus) {
                if (takeFocus) {
                    field.requestFocus()
                    onFocusTaken()
                }
            }
            CineoField(
                value = query,
                onValueChange = { query = it },
                placeholder = stringResource(R.string.search_hint),
                modifier = Modifier.focusRequester(field).fillMaxWidth().padding(horizontal = 16.dp),
                leading = Icon.SEARCH,
                trailing = if (query.isEmpty()) null else {
                    {
                        IconButton(modifier = Modifier.focusRing(), onClick = { query = "" }) {
                            CineoIcon(Icon.X, tint = Brand.TextDim, label = stringResource(R.string.clear))
                        }
                    }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = {
                    val shown = query.trim() == view?.searchQuery
                    if (!tv || !shown) onSearch(query)
                    when {
                        !tv -> focus.clearFocus()
                        !shown || !focus.moveFocus(FocusDirection.Down) -> keyboard?.hide()
                    }
                }),
            )
        }
        val rows = view?.search.orEmpty()
        when {
            view?.searchQuery.isNullOrEmpty() -> item(key = "help", contentType = "empty") {
                EmptyText(stringResource(R.string.search_help))
            }
            rows.isEmpty() -> item(key = "unsupported", contentType = "empty") {
                EmptyText(stringResource(R.string.search_unsupported))
            }
            else -> items(rows, key = { it.key }, contentType = { "catalog" }) { row -> CatalogRow(row, images, onOpen) }
        }
    }
}

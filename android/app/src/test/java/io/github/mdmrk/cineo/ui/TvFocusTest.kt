package io.github.mdmrk.cineo.ui

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ComposeUiTestConfig
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import io.github.mdmrk.cineo.rust.AddonView
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.CatalogView
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.NoHandle
import io.github.mdmrk.cineo.rust.PosterShape
import io.github.mdmrk.cineo.rust.PosterView
import io.github.mdmrk.cineo.rust.RowItems
import io.github.mdmrk.cineo.rust.RowView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private class NoCineo : Cineo(NoHandle)

private fun emptyView(): AppView {
    val unsafe = Class.forName("sun.misc.Unsafe")
    val instance = unsafe.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
    return unsafe.getMethod("allocateInstance", Class::class.java).invoke(instance, AppView::class.java) as AppView
}

private fun poster(name: String) =
    PosterView(name, "movie", name, null, PosterShape.POSTER, null, null, null, null, null, emptyList())

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w960dp-h540dp-land-television-xhdpi", application = Application::class)
class TvFocusTest {
    @get:Rule(order = 0)
    val device = object : ExternalResource() {
        override fun before() {
            val app = RuntimeEnvironment.getApplication()
            shadowOf(app.packageManager).addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
        }
    }

    @get:Rule(order = 1)
    val rule = createAndroidComposeRule<ComponentActivity>(ComposeUiTestConfig(inputMode = InputMode.Keyboard))

    private val images = Images(NoCineo())
    private val library = LibraryActions(open = {}, resume = {}, setFavorite = { _, _ -> }, remove = {})
    private val home = emptyView().apply {
        addons = listOf(AddonView("https://addon.example/manifest.json", "Addon", "1.0.0", null, null))
        addonsLoading = 0u
        continueWatching = emptyList()
        board = listOf("a", "b").map { row ->
            RowView(row, "Addon", "Row $row", "movie", RowItems.Ready((1..12).map { poster("$row$it") }))
        }
    }
    private val catalog = CatalogView(
        addonName = "Addon",
        name = "Row a",
        contentType = "movie",
        genres = emptyList(),
        genre = null,
        genreRequired = false,
        items = (1..60).map { poster("c$it") },
        loading = false,
        more = false,
        problem = null,
    )

    private fun press(key: Key, times: Int = 1) = repeat(times) {
        rule.onNode(isRoot()).performKeyInput { pressKey(key) }
        rule.waitForIdle()
    }

    private fun back() {
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
    }

    private fun assertFocused(name: String) {
        val named = hasText(name) or hasContentDescription(name)
        rule.onNode(isFocused() and (named or hasAnyDescendant(named))).assertExists()
    }

    private fun show(content: @Composable () -> Unit) {
        rule.setContent { CineoTheme(tv = true, content = content) }
        rule.waitForIdle()
    }

    private fun showHome() {
        var open by mutableStateOf(false)
        var detail by mutableStateOf(false)
        show {
            val saved = rememberSaveableStateHolder()
            BackHandler(open) { open = false }
            BackHandler(detail) { detail = false }
            if (!detail) {
                TvPages(Page.HOME, {}, syncProblem = false) { padding ->
                    saved.SaveableStateProvider(if (open) "catalog" else "home") {
                        if (open) {
                            CatalogScreen(catalog, images, { open = false }, { detail = true }, {}, {}, padding)
                        } else {
                            TvHomeScreen(home, images, { detail = true }, {}, library) { open = true }
                        }
                    }
                }
            }
        }
    }

    @Test
    fun eachRowKeepsItsOwnPlace() {
        showHome()
        press(Key.DirectionRight)
        assertFocused("a1")
        press(Key.DirectionRight, times = 8)
        assertFocused("a9")
        press(Key.DirectionDown)
        assertFocused("b1")
        press(Key.DirectionRight)
        press(Key.DirectionUp)
        assertFocused("a9")
        press(Key.DirectionDown)
        assertFocused("b2")
    }

    @Test
    fun aDetailPageReturnsToItsCard() {
        showHome()
        press(Key.DirectionRight, times = 4)
        press(Key.DirectionDown)
        press(Key.DirectionRight, times = 2)
        assertFocused("b3")
        press(Key.DirectionCenter)
        back()
        assertFocused("b3")
        press(Key.DirectionUp)
        press(Key.DirectionDown)
        assertFocused("b3")
    }

    @Test
    fun seeAllMovesTheFocusIntoTheCatalogAndBack() {
        showHome()
        press(Key.DirectionRight, times = 13)
        assertFocused("See all")
        press(Key.DirectionCenter)
        assertFocused("Back")
        press(Key.DirectionDown, times = 5)
        press(Key.DirectionRight)
        assertFocused("c22")
        press(Key.DirectionCenter)
        back()
        assertFocused("c22")
        back()
        assertFocused("See all")
    }

    @Test
    fun aSwitchIsOneStopAndOkTurnsIt() {
        var first by mutableStateOf(false)
        show {
            Column {
                Toggle("First", "Help", first) { first = it }
                Toggle("Second", "Help", false) {}
            }
        }
        press(Key.DirectionDown)
        assertFocused("First")
        press(Key.DirectionRight)
        assertFocused("First")
        press(Key.DirectionCenter)
        assertTrue(first)
        press(Key.DirectionDown)
        assertFocused("Second")
    }

    @Test
    fun theKeyboardDoesNotCoverThePage() {
        rule.runOnUiThread { rule.activity.enableEdgeToEdge() }
        show {
            TvPages(Page.SETTINGS, {}, syncProblem = false) { Box(Modifier.fillMaxSize().testTag("page")) { Text("Page") } }
        }
        fun bottom() = rule.onNodeWithTag("page").fetchSemanticsNode().boundsInRoot.bottom
        assertEquals(1080f, bottom())
        rule.runOnUiThread {
            val keyboard = WindowInsetsCompat.Builder()
                .setInsets(WindowInsetsCompat.Type.ime(), Insets.of(0, 0, 0, 500))
                .setVisible(WindowInsetsCompat.Type.ime(), true)
                .build()
            ViewCompat.dispatchApplyWindowInsets(rule.activity.window.decorView, keyboard)
        }
        rule.waitForIdle()
        assertEquals(580f, bottom())
    }
}

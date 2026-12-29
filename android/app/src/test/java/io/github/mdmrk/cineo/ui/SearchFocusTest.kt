package io.github.mdmrk.cineo.ui

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.NoHandle
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class SearchFocusTest {
    @get:Rule(order = 0)
    val device = object : ExternalResource() {
        override fun before() {
            val app = RuntimeEnvironment.getApplication()
            shadowOf(app.packageManager).addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
        }
    }

    @get:Rule(order = 1)
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val images = Images(object : Cineo(NoHandle) {})

    @Test
    fun openingSearchFocusesTheFieldButReturningFromADetailDoesNot() {
        var takeFocus by mutableStateOf(true)
        var detail by mutableStateOf(false)
        rule.setContent {
            CineoTheme(tv = false) {
                val saved = rememberSaveableStateHolder()
                if (!detail) {
                    saved.SaveableStateProvider("search") {
                        SearchScreen(null, images, {}, {}, PaddingValues(), takeFocus) { takeFocus = false }
                    }
                }
            }
        }
        rule.waitForIdle()
        rule.onNode(hasSetTextAction()).assertIsFocused()
        assertFalse(takeFocus)

        rule.runOnUiThread { detail = true }
        rule.waitForIdle()
        rule.runOnUiThread { detail = false }
        rule.waitForIdle()
        rule.onNode(hasSetTextAction()).assertIsNotFocused()
    }
}

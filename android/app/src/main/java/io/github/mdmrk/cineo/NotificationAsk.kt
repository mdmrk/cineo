package io.github.mdmrk.cineo

import android.content.Context
import androidx.core.content.edit

internal fun askForNotifications(granted: Boolean, askedBefore: Boolean): Boolean = !granted && !askedBefore

internal object PlaybackNotificationAsk {
    private const val PREFERENCES = "permissions"
    private const val ASKED = "playback_notifications_asked"

    fun asked(context: Context) =
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).getBoolean(ASKED, false)

    fun markAsked(context: Context) {
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).edit { putBoolean(ASKED, true) }
    }
}

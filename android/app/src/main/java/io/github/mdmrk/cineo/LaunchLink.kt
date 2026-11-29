package io.github.mdmrk.cineo

import android.content.Intent

internal fun launchLink(action: String?, data: String?, restored: Boolean): String? =
    data.takeIf { !restored && action == Intent.ACTION_VIEW }

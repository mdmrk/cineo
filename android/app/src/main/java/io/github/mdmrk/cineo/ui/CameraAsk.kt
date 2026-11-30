package io.github.mdmrk.cineo.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

internal enum class PermissionStep { USE, ASK, SETTINGS }

internal fun permissionStep(granted: Boolean, refused: Boolean, rationale: Boolean): PermissionStep = when {
    granted -> PermissionStep.USE
    refused && !rationale -> PermissionStep.SETTINGS
    else -> PermissionStep.ASK
}

@Composable
internal fun rememberCameraAsk(onResult: (granted: Boolean) -> Unit): () -> Unit {
    val context = LocalContext.current
    val activity = LocalActivity.current
    val result by rememberUpdatedState(onResult)
    var refused by rememberSaveable { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        refused = !granted
        result(granted)
    }
    return {
        val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        val rationale = activity != null &&
            ActivityCompat.shouldShowRequestPermissionRationale(activity, Manifest.permission.CAMERA)
        when (permissionStep(granted, refused, rationale)) {
            PermissionStep.USE -> result(true)
            PermissionStep.ASK -> ask.launch(Manifest.permission.CAMERA)
            PermissionStep.SETTINGS -> context.startActivity(
                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)),
            )
        }
    }
}

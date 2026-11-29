package io.github.mdmrk.cineo.ui

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import io.github.mdmrk.cineo.R
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.RemoteInputException
import io.github.mdmrk.cineo.rust.RemoteLinkView
import io.github.mdmrk.cineo.rust.ComputerView
import io.github.mdmrk.cineo.rust.remoteLink

private const val ADDRESS_HINT = "192.168.1.20:18765"
private const val CODE_HINT = "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"

@Composable
internal fun RemoteSettings(
    computers: List<ComputerView>,
    link: RemoteLinkView?,
    onLinkUsed: () -> Unit,
    onOpen: () -> Unit,
    cineo: Cineo,
) {
    var address by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    val peer = computers.firstOrNull()
    var error by remember { mutableStateOf<RemoteInputException?>(null) }
    var scanning by remember { mutableStateOf(false) }
    var another by rememberSaveable { mutableStateOf(false) }
    var cameraDenied by remember { mutableStateOf(false) }
    var byHand by rememberSaveable { mutableStateOf(false) }
    val context = LocalContext.current
    val hasCamera = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    val askCamera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        cameraDenied = !granted
        scanning = granted
    }
    val pair = { newAddress: String, newCode: String ->
        error = try {
            cineo.remotePair(newAddress, newCode, name)
            name = ""
            address = ""
            code = ""
            another = false
            byHand = false
            null
        } catch (e: RemoteInputException) {
            address = newAddress
            code = newCode
            e
        }
        error == null
    }
    LaunchedEffect(link) {
        if (link != null) {
            address = link.address
            code = link.code
            name = link.name
            error = null
            another = true
            byHand = true
            onLinkUsed()
        }
    }
    if (computers.isNotEmpty()) {
        val several = computers.size > 1
        computers.forEach { computer ->
            ComputerRow(computer, several, onChoose = { cineo.remoteChoose(computer.choice) }, onForget = cineo::remoteForget)
        }
        Divider()
    }
    if (peer != null && !another) {
        TextButton(onClick = { another = true }, modifier = Modifier.padding(horizontal = 8.dp)) {
            Text(stringResource(R.string.remote_pair_other), color = Brand.Accent)
        }
    } else ListItem(
        colors = rowColors,
        supportingContent = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.remote_pair_help), style = MaterialTheme.typography.bodySmall)
                if (cameraDenied) {
                    Text(stringResource(R.string.sync_scan_denied), color = Brand.Warning, style = MaterialTheme.typography.bodySmall)
                }
                if (hasCamera) {
                    Button(
                        onClick = {
                            val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                                PackageManager.PERMISSION_GRANTED
                            if (granted) scanning = true else askCamera.launch(Manifest.permission.CAMERA)
                        },
                        modifier = Modifier.fillMaxWidth(),
                        colors = ButtonDefaults.buttonColors(containerColor = Brand.Accent, contentColor = Brand.OnAccent),
                    ) { Text(stringResource(R.string.sync_scan)) }
                }
                if (hasCamera && !byHand) {
                    TextButton(onClick = { byHand = true }, modifier = Modifier.align(Alignment.CenterHorizontally)) {
                        Text(stringResource(R.string.remote_by_hand), color = Brand.Accent)
                    }
                    return@Column
                }
                CineoField(
                    value = address,
                    onValueChange = { address = it },
                    placeholder = ADDRESS_HINT,
                    modifier = Modifier.fillMaxWidth(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                )
                CineoField(
                    value = code,
                    onValueChange = { code = it },
                    placeholder = CODE_HINT,
                    modifier = Modifier.fillMaxWidth(),
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.Characters,
                        keyboardType = KeyboardType.Ascii,
                    ),
                )
                error?.let { Text(inputError(it), color = Brand.Warning, style = MaterialTheme.typography.bodySmall) }
                OutlinedButton(
                    onClick = { if (pair(address, code)) onOpen() },
                    enabled = address.isNotBlank() && code.isNotBlank(),
                    modifier = Modifier.align(Alignment.End),
                ) { Text(stringResource(R.string.sync_pair), color = Brand.Accent) }
            }
        },
    ) { Text(stringResource(if (peer == null) R.string.remote_pair_title else R.string.remote_pair_other)) }
    if (scanning) {
        QrScanner(
            hint = stringResource(R.string.remote_scan_hint),
            read = ::remoteLink,
            onFound = { found ->
                scanning = false
                cameraDenied = false
                if (pair(found.address, found.code)) onOpen()
            },
            onClose = { scanning = false },
        )
    }
}

@Composable
private fun ComputerRow(computer: ComputerView, several: Boolean, onChoose: () -> Unit, onForget: () -> Unit) {
    ListItem(
        colors = rowColors,
        modifier = if (several) Modifier.clickable(onClick = onChoose) else Modifier,
        leadingContent = {
            if (several) {
                RadioButton(
                    selected = computer.active,
                    onClick = onChoose,
                    colors = RadioButtonDefaults.colors(selectedColor = Brand.Accent),
                )
            } else {
                CineoIcon(Icon.DEVICE_DESKTOP, tint = Brand.Accent, size = 22.sp)
            }
        },
        trailingContent = if (computer.throughSync) {
            null
        } else {
            { TextButton(onClick = onForget) { Text(stringResource(R.string.remote_forget_button), color = Brand.Danger) } }
        },
    ) { Text(computer.name) }
}

@Composable
private fun inputError(error: RemoteInputException): String = stringResource(
    when (error) {
        is RemoteInputException.Address -> R.string.remote_error_address
        is RemoteInputException.CodeLength -> R.string.remote_error_length
        is RemoteInputException.CodeTypo -> R.string.sync_error_typo
        is RemoteInputException.NotACode -> R.string.remote_error_code
    },
)

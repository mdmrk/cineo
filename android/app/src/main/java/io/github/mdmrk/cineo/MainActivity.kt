package io.github.mdmrk.cineo

import io.github.mdmrk.cineo.ui.LocalTv
import io.github.mdmrk.cineo.ui.isTv
import io.github.mdmrk.cineo.ui.TvPages
import io.github.mdmrk.cineo.ui.TvHomeScreen
import io.github.mdmrk.cineo.ui.TvDetailScreen
import androidx.compose.foundation.layout.PaddingValues
import android.Manifest
import android.app.PictureInPictureParams
import android.content.Intent
import android.content.res.Configuration
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.core.util.Consumer
import io.github.mdmrk.cineo.ui.ConnectingScreen
import io.github.mdmrk.cineo.ui.P2pPrompt
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.mdmrk.cineo.rust.PosterView
import io.github.mdmrk.cineo.rust.RemoteLinkView
import io.github.mdmrk.cineo.rust.SyncLinkView
import io.github.mdmrk.cineo.rust.remoteLink
import io.github.mdmrk.cineo.rust.syncLink
import io.github.mdmrk.cineo.ui.RemoteBar
import io.github.mdmrk.cineo.ui.RemoteScreen
import io.github.mdmrk.cineo.ui.rememberRemoteSheet
import io.github.mdmrk.cineo.ui.remoteSheet
import io.github.mdmrk.cineo.ui.LOCAL_NETWORK
import io.github.mdmrk.cineo.ui.localNetworkAllowed
import io.github.mdmrk.cineo.ui.remoteFailureText
import io.github.mdmrk.cineo.rust.RemoteFailure
import android.widget.Toast
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import io.github.mdmrk.cineo.ui.Brand
import io.github.mdmrk.cineo.ui.AddonsScreen
import io.github.mdmrk.cineo.ui.CineoTheme
import io.github.mdmrk.cineo.ui.CatalogScreen
import io.github.mdmrk.cineo.ui.SearchScreen
import io.github.mdmrk.cineo.ui.StreamFilterActions
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import io.github.mdmrk.cineo.ui.DetailScreen
import io.github.mdmrk.cineo.ui.PlayTarget
import io.github.mdmrk.cineo.ui.HomeScreen
import io.github.mdmrk.cineo.ui.Images
import io.github.mdmrk.cineo.ui.LibraryActions
import io.github.mdmrk.cineo.ui.LibraryScreen
import io.github.mdmrk.cineo.ui.Page
import io.github.mdmrk.cineo.ui.Pages
import io.github.mdmrk.cineo.ui.Notices
import io.github.mdmrk.cineo.ui.Pip
import io.github.mdmrk.cineo.ui.PlayerScreen
import io.github.mdmrk.cineo.ui.canPictureInPicture
import io.github.mdmrk.cineo.ui.pictureInPictureParams
import androidx.lifecycle.Lifecycle
import io.github.mdmrk.cineo.ui.SettingsScreen
import io.github.mdmrk.cineo.ui.StartFailed
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val CATALOG_STATE = "catalog"

@Composable
private fun PlaybackForeground(active: Boolean) {
    val context = LocalContext.current
    val tv = LocalTv.current
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(active) {
        if (active) {
            if (!tv && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                    PackageManager.PERMISSION_GRANTED
                val asked = withContext(Dispatchers.IO) { PlaybackNotificationAsk.asked(context) }
                if (askForNotifications(granted, asked)) {
                    PlaybackNotificationAsk.markAsked(context)
                    ask.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            }
            PlaybackService.start(context)
        }
    }
}

class MainActivity : ComponentActivity() {
    private val network by lazy {
        NetworkWatch(this) { renew -> cineo?.networkUsable(renew) }
    }

    private val cineo get() = (application as CineoApplication).cineo

    private val tv by lazy { isTv(this) }

    private var inPip by mutableStateOf(false)
    private var pendingSync by mutableStateOf<SyncLinkView?>(null)
    private var pendingRemote by mutableStateOf<RemoteLinkView?>(null)

    private fun takeLinks(intent: Intent?, restored: Boolean) {
        val link = launchLink(intent?.action, intent?.dataString, restored) ?: return
        syncLink(link)?.let { pendingSync = it }
        if (!tv) remoteLink(link)?.let { pendingRemote = it }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        takeLinks(intent, restored = false)
    }
    private var pipOnLeave: PictureInPictureParams? = null

    private var afterLocalNetwork: (() -> Unit)? = null
    private val askLocalNetwork = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        val next = afterLocalNetwork
        afterLocalNetwork = null
        if (granted) {
            next?.invoke()
        } else {
            Toast.makeText(this, R.string.remote_local_network, Toast.LENGTH_LONG).show()
        }
    }

    private fun sendToComputer(send: suspend () -> Unit, onSent: () -> Unit) {
        if (!localNetworkAllowed(this)) {
            afterLocalNetwork = { sendToComputer(send, onSent) }
            askLocalNetwork.launch(LOCAL_NETWORK)
            return
        }
        lifecycleScope.launch {
            try {
                send()
                onSent()
            } catch (e: RemoteFailure) {
                Toast.makeText(this@MainActivity, remoteFailureText(this@MainActivity, e), Toast.LENGTH_LONG).show()
            }
        }
    }

    override fun onStart() {
        super.onStart()
        network.start()
        cineo?.appVisible(true)
    }

    override fun onStop() {
        network.stop()
        if (!isChangingConfigurations) {
            cineo?.appVisible(false)
        }
        super.onStop()
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) pipOnLeave?.let(::enterPictureInPictureMode)
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        inPip = isInPictureInPictureMode
        if (!inPip && !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            (application as CineoApplication).player?.pause()
        }
    }

    private fun pictureInPicture(pip: Pip) {
        if (!canPictureInPicture()) return
        val params = pictureInPictureParams(pip)
        setPictureInPictureParams(params)
        pipOnLeave = params.takeIf { pip.auto }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)
        val app = application as CineoApplication
        takeLinks(intent, restored = savedInstanceState != null)
        lifecycleScope.launch {
            app.started.first { it != Started.Loading }
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) cineo?.appVisible(true)
        }
        setContent {
            CineoTheme(tv) {
                val startedState by app.started.collectAsStateWithLifecycle()
                when (val started = startedState) {
                    Started.Loading -> Box(Modifier.fillMaxSize().background(Brand.Background))
                    is Started.Running -> {
                        val cineo = started.cineo
                        val view by app.view.collectAsStateWithLifecycle()
                        val player = started.player
                        val images = remember(cineo) { Images(cineo) }
                        DisposableEffect(images) {
                            val trim = Consumer<Int> { images.trim(it) }
                            addOnTrimMemoryListener(trim)
                            onDispose { removeOnTrimMemoryListener(trim) }
                        }
                        var page by rememberSaveable { mutableStateOf(Page.HOME) }
                        var focusSearch by rememberSaveable { mutableStateOf(false) }
                        var remoteOpen by rememberSaveable { mutableStateOf(false) }
                        var catalogOpen by rememberSaveable { mutableStateOf(false) }
                        val sheet = rememberRemoteSheet(remoteOpen)
                        val savedPages = rememberSaveableStateHolder()
                        val current = view
                        val playback = current?.playback
                        val detail = current?.detail
                        LaunchedEffect(pendingSync, pendingRemote) {
                            if (pendingSync != null || pendingRemote != null) {
                                page = Page.SETTINGS
                                remoteOpen = false
                                cineo.closeDetail()
                            }
                        }
                        val remote = current?.remote.takeIf { !tv }
                        var onComputer by rememberSaveable { mutableStateOf(false) }
                        val playTarget = remote.takeIf { onComputer }
                        val connecting = current?.connecting
                        PlaybackForeground(playback != null || connecting != null || current?.torrent != null)
                        LaunchedEffect(inPip, playback == null && connecting == null) {
                            if (inPip && playback == null && connecting == null) moveTaskToBack(true)
                        }
                        UpdateNotification(current?.update, canAsk = !tv && playback == null && connecting == null)
                        when {
                            playback != null -> PlayerScreen(
                                playback = playback,
                                torrent = current.torrent,
                                images = images,
                                cineo = cineo,
                                player = player,
                                inPip = inPip,
                                pipOnLeave = !tv && current.settings.onLeave.value == "pip",
                                onPip = ::pictureInPicture,
                            )
                            connecting != null -> ConnectingScreen(connecting, current.torrent, images, cineo::stopPlayback)
                            detail != null && tv -> {
                                BackHandler { cineo.closeDetail() }
                                TvDetailScreen(
                                    detail = detail,
                                    resume = current.continueWatching.firstOrNull { it.id == detail.id },
                                    images = images,
                                    onResume = { cineo.resume(detail.id) },
                                    onSelectVideo = cineo::selectVideo,
                                    onPlay = { group, stream -> cineo.play(group, stream) },
                                    onFavorite = { cineo.setFavorite(detail.id, it) },
                                )
                            }
                            detail != null -> {
                                BackHandler { cineo.closeDetail() }
                                DetailScreen(
                                    detail = detail,
                                    resume = current.continueWatching.firstOrNull { it.id == detail.id },
                                    images = images,
                                    onBack = cineo::closeDetail,
                                    onResume = {
                                        if (playTarget != null) {
                                            sendToComputer({ cineo.resumeOnComputer(detail.id) }) { remoteOpen = true }
                                        } else {
                                            cineo.resume(detail.id)
                                        }
                                    },
                                    onSelectVideo = cineo::selectVideo,
                                    onPlay = { group, stream ->
                                        if (playTarget != null) {
                                            sendToComputer({ cineo.playOnComputer(group, stream) }) { remoteOpen = true }
                                        } else {
                                            cineo.play(group, stream)
                                        }
                                    },
                                    target = PlayTarget(current.computers, playTarget?.name, cineo::remoteFind) { picked ->
                                        if (picked != null && !picked.active) cineo.remoteChoose(picked.choice)
                                        onComputer = picked != null
                                    },
                                    onFavorite = { cineo.setFavorite(detail.id, it) },
                                    filters = remember(cineo) {
                                        StreamFilterActions(
                                            query = cineo::setStreamQuery,
                                            quality = cineo::setStreamQuality,
                                            addon = cineo::setStreamAddon,
                                            sort = cineo::setStreamSort,
                                        )
                                    },
                                )
                            }
                            else -> {
                                val library = remember(cineo, remote?.name) {
                                    LibraryActions(
                                        computerName = remote?.name,
                                        open = { cineo.openDetail(it.contentType, it.id) },
                                        resume = { cineo.resume(it.id) },
                                        setFavorite = { item, favorite -> cineo.setFavorite(item.id, favorite) },
                                        remove = { cineo.removeFromLibrary(it.id) },
                                        playOnComputer = if (remote != null) {
                                            { item -> sendToComputer({ cineo.resumeOnComputer(item.id) }) { remoteOpen = true } }
                                        } else {
                                            null
                                        },
                                    )
                                }
                                BackHandler(enabled = page != Page.HOME) { page = Page.HOME }
                                val catalog = current?.catalog?.takeIf { catalogOpen && page == Page.HOME }
                                val closeCatalog = {
                                    catalogOpen = false
                                    savedPages.removeState(CATALOG_STATE)
                                }
                                BackHandler(enabled = catalog != null, onBack = closeCatalog)
                                val content: @Composable (PaddingValues) -> Unit = { padding ->
                                    val open = { poster: PosterView ->
                                        cineo.openDetail(poster.contentType, poster.id)
                                    }
                                    savedPages.SaveableStateProvider(if (catalog != null) CATALOG_STATE else page.name) {
                                        when (page) {
                                            Page.HOME -> if (catalog != null) {
                                                CatalogScreen(
                                                    catalog = catalog,
                                                    images = images,
                                                    onBack = closeCatalog,
                                                    onOpen = open,
                                                    onGenre = cineo::setCatalogGenre,
                                                    onLoadMore = cineo::loadMoreCatalog,
                                                    padding = padding,
                                                )
                                            } else if (tv) {
                                                TvHomeScreen(
                                                    view = current,
                                                    images = images,
                                                    onOpen = open,
                                                    onOpenAddons = { page = Page.ADDONS },
                                                    library = library,
                                                    onSeeAll = { row ->
                                                        cineo.openCatalog(row.key)
                                                        catalogOpen = true
                                                    },
                                                )
                                            } else {
                                                HomeScreen(
                                                    view = current,
                                                    images = images,
                                                    onOpen = open,
                                                    onOpenAddons = { page = Page.ADDONS },
                                                    library = library,
                                                    onSeeAll = { row ->
                                                        cineo.openCatalog(row.key)
                                                        catalogOpen = true
                                                    },
                                                    padding = padding,
                                                )
                                            }
                                            Page.SEARCH -> SearchScreen(
                                                current,
                                                images,
                                                cineo::search,
                                                open,
                                                padding,
                                                takeFocus = focusSearch,
                                                onFocusTaken = { focusSearch = false },
                                            )
                                            Page.LIBRARY -> LibraryScreen(current, images, library, padding)
                                            Page.ADDONS -> AddonsScreen(current, images, cineo, padding)
                                            Page.SETTINGS -> current?.let {
                                                SettingsScreen(
                                                    it.settings,
                                                    it.update,
                                                    it.sync,
                                                    pendingSync,
                                                    { pendingSync = null },
                                                    it.computers,
                                                    pendingRemote,
                                                    { pendingRemote = null },
                                                    { remoteOpen = true },
                                                    cineo,
                                                    padding,
                                                )
                                            }
                                        }
                                    }
                                }
                                val onPage = { next: Page ->
                                    closeCatalog()
                                    focusSearch = !tv && next == Page.SEARCH
                                    page = next
                                }
                                val syncProblem = current?.sync?.problem == true
                                if (tv) {
                                    TvPages(page, onPage, syncProblem, content)
                                } else {
                                    Pages(
                                        page,
                                        onPage,
                                        syncProblem = syncProblem,
                                        bar = { RemoteBar(remote.takeIf { !remoteOpen }, cineo, sheet) { remoteOpen = true } },
                                        content = content,
                                    )
                                }
                            }
                        }
                        if (sheet.visible && playback == null && connecting == null) {
                            remote?.let { peer ->
                                Box(Modifier.fillMaxSize().remoteSheet(sheet)) {
                                    BackHandler(enabled = remoteOpen) { remoteOpen = false }
                                    RemoteScreen(peer, current?.computers.orEmpty(), cineo) { remoteOpen = false }
                                }
                            }
                        }
                        if (current?.p2pPrompt == true) {
                            P2pPrompt(onAccept = cineo::acceptP2p, onDecline = cineo::declineP2p)
                        }
                        Notices(current, aboveTabs = playback == null && connecting == null && detail == null, onDismissNotice = cineo::dismissNotice)
                    }
                    is Started.Failed -> StartFailed(started.reason)
                }
            }
        }
    }
}

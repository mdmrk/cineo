package io.github.mdmrk.cineo

import android.annotation.SuppressLint
import android.app.ActivityManager
import android.app.Application
import android.os.StatFs
import android.util.Log
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.Device
import io.github.mdmrk.cineo.rust.StartException
import io.github.mdmrk.cineo.rust.StateListener
import io.github.mdmrk.cineo.ui.isTv
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

class CineoApplication : Application() {
    private val views = MutableStateFlow<AppView?>(null)
    val view: StateFlow<AppView?> = views

    private lateinit var startup: Startup<Started>

    val started: StateFlow<Started> get() = startup.state

    val cineo: Cineo? get() = (started.value as? Started.Running)?.cineo

    val player: Player? get() = (started.value as? Started.Running)?.player

    override fun onCreate() {
        super.onCreate()
        val scope = MainScope()
        startup = Startup(scope, Dispatchers.IO, Started.Loading) {
            Native.init(this)
            try {
                val cineo = Cineo(filesDir.resolve("data").path, cacheDir.path, subtitleFontDir().path, device(), Views(views))
                if (isTv(this)) cineo.alwaysPauseOnLeave()
                Started.Running(cineo, Player(cineo, view, scope))
            } catch (e: StartException) {
                Started.Failed(e.message.orEmpty())
            }
        }
    }

    private fun device(): Device {
        val memory = ActivityManager.MemoryInfo().also { getSystemService(ActivityManager::class.java).getMemoryInfo(it) }
        return Device(StatFs(cacheDir.path).availableBytes.toULong(), memory.totalMem.toULong())
    }

    @SuppressLint("ResourceType")
    private fun subtitleFontDir(): File {
        val dir = filesDir.resolve("fonts")
        if (subtitleFontCurrent(dir, File(applicationInfo.sourceDir).lastModified())) return dir
        try {
            resources.openRawResource(R.font.inter_regular).use { installSubtitleFont(it, dir) }
        } catch (e: IOException) {
            Log.w("Cineo", "cannot install the subtitle font", e)
        }
        return dir
    }

    private class Views(private val flow: MutableStateFlow<AppView?>) : StateListener {
        override fun changed(view: AppView) {
            flow.value = view
        }
    }
}

sealed interface Started {
    data object Loading : Started
    data class Running(val cineo: Cineo, val player: Player) : Started
    data class Failed(val reason: String) : Started
}

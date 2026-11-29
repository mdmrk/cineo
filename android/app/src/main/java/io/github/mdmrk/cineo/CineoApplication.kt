package io.github.mdmrk.cineo

import android.annotation.SuppressLint
import android.app.Application
import android.util.Log
import io.github.mdmrk.cineo.rust.AppView
import io.github.mdmrk.cineo.rust.Cineo
import io.github.mdmrk.cineo.rust.StartException
import io.github.mdmrk.cineo.rust.StateListener
import java.io.File
import java.io.IOException
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

class CineoApplication : Application() {
    private val views = MutableStateFlow<AppView?>(null)
    val view: StateFlow<AppView?> = views

    lateinit var started: Started
        private set

    val cineo: Cineo? get() = (started as? Started.Running)?.cineo

    val player: Player? by lazy { cineo?.let { Player(it, view, MainScope()) } }

    override fun onCreate() {
        super.onCreate()
        Native.init(this)
        started = try {
            Started.Running(
                Cineo(filesDir.resolve("data").path, cacheDir.path, subtitleFontDir().path, Views(views)),
            )
        } catch (e: StartException) {
            Started.Failed(e.message.orEmpty())
        }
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
    data class Running(val cineo: Cineo) : Started
    data class Failed(val reason: String) : Started
}

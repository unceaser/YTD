package com.pylypchuk.uvd

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import java.io.File

/** The choices that are remembered between runs. */
data class Prefs(
    /** 0 = video, 1 = audio only, 2 = photos and GIFs */
    val mode: Int = 0,
    val quality: Int = 3, // 1080p
    val container: Int = 0,
    val audioFormat: Int = 0,
    val subtitles: Boolean = false,
    val embedThumb: Boolean = true,
    val useSignIn: Boolean = false,
    val subLangs: String = "en,uk",
    val concurrency: Int = 2,
    /** 0 = Inter (sans-serif), 1 = Literata (serif) */
    val font: Int = 0,
    /** The folder chosen in Settings (a "tree" address from the system folder picker); empty = Download/UVD. */
    val folderUri: String = "",
    /** That folder's name as shown to the user. */
    val folderLabel: String = "",
) {
    val audio: Boolean get() = mode == 1
    val images: Boolean get() = mode == 2
}

object Settings {
    private lateinit var sp: SharedPreferences
    private lateinit var appContext: Context
    private val _state = MutableStateFlow(Prefs())
    val state: StateFlow<Prefs> = _state

    /** True while a saved sign-in (cookies file) exists. */
    val signedIn = MutableStateFlow(false)

    fun init(context: Context) {
        appContext = context.applicationContext
        sp = appContext.getSharedPreferences("settings", Context.MODE_PRIVATE)
        _state.value = Prefs(
            mode = sp.getInt("mode", if (sp.getBoolean("audio", false)) 1 else 0).coerceIn(0, 2),
            quality = sp.getInt("quality", 3).coerceIn(0, Engine.QUALITY_LABELS.size - 1),
            container = sp.getInt("container", 0).coerceIn(0, Engine.CONTAINERS.size - 1),
            audioFormat = sp.getInt("audioFormat", 0).coerceIn(0, Engine.AUDIO_FORMATS.size - 1),
            subtitles = sp.getBoolean("subtitles", false),
            embedThumb = sp.getBoolean("embedThumb", true),
            useSignIn = sp.getBoolean("useSignIn", false),
            subLangs = sp.getString("subLangs", "en,uk") ?: "en,uk",
            concurrency = sp.getInt("concurrency", 2).coerceIn(1, 4),
            font = sp.getInt("font", 0).coerceIn(0, 1),
            folderUri = sp.getString("folderUri", "") ?: "",
            folderLabel = sp.getString("folderLabel", "") ?: "",
        )
        signedIn.value = cookiesFile().exists()
    }

    fun update(change: (Prefs) -> Prefs) {
        _state.update(change)
        val p = _state.value
        sp.edit()
            .putInt("mode", p.mode).putInt("quality", p.quality).putInt("container", p.container)
            .putInt("audioFormat", p.audioFormat).putBoolean("subtitles", p.subtitles).putBoolean("embedThumb", p.embedThumb)
            .putBoolean("useSignIn", p.useSignIn).putString("subLangs", p.subLangs).putInt("concurrency", p.concurrency)
            .putInt("font", p.font).putString("folderUri", p.folderUri).putString("folderLabel", p.folderLabel)
            .apply()
    }

    /** When yt-dlp was last found to be up to date (milliseconds since 1970; 0 = never). */
    var ytdlpCheckedAt: Long
        get() = sp.getLong("ytdlpCheckedAt", 0L)
        set(value) = sp.edit().putLong("ytdlpCheckedAt", value).apply()

    /** True when yt-dlp hasn't been brought up to date in the last day. */
    fun ytdlpUpdateDue(): Boolean = System.currentTimeMillis() - ytdlpCheckedAt !in 0..24 * 3_600_000L

    /** Whether the app has already asked for permission to show notifications (it asks once). */
    var askedForNotifications: Boolean
        get() = sp.getBoolean("askedForNotifications", false)
        set(value) = sp.edit().putBoolean("askedForNotifications", value).apply()

    /** The saved sign-in. It gives access to the account, so it stays in the app's private storage. */
    fun cookiesFile(): File = File(appContext.filesDir, "account-cookies.txt")

    /** The cookies file to hand to yt-dlp right now, or null. */
    fun activeCookies(): String? = cookiesFile().takeIf { _state.value.useSignIn && it.exists() }?.absolutePath
}

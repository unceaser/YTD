package com.pylypchuk.uvd

import android.app.Application
import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.os.LocaleList
import androidx.appcompat.app.AppCompatDelegate

class UvdApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Settings.init(this)
        Downloads.init(this)
    }
}

/**
 * This context with the interface language chosen in Settings. Screens get that language by
 * themselves; texts shown from the background (notifications, the "download started" message)
 * are read through the application, which would otherwise answer in the phone's language.
 */
fun Context.inAppLanguage(): Context {
    val chosen: LocaleList = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        getSystemService(LocaleManager::class.java)?.applicationLocales ?: LocaleList.getEmptyLocaleList()
    } else {
        LocaleList.forLanguageTags(AppCompatDelegate.getApplicationLocales().toLanguageTags())
    }
    if (chosen.isEmpty) return this
    return createConfigurationContext(Configuration(resources.configuration).apply { setLocales(chosen) })
}

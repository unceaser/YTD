package com.pylypchuk.uvd

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import java.io.File

/** The sites a person can sign in to, with the cookie that only exists once they are signed in. */
enum class Account(val label: String, val loginUrl: String, val checkUrl: String, val loginCookie: String, val cookieUrls: List<String>) {
    YOUTUBE(
        "YouTube",
        "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F",
        "https://www.youtube.com", "LOGIN_INFO",
        listOf("https://www.youtube.com", "https://accounts.google.com", "https://www.google.com"),
    ),
    INSTAGRAM("Instagram", "https://www.instagram.com/accounts/login/", "https://www.instagram.com", "sessionid", listOf("https://www.instagram.com")),
    X("X", "https://x.com/i/flow/login", "https://x.com", "auth_token", listOf("https://x.com", "https://twitter.com")),
    TIKTOK("TikTok", "https://www.tiktok.com/login", "https://www.tiktok.com", "sessionid", listOf("https://www.tiktok.com")),
}

/**
 * Shows the site's own sign-in page inside the app. When the sign-in cookie appears, the cookies
 * are saved as a cookies.txt for yt-dlp and the page closes.
 */
class SignInActivity : AppCompatActivity() {
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var account: Account
    private var webView: WebView? = null
    private var finished = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        account = Account.entries.getOrElse(intent.getIntExtra(EXTRA_ACCOUNT, 0)) { Account.YOUTUBE }

        val hint = TextView(this).apply {
            text = getString(R.string.sign_in_page)
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.parseColor("#15171D"))
            gravity = Gravity.CENTER
            textSize = 14f
            val pad = (12 * resources.displayMetrics.density).toInt()
            setPadding(pad, pad, pad, pad)
        }
        val web = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            // Google refuses to sign in inside pages that announce themselves as an embedded view.
            settings.userAgentString = settings.userAgentString.replace("; wv", "")
            webViewClient = WebViewClient()
        }
        webView = web
        CookieManager.getInstance().setAcceptCookie(true)
        CookieManager.getInstance().setAcceptThirdPartyCookies(web, true)
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
            addView(hint, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            addView(web, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        })
        web.loadUrl(account.loginUrl)
        handler.postDelayed(::check, 1000)
    }

    private fun check() {
        if (finished || isFinishing) return
        if (isSignedIn(account)) {
            finished = true
            // Give the site a moment to finish setting its cookies, then save them all.
            handler.postDelayed({
                CookieManager.getInstance().flush()
                val ok = Cookies.export(this, Settings.cookiesFile())
                if (ok) {
                    Settings.signedIn.value = true
                    Settings.update { it.copy(useSignIn = true) }
                }
                setResult(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED)
                finish()
            }, 2500)
        } else {
            handler.postDelayed(::check, 1000)
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val web = webView
        if (web != null && web.canGoBack()) web.goBack() else super.onBackPressed()
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        webView?.destroy()
        webView = null
        super.onDestroy()
    }

    companion object {
        const val EXTRA_ACCOUNT = "account"

        fun isSignedIn(account: Account): Boolean {
            val cookies = CookieManager.getInstance().getCookie(account.checkUrl).orEmpty()
            return cookies.split(';').any { it.trim().startsWith(account.loginCookie + "=") && it.trim().length > account.loginCookie.length + 1 }
        }

        /** Forgets the saved sign-in and the cookies kept by the in-app sign-in page. */
        fun signOut(context: Context) {
            Settings.cookiesFile().delete()
            CookieManager.getInstance().removeAllCookies(null)
            CookieManager.getInstance().flush()
            Settings.signedIn.value = false
            Settings.update { it.copy(useSignIn = false) }
        }
    }
}

/** Saving the in-app browser's cookies in the cookies.txt format that yt-dlp reads. */
object Cookies {
    data class Cookie(val domain: String, val path: String, val secure: Boolean, val httpOnly: Boolean, val expires: Long, val name: String, val value: String)

    fun toCookiesTxt(cookies: List<Cookie>): String = buildString {
        append("# Netscape HTTP Cookie File\n# Saved by UVD. Keep this file private: it gives access to the signed-in accounts.\n\n")
        for (c in cookies) {
            // A tab or line break would corrupt the file; such cookies don't occur in practice.
            if (c.domain.isEmpty() || c.name.isEmpty() || listOf(c.domain, c.name, c.value, c.path).any { '\t' in it || '\n' in it || '\r' in it }) continue
            fun flag(b: Boolean) = if (b) "TRUE" else "FALSE"
            append(if (c.httpOnly) "#HttpOnly_" else "")
            append(c.domain).append('\t').append(flag(c.domain.startsWith("."))).append('\t')
            append(c.path.ifEmpty { "/" }).append('\t').append(flag(c.secure)).append('\t')
            append(maxOf(c.expires, 0L)).append('\t').append(c.name).append('\t').append(c.value).append('\n')
        }
    }

    /** Chrome keeps cookie times as microseconds since 1601; cookies.txt wants seconds since 1970. */
    fun chromeTimeToUnix(micros: Long): Long = if (micros <= 0) 0 else micros / 1_000_000 - 11_644_473_600L

    fun export(context: Context, target: File): Boolean {
        val cookies = fromDatabase(context).ifEmpty { fromCookieManager() }
        if (cookies.isEmpty()) return false
        return runCatching { target.writeText(toCookiesTxt(cookies)) }.isSuccess
    }

    /** The in-app browser's own cookie store: complete, with domains and expiry dates. */
    private fun fromDatabase(context: Context): List<Cookie> {
        val base = File(context.applicationInfo.dataDir, "app_webview")
        val file = listOf(File(base, "Default/Cookies"), File(base, "Cookies")).firstOrNull { it.exists() } ?: return emptyList()
        return runCatching {
            SQLiteDatabase.openDatabase(file.absolutePath, null, SQLiteDatabase.OPEN_READONLY).use { db ->
                db.rawQuery("SELECT host_key, path, is_secure, is_httponly, expires_utc, name, value FROM cookies", null).use { cursor ->
                    buildList {
                        while (cursor.moveToNext()) {
                            val value = cursor.getString(6).orEmpty()
                            if (value.isEmpty()) continue
                            add(Cookie(cursor.getString(0).orEmpty(), cursor.getString(1).orEmpty(), cursor.getInt(2) != 0, cursor.getInt(3) != 0, chromeTimeToUnix(cursor.getLong(4)), cursor.getString(5).orEmpty(), value))
                        }
                    }
                }
            }
        }.getOrDefault(emptyList())
    }

    /** Fallback: ask for the cookies site by site. This gives names and values only, so the rest is filled in. */
    private fun fromCookieManager(): List<Cookie> {
        val manager = CookieManager.getInstance()
        val inAYear = System.currentTimeMillis() / 1000 + 365L * 24 * 3600
        return Account.entries.flatMap { it.cookieUrls }.distinct().flatMap { url ->
            val host = url.removePrefix("https://")
            val domain = "." + host.removePrefix("www.")
            manager.getCookie(url).orEmpty().split(';').mapNotNull { part ->
                val name = part.substringBefore('=').trim()
                val value = part.substringAfter('=', "").trim()
                if (name.isEmpty() || value.isEmpty()) null else Cookie(domain, "/", true, false, inAYear, name, value)
            }
        }.distinctBy { it.domain to it.name }
    }
}

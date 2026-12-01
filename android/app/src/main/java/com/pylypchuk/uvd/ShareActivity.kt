package com.pylypchuk.uvd

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import java.io.File
import kotlin.concurrent.thread

/**
 * "Share → UVD" from another app. It has no screen of its own: it takes what was shared, starts
 * the download into the folder chosen in Settings, shows a short message and steps aside, so
 * the user stays in the app they were sharing from. Progress and the result arrive as notifications.
 *
 * A shared link (YouTube, TikTok, X, Instagram, a browser…) is downloaded; a shared picture or
 * video file is simply copied into the folder.
 */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = intent?.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
        val files = sharedFiles(intent)
        when {
            // Android 9 and older: the default folder needs a permission only the main screen can ask for.
            Storage.needsLegacyPermission && Storage.usesDefaultFolder &&
                ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED -> {
                toast(R.string.err_storage_permission)
                startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                finish()
            }
            Downloads.linksIn(text).isNotEmpty() -> {
                Downloads.add(text)
                toast(R.string.share_started)
                finish()
            }
            files.isNotEmpty() -> {
                toast(R.string.share_saving)
                // Our right to read the shared files ends with this screen, so copy them first.
                thread {
                    for (uri in files) copyToCache(uri)?.let { Downloads.importFile(it) }
                    runOnUiThread { finish() }
                }
            }
            else -> {
                toast(R.string.share_no_link)
                finish()
            }
        }
    }

    private fun toast(text: Int) = Toast.makeText(applicationContext, inAppLanguage().getString(text), Toast.LENGTH_SHORT).show()

    private fun sharedFiles(intent: Intent?): List<Uri> = when (intent?.action) {
        Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
        else -> emptyList()
    }

    private fun copyToCache(uri: Uri): File? = runCatching {
        var name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }.orEmpty().replace(Regex("[\\\\/:*?\"<>|\\p{Cntrl}]"), "_").trim()
        if (name.isEmpty()) name = "shared-${System.currentTimeMillis()}"
        if ('.' !in name) {
            MimeTypeMap.getSingleton().getExtensionFromMimeType(contentResolver.getType(uri))?.let { name += ".$it" }
        }
        // A folder of its own, so two files with the same name don't overwrite each other.
        val dir = File(cacheDir, "shared/${System.nanoTime()}").apply { mkdirs() }
        val target = File(dir, name)
        contentResolver.openInputStream(uri)!!.use { input -> target.outputStream().use { input.copyTo(it, 1 shl 16) } }
        target.takeIf { it.length() > 0 }
    }.onFailure { Log.w("UVD", "Couldn't read the shared file $uri", it) }.getOrNull()
}

package com.pylypchuk.uvd

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import androidx.documentfile.provider.DocumentFile
import java.io.File
import java.util.Locale

/**
 * Where files go: the download tools work in a private folder, and finished files are moved to
 * the folder chosen in Settings (Download/UVD until one is chosen).
 */
object Storage {
    const val PUBLIC_FOLDER = "UVD"

    /** How the default folder is shown to the user. */
    const val DEFAULT_FOLDER_LABEL = "Download/$PUBLIC_FOLDER"

    /** Private scratch folder for one download. */
    fun workDir(context: Context, jobId: Int): File =
        File(context.getExternalFilesDir(null) ?: context.filesDir, "work/$jobId")

    /** Android 9 and older need the storage permission to write into Download. */
    val needsLegacyPermission: Boolean get() = Build.VERSION.SDK_INT < Build.VERSION_CODES.Q

    fun mimeOf(name: String): String {
        val ext = name.substringAfterLast('.', "").lowercase(Locale.ROOT)
        return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: when (ext) {
            "mkv" -> "video/x-matroska"
            "opus" -> "audio/ogg"
            "m4a" -> "audio/mp4"
            else -> "application/octet-stream"
        }
    }

    /** True when files go to the default Download/UVD rather than a folder chosen in Settings. */
    val usesDefaultFolder: Boolean get() = Settings.state.value.folderUri.isEmpty()

    /** A readable name for a folder picked in the system folder picker, e.g. "Movies/UVD". */
    fun folderLabel(context: Context, tree: Uri): String {
        val id = runCatching { DocumentsContract.getTreeDocumentId(tree) }.getOrNull().orEmpty()
        val path = id.substringAfter(':', "")
        return when {
            path.isNotEmpty() -> path
            else -> DocumentFile.fromTreeUri(context, tree)?.name ?: id
        }
    }

    /**
     * Moves a finished file into the folder chosen in Settings, or Download/UVD when none is chosen
     * (or the chosen one can no longer be written to). [subfolder] is a playlist's name.
     * Returns an address that can be opened, or null if saving failed.
     */
    fun publish(context: Context, file: File, subfolder: String?): Uri? {
        val tree = Settings.state.value.folderUri
        if (tree.isNotEmpty()) publishToTree(context, Uri.parse(tree), file, subfolder)?.let { return it }
        return publishToDownloads(context, file, subfolder)
    }

    private fun publishToTree(context: Context, tree: Uri, file: File, subfolder: String?): Uri? = try {
        var dir = DocumentFile.fromTreeUri(context, tree)?.takeIf { it.canWrite() }
        if (dir != null && subfolder != null) {
            dir = dir.findFile(subfolder)?.takeIf { it.isDirectory } ?: dir.createDirectory(subfolder)
        }
        val doc = dir?.createFile(mimeOf(file.name), file.name)
        if (doc == null) {
            null
        } else {
            try {
                context.contentResolver.openOutputStream(doc.uri)!!.use { out -> file.inputStream().use { it.copyTo(out, 1 shl 16) } }
                file.delete()
                doc.uri
            } catch (e: Exception) {
                doc.delete()
                null
            }
        }
    } catch (e: Exception) {
        null
    }

    private fun publishToDownloads(context: Context, file: File, subfolder: String?): Uri? = try {
        val relative = listOfNotNull(Environment.DIRECTORY_DOWNLOADS, PUBLIC_FOLDER, subfolder).joinToString("/")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
                put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(file.name))
                put(MediaStore.MediaColumns.RELATIVE_PATH, relative)
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            if (uri == null) {
                null
            } else {
                try {
                    resolver.openOutputStream(uri)!!.use { out -> file.inputStream().use { it.copyTo(out, 1 shl 16) } }
                    values.clear()
                    values.put(MediaStore.MediaColumns.IS_PENDING, 0)
                    resolver.update(uri, values, null, null)
                    file.delete()
                    uri
                } catch (e: Exception) {
                    resolver.delete(uri, null, null)
                    null
                }
            }
        } else {
            @Suppress("DEPRECATION")
            val dir = File(Environment.getExternalStorageDirectory(), relative)
            dir.mkdirs()
            var target = File(dir, file.name)
            var n = 2
            while (target.exists()) {
                target = File(dir, "${file.nameWithoutExtension} (${n++}).${file.extension}")
            }
            file.copyTo(target)
            file.delete()
            MediaScannerConnection.scanFile(context, arrayOf(target.absolutePath), null, null)
            // Opening a plain file path from another app is not allowed since Android 7; the media
            // library gives us a shareable address for it.
            mediaUriFor(context, target) ?: Uri.fromFile(target)
        }
    } catch (e: Exception) {
        null
    }

    private fun mediaUriFor(context: Context, file: File): Uri? = try {
        val external = MediaStore.Files.getContentUri("external")
        // Register the file ourselves so the address is available immediately.
        @Suppress("DEPRECATION")
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DATA, file.absolutePath)
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(file.name))
        }
        context.contentResolver.insert(external, values)
    } catch (e: Exception) {
        null
    }
}

package com.pylypchuk.uvd

import android.content.Context
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.ZipInputStream
import kotlin.concurrent.thread

/**
 * Photos and GIFs. yt-dlp only handles video, so image posts go through gallery-dl, which is
 * packed into the app (assets/gallery-dl.zip) and runs on the Python that youtubedl-android
 * brings along. GIFs from X arrive as silent MP4 clips and are turned back into .gif with FFmpeg.
 */
object Gallery {
    private val running = ConcurrentHashMap<Int, Process>()

    private fun nativeDir(context: Context) = File(context.applicationInfo.nativeLibraryDir)

    /** Where youtubedl-android unpacks Python and FFmpeg on first start. */
    private fun packages(context: Context) = File(context.noBackupFilesDir, "youtubedl-android/packages")

    private fun ProcessBuilder.withTools(context: Context, pythonPath: File? = null): ProcessBuilder {
        val p = packages(context)
        environment().apply {
            put("LD_LIBRARY_PATH", "$p/python/usr/lib:$p/ffmpeg/usr/lib")
            put("SSL_CERT_FILE", "$p/python/usr/etc/tls/cert.pem")
            put("PYTHONHOME", "$p/python/usr")
            put("PATH", (System.getenv("PATH") ?: "") + ":" + nativeDir(context).absolutePath)
            put("HOME", context.cacheDir.absolutePath)
            put("TMPDIR", context.cacheDir.absolutePath)
            put("PYTHONDONTWRITEBYTECODE", "1")
            if (pythonPath != null) put("PYTHONPATH", pythonPath.absolutePath)
        }
        return this
    }

    /** Unpacks gallery-dl once per installed version of the app; returns its folder. */
    @Synchronized
    private fun unpacked(context: Context): File {
        val dir = File(context.noBackupFilesDir, "gallery-dl")
        val stamp = File(dir, ".unpacked")
        @Suppress("DEPRECATION")
        val version = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime.toString()
        if (stamp.exists() && stamp.readText() == version) return dir
        dir.deleteRecursively()
        dir.mkdirs()
        val root = dir.canonicalPath + File.separator
        ZipInputStream(context.assets.open("gallery-dl.zip")).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                val target = File(dir, entry.name)
                // Never write outside our own folder, whatever the archive says.
                if (!target.canonicalPath.startsWith(root)) continue
                if (entry.isDirectory) {
                    target.mkdirs()
                } else {
                    target.parentFile?.mkdirs()
                    target.outputStream().use { zip.copyTo(it) }
                }
            }
        }
        stamp.writeText(version)
        return dir
    }

    /**
     * Downloads every photo and GIF of the post into [workDir]. [onCount] is called as files arrive.
     * Returns what gallery-dl printed as errors (empty when all went well).
     */
    fun download(context: Context, jobId: Int, url: String, workDir: File, cookiesFile: String?, onCount: (Int) -> Unit): String {
        val command = listOf(File(nativeDir(context), "libpython.so").absolutePath, "-m", "gallery_dl") +
            Engine.galleryArgs(url, workDir.absolutePath, cookiesFile)
        val process = ProcessBuilder(command).withTools(context, unpacked(context)).start()
        running[jobId] = process
        try {
            val errors = StringBuilder()
            val errorReader = thread { runCatching { process.errorStream.bufferedReader().forEachLine { errors.appendLine(it) } } }
            var count = 0
            runCatching {
                process.inputStream.bufferedReader().forEachLine { line ->
                    if (Engine.isSavedLine(line)) onCount(++count)
                }
            }
            process.waitFor()
            errorReader.join(2000)
            return errors.toString()
        } finally {
            running.remove(jobId)
        }
    }

    /** Stops the download of this job, if one is running. */
    fun cancel(jobId: Int) {
        running.remove(jobId)?.destroy()
    }

    /** Turns a silent clip into a GIF. False if FFmpeg couldn't do it. */
    fun toGif(context: Context, src: File, dest: File): Boolean = runCatching {
        val command = listOf(File(nativeDir(context), "libffmpeg.so").absolutePath) + Engine.gifArgs(src.absolutePath, dest.absolutePath)
        val process = ProcessBuilder(command).withTools(context).redirectErrorStream(true).start()
        process.inputStream.bufferedReader().forEachLine { }
        process.waitFor() == 0 && dest.length() > 0
    }.getOrDefault(false)
}

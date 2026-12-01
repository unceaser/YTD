package com.pylypchuk.uvd

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.ContextCompat
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.File

enum class Status { FETCHING, QUEUED, DOWNLOADING, PROCESSING, DONE, FAILED, CANCELLED }

val Status.isFinished: Boolean get() = this == Status.DONE || this == Status.FAILED || this == Status.CANCELLED
val Status.isRunning: Boolean get() = this == Status.DOWNLOADING || this == Status.PROCESSING

/** What a queue row shows under its title. Texts are looked up when drawn, so they follow the language. */
sealed class Detail {
    /** A fixed text from the string resources, with optional values to fill in. */
    data class Text(val res: Int, val args: List<String> = emptyList()) : Detail()

    /** Text that comes from yt-dlp itself (an error we have no better words for). */
    data class Raw(val text: String) : Detail()

    data class Progress(val downloaded: Double, val total: Double?, val speed: Double?, val eta: Double?) : Detail()

    data class Saved(val bytes: Long) : Detail()

    /** Photos and GIFs: how many files have arrived so far, or were saved when [done]. */
    data class Files(val count: Int, val done: Boolean) : Detail()
}

data class Job(
    val id: Int,
    val url: String,
    /** Set when the link holds several videos (an X or Instagram post): which one this row is. */
    val item: Int? = null,
    /** False until yt-dlp has told us what the link is. */
    val resolved: Boolean = false,
    val opts: Engine.Options,
    /** True when the link turned out to hold no video and the app switched to photos by itself. */
    val autoPhotos: Boolean = false,
    /** With [autoPhotos]: what went wrong with the video, when it was something other than "no video here". */
    val videoError: Detail? = null,
    /** Sub-folder of the download folder (a playlist's name), or null. */
    val subfolder: String? = null,
    val title: String,
    val site: String = "",
    val uploader: String = "",
    val duration: Double? = null,
    val thumbUrl: String? = null,
    val age: Boolean = false,
    val status: Status = Status.FETCHING,
    val progress: Float = 0f,
    val detail: Detail = Detail.Text(R.string.getting_details),
    /** The saved file, once there is one. */
    val uri: Uri? = null,
    val mime: String? = null,
    /** The saved sign-in when the row was added (null: none); it decides the advice in error messages. */
    val cookieSetting: String? = null,
    /** What to make one more attempt with if the current one fails (see [Engine.cookiePlan]). */
    val cookieFallback: List<String?> = emptyList(),
    /** What went wrong on the earlier attempt, kept to report if the other one fails too. */
    val earlierError: String? = null,
)

/** The row's status line as plain text, for notifications. */
fun Job.detailText(context: Context): String = when (val d = detail) {
    is Detail.Text -> context.getString(d.res, *d.args.toTypedArray())
    is Detail.Raw -> d.text
    is Detail.Saved -> context.getString(R.string.saved) + if (d.bytes > 0) "  ·  " + Engine.formatBytes(d.bytes.toDouble()) else ""
    is Detail.Files -> context.getString(if (d.done) R.string.saved_files else R.string.downloading_files, d.count.toString())
    is Detail.Progress -> "${(progress * 100).toInt()}%"
}

sealed class EngineState {
    data object Starting : EngineState()

    /** yt-dlp is replacing itself with a newer version: nothing new starts until it is done. */
    data object Updating : EngineState()
    data object Ready : EngineState()
    data class Failed(val reason: String) : EngineState()
}

/** The download queue. Lives as long as the app process, independent of the screen. */
object Downloads {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private lateinit var app: Context

    private val _jobs = MutableStateFlow<List<Job>>(emptyList())
    val jobs: StateFlow<List<Job>> = _jobs

    val engine = MutableStateFlow<EngineState>(EngineState.Starting)
    val ytdlpVersion = MutableStateFlow("")

    private val lock = Any()
    private var nextId = 1

    /** Which stream of a job is downloading (picture first, then sound) and its format id. */
    private val phases = HashMap<Int, Pair<Int, String>>()
    private val cancelled = HashSet<Int>()

    fun init(context: Context) {
        app = context.applicationContext
        scope.launch(Dispatchers.IO) {
            try {
                // Unpacks the bundled Python, yt-dlp and FFmpeg on first start (takes a few seconds).
                YoutubeDL.getInstance().init(app)
                FFmpeg.getInstance().init(app)
                File(app.getExternalFilesDir(null) ?: app.filesDir, "work").deleteRecursively()
                // Copies of shared files that were being saved when the app was last stopped.
                File(app.cacheDir, "shared").listFiles()?.filter { System.currentTimeMillis() - it.lastModified() > 3_600_000 }?.forEach { it.deleteRecursively() }
                // The yt-dlp that comes with the app is a year behind and can't read TikTok any more; sites
                // change all the time and yt-dlp follows within days. So it updates itself on the first start
                // and then once a day, before anything is downloaded.
                if (Settings.ytdlpUpdateDue()) {
                    engine.value = EngineState.Updating
                    updateNow()
                }
                engine.value = EngineState.Ready
                ytdlpVersion.value = runCatching { YoutubeDL.getInstance().version(app) }.getOrNull().orEmpty()
                pump()
            } catch (e: Throwable) {
                engine.value = EngineState.Failed(e.message ?: e.javaClass.simpleName)
            }
        }
    }

    private fun processId(id: Int) = "uvd-$id"

    private fun edit(id: Int, change: (Job) -> Job) {
        _jobs.update { list -> list.map { if (it.id == id) change(it) else it } }
    }

    private fun job(id: Int): Job? = _jobs.value.firstOrNull { it.id == id }

    private fun currentOptions(): Engine.Options {
        val p = Settings.state.value
        return Engine.Options(p.audio, p.quality, p.container, p.audioFormat, p.subtitles, p.subLangs, p.embedThumb, Settings.activeCookies(), p.images)
    }

    /** Waits until the tools are unpacked and up to date; false if that failed (the reason is in [engine]). */
    private suspend fun engineReady(): Boolean = engine.first { it is EngineState.Ready || it is EngineState.Failed } is EngineState.Ready

    private fun engineFailure(): Detail =
        Detail.Text(R.string.engine_failed, listOf((engine.value as? EngineState.Failed)?.reason.orEmpty()))

    // ------------------------------------------------------------ adding

    /** The links in a piece of text (shared texts often wrap the link in a sentence). */
    fun linksIn(text: String): List<String> =
        Regex("https?://\\S+").findAll(text).map { it.value.trimEnd('.', ',', ')') }.toList()

    private fun siteName(url: String) = when (Engine.siteOf(url)) {
        Engine.Site.YOUTUBE -> "YouTube"
        Engine.Site.TIKTOK -> "TikTok"
        Engine.Site.X -> "X"
        Engine.Site.INSTAGRAM -> "Instagram"
        Engine.Site.OTHER -> ""
    }

    private fun bareLink(url: String) = url.substringAfter("://").removePrefix("www.")

    /** Adds every link found in [text] (links may be separated by spaces or line breaks). */
    fun add(text: String): Int {
        val links = linksIn(text)
        for (link in links) {
            val id = synchronized(lock) { nextId++ }
            val opts = currentOptions()
            // yt-dlp doesn't know TikTok photo posts: their photos come from gallery-dl, their soundtrack
            // from the same post under its /video/ address.
            val tiktokPhotos = Engine.siteOf(link) == Engine.Site.TIKTOK && "/photo/" in link
            val url = if (tiktokPhotos && opts.audio) Engine.tiktokAsVideo(link) else link
            val (first, fallback) = Engine.cookiePlan(opts.cookiesFile, url)
            val job = Job(id = id, url = url, opts = opts.copy(cookiesFile = first), title = url, cookieSetting = opts.cookiesFile, cookieFallback = fallback)
            if (opts.images || (tiktokPhotos && !opts.audio)) {
                // Photo posts have nothing for yt-dlp to describe, so they go straight into the queue.
                _jobs.update { it + job.asPhotos(url) }
            } else {
                _jobs.update { it + job }
                fetch(id)
            }
        }
        if (links.isNotEmpty()) {
            keepAlive()
            pump()
        }
        return links.size
    }

    /**
     * This row as a download of the photos and GIFs of [url]: Photos & GIFs mode, or a link that turned
     * out to hold no video. [title]: the post's title when yt-dlp has told it; [videoError]: what went
     * wrong with the video, to show if there are no photos either.
     */
    private fun Job.asPhotos(url: String, title: String? = null, videoError: Detail? = null): Job {
        // The photo tool starts afresh with the cookie plan (on TikTok: without cookies first).
        val (first, fallback) = Engine.cookiePlan(cookieSetting, url)
        return copy(
            url = url, item = null, opts = opts.copy(images = true, cookiesFile = first), cookieFallback = fallback, earlierError = null,
            autoPhotos = !opts.images, videoError = videoError, resolved = true, title = title ?: bareLink(url), site = siteName(url),
            status = Status.QUEUED, detail = Detail.Text(R.string.waiting),
        )
    }

    /** After a failed attempt, set the row up for one more with the other cookie setting, if that may help. */
    private fun tryOtherCookies(id: Int, raw: String): Boolean {
        val j = job(id) ?: return false
        if (j.cookieFallback.isEmpty() || !Engine.worthOtherCookies(raw, j.opts.cookiesFile != null)) return false
        edit(id) { it.copy(opts = it.opts.copy(cookiesFile = it.cookieFallback.first()), cookieFallback = emptyList(), earlierError = raw) }
        return true
    }

    /** Marks a row as failed, telling the more useful of its attempts' errors. */
    private fun fail(id: Int, raw: String) {
        edit(id) { j ->
            val error = j.earlierError?.let { Engine.tellingError(it, raw) } ?: raw
            j.copy(status = Status.FAILED, detail = explain(error, signedIn = j.cookieSetting != null), earlierError = null)
        }
    }

    /**
     * The details of a link couldn't be read. Before reporting it, try the other cookie setting, then
     * what a post without video does have.
     */
    private fun onFetchFailed(id: Int, raw: String) {
        val now = job(id) ?: return
        if (tryOtherCookies(id, raw)) {
            fetch(id)
            return
        }
        val photo = Engine.tiktokPhotoUrl(raw)
        val problem = Engine.classify(raw)
        val soundtrack = photo?.let { Engine.tiktokAsVideo(it) }?.takeIf { it != now.url }
        when {
            // A short link to a TikTok photo post: its soundtrack is under the post's /video/ address.
            now.opts.audio && soundtrack != null -> {
                val (first, fallback) = Engine.cookiePlan(now.cookieSetting, soundtrack)
                edit(id) { it.copy(url = soundtrack, opts = it.opts.copy(cookiesFile = first), cookieFallback = fallback, earlierError = null) }
                fetch(id)
            }
            // No video behind the link: it is probably a photo or GIF post, so fetch those instead.
            // An error yt-dlp couldn't put a name to is kept, to show if there are no photos either.
            !now.opts.audio && (problem == Engine.Problem.NO_VIDEO || problem == Engine.Problem.UNSUPPORTED || problem == Engine.Problem.OTHER) -> edit(id) {
                it.asPhotos(photo ?: it.url, videoError = if (problem == Engine.Problem.OTHER) explain(raw, signedIn = it.cookieSetting != null) else null)
            }
            else -> {
                fail(id, raw)
                job(id)?.let { Notifier.finished(app, it) }
            }
        }
    }

    /**
     * Saves a file that another app shared as a file rather than as a link. [file] is our own
     * copy of it in the cache folder; it is moved into the download folder.
     */
    fun importFile(file: File) {
        val id = synchronized(lock) { nextId++ }
        val mime = Storage.mimeOf(file.name)
        val opts = currentOptions().copy(images = true)
        _jobs.update {
            it + Job(id = id, url = "", opts = opts, title = file.name, resolved = true, status = Status.PROCESSING, detail = Detail.Text(R.string.saving_file))
        }
        keepAlive()
        scope.launch(Dispatchers.IO) {
            val size = file.length()
            val uri = Storage.publish(app, file, null)
            file.delete()
            if (uri == null) {
                edit(id) { it.copy(status = Status.FAILED, detail = Detail.Text(R.string.err_save)) }
            } else {
                edit(id) {
                    it.copy(status = Status.DONE, progress = 1f, detail = Detail.Saved(size), uri = uri, mime = mime, thumbUrl = if (mime.startsWith("image/")) uri.toString() else null)
                }
            }
            job(id)?.let { Notifier.finished(app, it) }
        }
    }

    private fun fetch(id: Int) {
        val start = job(id) ?: return
        scope.launch(Dispatchers.IO) {
            if (engine.value == EngineState.Updating) {
                edit(id) { if (it.status == Status.FETCHING) it.copy(detail = Detail.Text(R.string.waiting_update)) else it }
            }
            if (!engineReady()) {
                edit(id) { it.copy(status = Status.FAILED, detail = engineFailure()) }
                return@launch
            }
            edit(id) { if (it.status == Status.FETCHING) it.copy(detail = Detail.Text(R.string.getting_details)) else it }
            // The row may have been changed meanwhile (a link rewritten, other cookies chosen).
            val current = job(id) ?: start
            val result = runCatching {
                val request = YoutubeDLRequest(current.url)
                request.addCommands(Engine.infoArgs(current.url, current.opts.cookiesFile))
                val response = YoutubeDL.getInstance().execute(request, processId(id))
                Engine.parseInfo(response.out, current.url)
            }
            val now = job(id) ?: return@launch
            if (now.status != Status.FETCHING) return@launch
            result.fold(
                onSuccess = { fetched -> onFetched(now, fetched) },
                onFailure = { e -> onFetchFailed(id, e.message.orEmpty()) },
            )
            pump()
        }
    }

    private fun onFetched(placeholder: Job, fetched: Engine.Fetched) {
        when (fetched) {
            is Engine.Fetched.Single -> {
                val info = fetched.info
                if (info.audioOnly && !placeholder.opts.audio && Engine.siteOf(info.url) == Engine.Site.TIKTOK) {
                    // A TikTok photo post under its /video/ address: yt-dlp sees only its soundtrack.
                    edit(placeholder.id) { it.asPhotos(info.url.replaceFirst("/video/", "/photo/"), title = info.title).copy(thumbUrl = info.thumbUrl) }
                } else {
                    edit(placeholder.id) { it.withInfo(info, keepUrl = false) }
                }
            }
            is Engine.Fetched.Playlist -> {
                val entries = fetched.entries
                if (entries.isEmpty()) {
                    edit(placeholder.id) { it.copy(status = Status.FAILED, detail = Detail.Text(R.string.err_playlist_empty)) }
                    return
                }
                // Several videos behind one link (an X or Instagram post) can't be addressed by
                // their own links: download them as "video N of the original link" instead.
                fun shared(info: Engine.VideoInfo) =
                    info.url.isEmpty() || info.url == placeholder.url || entries.count { it.url == info.url } > 1
                val samePost = entries.all { shared(it) }
                val subfolder = if (samePost) null else Engine.safeFolderName(fetched.title)
                val rows = entries.map { info ->
                    val id = synchronized(lock) { nextId++ }
                    val item = if (shared(info)) info.index else null
                    // Each video starts with the cookie setting that worked for the list.
                    Job(
                        id = id, url = if (item != null) placeholder.url else info.url, item = item, opts = placeholder.opts, subfolder = subfolder, title = info.title,
                        cookieSetting = placeholder.cookieSetting, cookieFallback = placeholder.cookieFallback,
                    ).withInfo(info, keepUrl = true)
                }
                _jobs.update { list ->
                    val at = list.indexOfFirst { it.id == placeholder.id }
                    if (at < 0) list else list.subList(0, at) + rows + list.subList(at + 1, list.size)
                }
            }
        }
    }

    private fun Job.withInfo(info: Engine.VideoInfo, keepUrl: Boolean) = copy(
        url = if (keepUrl) url else info.url,
        resolved = true,
        title = info.title,
        site = info.site,
        uploader = info.uploader,
        duration = info.duration,
        thumbUrl = info.thumbUrl,
        age = info.ageRestricted,
        status = Status.QUEUED,
        detail = Detail.Text(R.string.waiting),
    )

    // ------------------------------------------------------------ running

    /** Starts queued jobs until the limit of simultaneous downloads is reached. */
    private fun pump() {
        if (engine.value != EngineState.Ready) return
        synchronized(lock) {
            while (true) {
                val list = _jobs.value
                if (list.count { it.status.isRunning } >= Settings.state.value.concurrency.coerceAtLeast(1)) break
                val next = list.firstOrNull { it.status == Status.QUEUED } ?: break
                phases[next.id] = 0 to ""
                if (next.opts.images) {
                    edit(next.id) { it.copy(status = Status.PROCESSING, progress = 0f, detail = Detail.Text(R.string.looking_photos)) }
                    scope.launch(Dispatchers.IO) { runImages(next.id) }
                } else {
                    edit(next.id) { it.copy(status = Status.DOWNLOADING, progress = 0f, detail = Detail.Text(R.string.starting)) }
                    scope.launch(Dispatchers.IO) { run(next.id) }
                }
            }
        }
        keepAlive()
    }

    /** Photos and GIFs of one post, through gallery-dl. */
    private fun runImages(id: Int) {
        val start = job(id) ?: return
        val dir = Storage.workDir(app, id)
        dir.deleteRecursively()
        dir.mkdirs()
        val errors = runCatching {
            Gallery.download(app, id, start.url, dir, start.opts.cookiesFile) { n ->
                edit(id) { if (it.status.isRunning) it.copy(detail = Detail.Files(n, done = false)) else it }
            }
        }.getOrElse { it.message.orEmpty() }
        val wasCancelled = synchronized(lock) { cancelled.remove(id) }
        val now = job(id)
        if (now != null && now.status.isRunning && !wasCancelled) {
            val files = dir.listFiles().orEmpty().filter { it.isFile && it.extension.lowercase() != "part" && it.length() > 0 }.sortedBy { it.name }
            var firstUri: Uri? = null
            var mime: String? = null
            var saved = 0
            for (source in files) {
                val (wanted, convert) = Engine.finalName(source.name)
                var ready = File(dir, wanted)
                if (convert) {
                    // A GIF from X arrives as a silent clip; if it can't be converted it is kept as the MP4 it came as.
                    if (!Gallery.toGif(app, source, ready)) {
                        ready.delete()
                        ready = File(dir, wanted.removeSuffix(".gif") + ".mp4")
                        source.renameTo(ready)
                    }
                } else if (ready != source) {
                    source.renameTo(ready)
                }
                val name = ready.name
                val uri = Storage.publish(app, ready, now.subfolder) ?: continue
                saved++
                if (firstUri == null) {
                    firstUri = uri
                    mime = Storage.mimeOf(name)
                }
            }
            when {
                saved > 0 -> edit(id) {
                    // The first picture doubles as the preview.
                    it.copy(status = Status.DONE, progress = 1f, detail = Detail.Files(saved, done = true), uri = firstUri, mime = mime, thumbUrl = if (mime?.startsWith("image/") == true) firstUri.toString() else it.thumbUrl)
                }
                files.isNotEmpty() -> edit(id) { it.copy(status = Status.FAILED, detail = Detail.Text(R.string.err_save)) }
                // An error (not just "nothing found") that the other cookie setting may get past.
                errors.isNotBlank() && tryOtherCookies(id, errors) -> edit(id) { it.copy(status = Status.QUEUED, detail = Detail.Text(R.string.waiting)) }
                else -> edit(id) {
                    val error = it.earlierError?.let { first -> Engine.tellingError(first, errors) } ?: errors
                    it.copy(status = Status.FAILED, detail = explainGallery(error, it), earlierError = null)
                }
            }
            job(id)?.let { Notifier.finished(app, it) }
        }
        dir.deleteRecursively()
        synchronized(lock) { phases.remove(id) }
        pump()
    }

    private fun explainGallery(errors: String, job: Job): Detail {
        val message = Engine.galleryError(errors)
        val signedIn = job.cookieSetting != null
        val problem = if (message.isEmpty()) Engine.Problem.OTHER else Engine.classify(message)
        // The link was first tried as a video: unless the photo side has something definite to say
        // (it needs a sign-in, the network is down), the video error is the one worth showing.
        if (job.videoError != null && problem != Engine.Problem.LOGIN && problem != Engine.Problem.AGE && problem != Engine.Problem.NETWORK) return job.videoError
        return when (problem) {
            Engine.Problem.LOGIN, Engine.Problem.AGE -> Detail.Text(if (signedIn) R.string.err_login_signed_in else R.string.err_login_signed_out)
            Engine.Problem.NOT_FOUND, Engine.Problem.PRIVATE, Engine.Problem.UNAVAILABLE -> Detail.Text(R.string.err_post_not_found)
            Engine.Problem.UNSUPPORTED -> Detail.Text(if (job.autoPhotos) R.string.err_nothing_found else R.string.err_unsupported)
            Engine.Problem.NETWORK -> Detail.Text(R.string.err_network)
            Engine.Problem.BLOCKED -> Detail.Text(R.string.err_blocked)
            else -> when {
                message.isNotEmpty() -> Detail.Raw(if (message.length > 200) message.take(200) + "…" else message)
                job.autoPhotos -> Detail.Text(R.string.err_nothing_found)
                else -> Detail.Text(R.string.err_no_photos)
            }
        }
    }

    private fun run(id: Int) {
        val start = job(id) ?: return
        val dir = Storage.workDir(app, id)
        dir.deleteRecursively()
        dir.mkdirs()
        var lastUpdate = 0L
        val result = runCatching {
            val request = YoutubeDLRequest(start.url)
            request.addCommands(Engine.downloadArgs(start.opts, dir.absolutePath, start.url, start.item))
            YoutubeDL.getInstance().execute(request, processId(id)) { _, _, line ->
                when (val event = Engine.parseLine(line)) {
                    is Engine.Event.Processing -> edit(id) {
                        if (it.status == Status.DOWNLOADING) it.copy(status = Status.PROCESSING, progress = 1f, detail = Detail.Text(R.string.finishing)) else it
                    }
                    is Engine.Event.Progress -> {
                        // Progress lines arrive many times a second; a few updates a second is plenty.
                        val now = System.currentTimeMillis()
                        if (now - lastUpdate >= 200) {
                            lastUpdate = now
                            onProgress(id, event)
                        }
                    }
                    null -> {}
                }
            }
        }
        val wasCancelled = synchronized(lock) { cancelled.remove(id) }
        val now = job(id)
        if (now != null && now.status.isRunning && !wasCancelled) {
            result.fold(
                onSuccess = { finish(id, dir, now.subfolder) },
                onFailure = { e ->
                    val raw = e.message.orEmpty()
                    if (tryOtherCookies(id, raw)) {
                        edit(id) { it.copy(status = Status.QUEUED, progress = 0f, detail = Detail.Text(R.string.waiting)) }
                    } else {
                        fail(id, raw)
                    }
                },
            )
            job(id)?.let { Notifier.finished(app, it) }
        }
        dir.deleteRecursively()
        synchronized(lock) { phases.remove(id) }
        pump()
    }

    private fun onProgress(id: Int, e: Engine.Event.Progress) {
        // Subtitles and cover images also report progress; ignore those tiny files.
        if (e.total != null && e.total < 256.0 * 1024.0) return
        val phase = synchronized(lock) {
            val old = phases[id] ?: (0 to "")
            val new = when {
                old.second.isEmpty() -> old.first to e.formatId
                old.second != e.formatId -> (old.first + 1) to e.formatId
                else -> old
            }
            phases[id] = new
            new.first
        }
        edit(id) { j ->
            if (!j.status.isRunning) return@edit j
            val fraction = if (e.total != null) (e.downloaded / maxOf(e.total, 1.0)).coerceIn(0.0, 1.0).toFloat() else 0f
            // A video is two downloads (picture, then sound); give the picture most of the bar.
            val overall = when {
                j.opts.audio -> fraction
                phase == 0 -> fraction * 0.92f
                else -> 0.92f + fraction * 0.08f
            }
            j.copy(status = Status.DOWNLOADING, progress = overall, detail = Detail.Progress(e.downloaded, e.total, e.speed, e.eta))
        }
    }

    /** Moves what yt-dlp produced into Download/UVD and marks the row as done. */
    private fun finish(id: Int, dir: File, subfolder: String?) {
        val files = dir.listFiles().orEmpty()
            .filter { it.isFile && it.extension.lowercase() !in setOf("part", "ytdl", "tmp") && it.length() > 0 }
            .sortedByDescending { it.length() }
        var firstUri: Uri? = null
        var mime: String? = null
        var bytes = 0L
        for (file in files) {
            val size = file.length()
            val name = file.name
            val uri = Storage.publish(app, file, subfolder) ?: continue
            if (firstUri == null) {
                firstUri = uri
                mime = Storage.mimeOf(name)
            }
            bytes += size
        }
        if (firstUri == null) {
            edit(id) { it.copy(status = Status.FAILED, detail = Detail.Text(R.string.err_save)) }
        } else {
            edit(id) { it.copy(status = Status.DONE, progress = 1f, detail = Detail.Saved(bytes), uri = firstUri, mime = mime) }
        }
    }

    /** Turns yt-dlp's error text into something a person can act on. [signedIn]: whether the user's sign-in was on. */
    private fun explain(raw: String, signedIn: Boolean): Detail {
        return when (Engine.classify(raw)) {
            Engine.Problem.AGE -> Detail.Text(if (signedIn) R.string.err_age_signed_in else R.string.err_age_signed_out)
            Engine.Problem.GONE -> Detail.Text(R.string.err_gone)
            Engine.Problem.LOGIN -> Detail.Text(if (signedIn) R.string.err_login_signed_in else R.string.err_login_signed_out)
            Engine.Problem.BLOCKED -> Detail.Text(R.string.err_blocked)
            Engine.Problem.NO_VIDEO -> Detail.Text(R.string.err_no_video)
            Engine.Problem.PRIVATE -> Detail.Text(R.string.err_private)
            Engine.Problem.UNAVAILABLE -> Detail.Text(R.string.err_unavailable)
            Engine.Problem.NOT_FOUND -> Detail.Text(R.string.err_post_not_found)
            Engine.Problem.UNSUPPORTED -> Detail.Text(R.string.err_unsupported)
            Engine.Problem.NETWORK -> Detail.Text(R.string.err_network)
            Engine.Problem.OTHER -> Engine.shortError(raw).let { if (it.isEmpty()) Detail.Text(R.string.err_failed) else Detail.Raw(it) }
        }
    }

    // ------------------------------------------------------------ row actions

    fun cancel(id: Int) {
        val j = job(id) ?: return
        if (j.status.isFinished) return
        synchronized(lock) { cancelled.add(id) }
        edit(id) { it.copy(status = Status.CANCELLED, detail = Detail.Text(R.string.cancelled)) }
        scope.launch(Dispatchers.IO) {
            Gallery.cancel(id)
            runCatching { YoutubeDL.getInstance().destroyProcessById(processId(id)) }
            // A row that was only waiting has no process: forget the cancel mark so a retry isn't affected.
            if (!j.status.isRunning) synchronized(lock) { cancelled.remove(id) }
            pump()
        }
    }

    fun retry(id: Int) {
        val j = job(id) ?: return
        if (j.status != Status.FAILED && j.status != Status.CANCELLED) return
        if (j.url.isEmpty()) return // a shared file: there is no link to fetch again
        synchronized(lock) { cancelled.remove(id) }
        // Pick up the current sign-in, so "sign in, then retry" works.
        val setting = Settings.activeCookies()
        val (first, fallback) = Engine.cookiePlan(setting, j.url)
        fun Job.fresh() = copy(opts = opts.copy(cookiesFile = first), cookieSetting = setting, cookieFallback = fallback, earlierError = null, progress = 0f)
        if (j.resolved) {
            edit(id) { it.fresh().copy(status = Status.QUEUED, detail = Detail.Text(R.string.waiting)) }
            pump()
        } else {
            edit(id) { it.fresh().copy(status = Status.FETCHING, detail = Detail.Text(R.string.getting_details)) }
            fetch(id)
        }
        keepAlive()
    }

    fun remove(id: Int) {
        _jobs.update { list -> list.filterNot { it.id == id && it.status.isFinished } }
    }

    fun clearFinished() {
        _jobs.update { list -> list.filterNot { it.status.isFinished } }
    }

    /** Called when the limit of simultaneous downloads goes up. */
    fun settingsChanged() = pump()

    /** While anything is in progress, a foreground service keeps Android from stopping the app. */
    private fun keepAlive() {
        if (_jobs.value.any { !it.status.isFinished }) {
            runCatching { ContextCompat.startForegroundService(app, Intent(app, DownloadService::class.java)) }
        }
    }

    // ------------------------------------------------------------ yt-dlp update

    enum class UpdateResult { UPDATED, UP_TO_DATE, FAILED }

    /** Brings yt-dlp up to date. A failed attempt (no internet, say) is tried again on the next start. */
    private fun updateNow(): UpdateResult {
        val result = try {
            val status = YoutubeDL.getInstance().updateYoutubeDL(app, YoutubeDL.UpdateChannel.STABLE)
            if (status == YoutubeDL.UpdateStatus.ALREADY_UP_TO_DATE) UpdateResult.UP_TO_DATE else UpdateResult.UPDATED
        } catch (e: Throwable) {
            UpdateResult.FAILED
        }
        if (result != UpdateResult.FAILED) Settings.ytdlpCheckedAt = System.currentTimeMillis()
        ytdlpVersion.value = runCatching { YoutubeDL.getInstance().version(app) }.getOrNull().orEmpty()
        return result
    }

    /** The "Check for update" button. New downloads wait meanwhile, so none starts while the program file is being replaced. */
    fun updateYtDlp(done: (UpdateResult) -> Unit) {
        scope.launch(Dispatchers.IO) {
            if (!engine.compareAndSet(EngineState.Ready, EngineState.Updating)) {
                done(UpdateResult.FAILED)
                return@launch
            }
            val result = updateNow()
            engine.value = EngineState.Ready
            pump()
            done(result)
        }
    }
}

package com.pylypchuk.uvd

import org.json.JSONObject
import java.util.Locale

/**
 * Everything about yt-dlp that needs no Android: which arguments to pass, how to read its
 * answers and its progress lines, and how to turn its errors into messages.
 * Kept free of Android classes so it can be unit-tested on a computer.
 */
object Engine {

    val QUALITY_LABELS = listOf("Best", "4K", "1440p", "1080p", "720p", "480p")
    private val QUALITY_HEIGHTS = listOf(0, 2160, 1440, 1080, 720, 480)
    val CONTAINERS = listOf("mp4", "mkv")
    val AUDIO_FORMATS = listOf("mp3", "m4a", "opus", "flac")

    /**
     * yt-dlp can't put a cover into .webm, .flv or .avi and then reports the whole download as failed,
     * although the video is already saved. Such files are rewrapped first; picture and sound are copied as they are.
     */
    private const val REMUX_FOR_COVER = "webm>mkv/flv>mkv/avi>mkv/aac>m4a/wav>mka/aiff>mka"

    private const val PROGRESS_TEMPLATE =
        "download:UVDP|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.format_id)s"
    private const val POST_TEMPLATE = "postprocess:UVDPP|%(progress.postprocessor)s"

    enum class Site { YOUTUBE, TIKTOK, X, INSTAGRAM, OTHER }

    /** Which service a link points to, judged by its host name. */
    fun siteOf(url: String): Site {
        val rest = url.substringAfter("://", url)
        var host = rest.takeWhile { it != '/' && it != '?' && it != '#' }.lowercase(Locale.ROOT)
        host = host.substringAfterLast('@').substringBefore(':')
        fun isDomain(d: String) = host == d || host.endsWith(".$d")
        return when {
            isDomain("youtube.com") || isDomain("youtu.be") || isDomain("youtube-nocookie.com") -> Site.YOUTUBE
            isDomain("tiktok.com") -> Site.TIKTOK
            isDomain("twitter.com") || isDomain("x.com") || isDomain("t.co") -> Site.X
            isDomain("instagram.com") || isDomain("instagr.am") -> Site.INSTAGRAM
            else -> Site.OTHER
        }
    }

    /** A link to one video that merely sits inside a playlist downloads just that video. */
    fun isSingleVideoLink(url: String): Boolean =
        (url.contains("watch?") && url.contains("v=")) || url.contains("youtu.be/") || url.contains("/shorts/")

    data class Options(
        val audio: Boolean,
        val quality: Int,
        val container: Int,
        val audioFormat: Int,
        val subtitles: Boolean,
        val subLangs: String,
        val embedThumb: Boolean,
        /** Path of the saved sign-in (cookies.txt), or null. */
        val cookiesFile: String?,
        /** Photos and GIFs instead of video; those go through gallery-dl (see Gallery.kt). */
        val images: Boolean = false,
    ) {
        /** Short label such as "1080p · MP4" or "Audio · MP3". The arguments are the translated words. */
        fun label(best: String, audioWord: String, photosWord: String = "Photos & GIFs"): String = when {
            images -> photosWord
            audio -> "$audioWord · ${AUDIO_FORMATS[audioFormat].uppercase(Locale.ROOT)}"
            else -> "${if (quality == 0) best else QUALITY_LABELS[quality]} · ${CONTAINERS[container].uppercase(Locale.ROOT)}"
        }
    }

    // ------------------------------------------------------------ cookies (the saved sign-in)

    /**
     * With a saved sign-in: the cookies file to use first, and what to try if that attempt fails
     * (at most one entry; null in it means "without cookies").
     *
     * TikTok goes without cookies first. It answers "403 Forbidden" to signed-in cookies that come
     * with another browser's User-Agent (yt-dlp issue 18045), which is always the case here, and its
     * public posts need no cookies. Everywhere else the sign-in comes first, as it unlocks age-restricted videos.
     */
    fun cookiePlan(cookiesFile: String?, url: String): Pair<String?, List<String?>> = when {
        cookiesFile == null -> null to emptyList()
        siteOf(url) == Site.TIKTOK -> null to listOf(cookiesFile)
        else -> cookiesFile to listOf(null)
    }

    /** After a failed attempt: whether trying again with the other cookie setting makes sense. */
    fun worthOtherCookies(raw: String, usedCookies: Boolean): Boolean = when (classify(raw)) {
        // Only an account opens these: cookies may help, going without them can't.
        Problem.AGE, Problem.LOGIN, Problem.PRIVATE -> !usedCookies
        // Nothing to do with cookies.
        Problem.NETWORK, Problem.UNSUPPORTED, Problem.NO_VIDEO, Problem.GONE -> false
        // Anything else may have been caused by the cookies themselves, like a 403.
        else -> usedCookies
    }

    /** Of the errors of two attempts at the same link, the one that tells the user more. */
    fun tellingError(first: String, second: String): String {
        fun rank(e: String) = when (classify(e)) {
            Problem.AGE, Problem.LOGIN, Problem.PRIVATE -> 1
            Problem.OTHER -> 3
            else -> 2
        }
        return if (rank(second) < rank(first)) second else first
    }

    // ------------------------------------------------------------ TikTok photo posts

    /**
     * A TikTok photo post named in a piece of text. yt-dlp doesn't support photo posts; a short
     * link to one ends in "Unsupported URL: https://www.tiktok.com/@user/photo/123".
     */
    fun tiktokPhotoUrl(text: String): String? =
        text.split(Regex("[\\s\"']+")).map { it.trimEnd('.', ',', ';', ')') }
            .firstOrNull { it.startsWith("https://") && siteOf(it) == Site.TIKTOK && "/photo/" in it }

    /** The same TikTok post under its /video/ address, where yt-dlp finds the soundtrack of a photo post. */
    fun tiktokAsVideo(url: String): String = url.replaceFirst("/photo/", "/video/")

    // ------------------------------------------------------------ photos and GIFs (gallery-dl)

    /** Marks added to file names on X so a GIF clip can be told from a photo afterwards. */
    private const val GIF_MARK = "_animated_gif"
    private const val PHOTO_MARK = "_photo"

    /** Arguments for gallery-dl: every photo and GIF of the post at [url] into [workDir]. */
    fun galleryArgs(url: String, workDir: String, cookiesFile: String?): List<String> {
        val a = mutableListOf("--no-colors", "--no-input", "-D", workDir)
        when (siteOf(url)) {
            // Photos and GIF clips, but not ordinary videos (those belong to Video mode).
            Site.X -> a += listOf("-f", "{tweet_id}_{num}{type:?_//}.{extension}", "--filter", "type != 'video'")
            // Only the pictures of a post; reels and other videos belong to Video mode.
            Site.INSTAGRAM -> a += listOf("-o", "videos=false")
            // Only the pictures of a photo post: no soundtrack file, no videos.
            Site.TIKTOK -> a += listOf("-o", "videos=false", "-o", "audio=false")
            else -> {}
        }
        if (cookiesFile != null) a += listOf("--cookies", cookiesFile)
        a += url
        return a
    }

    /** A line of gallery-dl output: a saved file is a plain path, a skipped one starts with "# ". */
    fun isSavedLine(line: String): Boolean = line.trim().let { it.isNotEmpty() && !it.startsWith("#") }

    /** What a downloaded file should be called, and whether it is a GIF clip that must be converted to .gif. */
    fun finalName(name: String): Pair<String, Boolean> {
        val stem = name.substringBeforeLast('.', name)
        val ext = name.substringAfterLast('.', "")
        fun dot(s: String) = if (ext.isEmpty()) s else "$s.$ext"
        return when {
            stem.endsWith(GIF_MARK) && ext.equals("mp4", ignoreCase = true) -> stem.removeSuffix(GIF_MARK) + ".gif" to true
            stem.endsWith(GIF_MARK) -> dot(stem.removeSuffix(GIF_MARK)) to false
            stem.endsWith(PHOTO_MARK) -> dot(stem.removeSuffix(PHOTO_MARK)) to false
            else -> name to false
        }
    }

    /** FFmpeg arguments that turn a silent clip into a GIF with a clean palette and a sensible size. */
    fun gifArgs(src: String, dest: String): List<String> = listOf(
        "-y", "-loglevel", "error", "-i", src, "-filter_complex",
        "[0:v]fps=20,scale='min(640,iw)':-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5",
        "-loop", "0", dest,
    )

    /** The last error line of gallery-dl's output, without its "[site][error]" prefix. */
    fun galleryError(stderr: String): String =
        stderr.lines().map { it.trim() }.lastOrNull { "[error]" in it }?.substringAfter("[error]")?.trim().orEmpty()

    private fun commonArgs(cookiesFile: String?): MutableList<String> {
        val a = mutableListOf("--no-warnings", "--encoding", "utf-8")
        if (cookiesFile != null) a += listOf("--cookies", cookiesFile)
        return a
    }

    /** Arguments for reading what a link is (one video or a list), without downloading. */
    fun infoArgs(url: String, cookiesFile: String?): List<String> {
        val a = commonArgs(cookiesFile)
        if (isSingleVideoLink(url)) a += "--no-playlist"
        a += listOf("--dump-single-json", "--flat-playlist")
        return a
    }

    /**
     * Arguments for downloading. [item] is set for a post that holds several videos under one
     * link (common on X and Instagram): it picks the n-th video of that link instead of the first.
     */
    fun downloadArgs(o: Options, outDir: String, url: String, item: Int?): List<String> {
        val a = commonArgs(o.cookiesFile)
        if (item != null) a += listOf("--yes-playlist", "--playlist-items", item.toString()) else a += "--no-playlist"
        a += listOf("--newline", "--progress", "--progress-template", PROGRESS_TEMPLATE, "--progress-template", POST_TEMPLATE)
        a += listOf("-P", outDir, "-o", "%(title).120B [%(id)s].%(ext)s", "--embed-metadata")
        if (o.audio) {
            a += listOf("-f", "ba/b", "-x", "--audio-format", AUDIO_FORMATS[o.audioFormat], "--audio-quality", "0")
        } else {
            val h = QUALITY_HEIGHTS[o.quality]
            val res = if (h == 0) "res" else "res:$h"
            val mp4 = CONTAINERS[o.container] == "mp4"
            val sort = when {
                // TikTok: take the best stream it offers. yt-dlp already ranks the
                // watermarked copies below the clean ones, whatever the sort order.
                siteOf(url) == Site.TIKTOK -> res
                // Up to 1080p YouTube offers H.264 + AAC, which plays everywhere.
                mp4 && h in 1..1080 -> "$res,vcodec:h264,acodec:aac"
                mp4 -> "$res,ext:mp4:m4a"
                else -> res
            }
            a += listOf("-f", "bv*+ba/b", "-S", sort, "--merge-output-format", CONTAINERS[o.container])
            val langs = o.subLangs.split(',').map { it.trim() }.filter { it.isNotEmpty() }.joinToString(",")
            if (o.subtitles && langs.isNotEmpty()) {
                a += listOf("--write-subs", "--write-auto-subs", "--sub-langs", langs, "--embed-subs")
            }
        }
        if (o.embedThumb) {
            if (!o.audio) a += listOf("--remux-video", REMUX_FOR_COVER)
            a += listOf("--embed-thumbnail", "--convert-thumbnails", "jpg")
        }
        return a
    }

    // ------------------------------------------------------------ metadata

    data class VideoInfo(
        val id: String,
        val title: String,
        val url: String,
        val uploader: String,
        val duration: Double?,
        val thumbUrl: String?,
        val ageRestricted: Boolean,
        /** "YouTube", "TikTok", "X", "Instagram", or yt-dlp's own name for other sites. */
        val site: String,
        /** Position inside its playlist or multi-video post (1-based); 0 for a single video. */
        val index: Int,
        /** Every format is sound only (a TikTok photo post looks like this to yt-dlp). */
        val audioOnly: Boolean = false,
    )

    sealed class Fetched {
        data class Single(val info: VideoInfo) : Fetched()
        data class Playlist(val title: String, val entries: List<VideoInfo>) : Fetched()
    }

    private fun JSONObject.str(key: String): String = if (isNull(key)) "" else optString(key, "")

    private fun videoFrom(v: JSONObject, fallbackUrl: String, index: Int): VideoInfo {
        val id = v.str("id")
        val key = v.str("extractor_key").ifEmpty { v.str("ie_key") }
        val extractor = key.lowercase(Locale.ROOT)
        val site = when {
            "youtube" in extractor -> "YouTube"
            "tiktok" in extractor -> "TikTok"
            "twitter" in extractor -> "X"
            "instagram" in extractor -> "Instagram"
            extractor == "generic" -> ""
            else -> key
        }
        val url = v.str("webpage_url").ifEmpty { v.str("url") }.ifEmpty { fallbackUrl }
        val thumb: String? = if ("youtube" in extractor && id.isNotEmpty()) {
            "https://i.ytimg.com/vi/$id/mqdefault.jpg" // small, always-JPEG preview
        } else {
            v.str("thumbnail").ifEmpty {
                val list = v.optJSONArray("thumbnails")
                if (list != null && list.length() > 0) list.optJSONObject(list.length() - 1)?.str("url").orEmpty() else ""
            }.ifEmpty { null }
        }
        return VideoInfo(
            id = id,
            title = v.str("title").ifEmpty { url },
            url = url,
            uploader = v.str("uploader").ifEmpty { v.str("channel") },
            duration = if (v.isNull("duration")) null else v.optDouble("duration").takeIf { !it.isNaN() },
            thumbUrl = thumb,
            ageRestricted = v.optInt("age_limit", 0) >= 18,
            site = site,
            index = index,
            audioOnly = v.optJSONArray("formats").let { f ->
                f != null && f.length() > 0 && (0 until f.length()).all { f.optJSONObject(it)?.str("vcodec") == "none" }
            },
        )
    }

    /** Reads yt-dlp's `--dump-single-json` answer. */
    fun parseInfo(json: String, sourceUrl: String): Fetched {
        val v = JSONObject(json)
        if (v.str("_type") != "playlist") return Fetched.Single(videoFrom(v, sourceUrl, 0))
        val list = v.optJSONArray("entries")
        val entries = buildList {
            if (list != null) for (i in 0 until list.length()) {
                val e = list.optJSONObject(i) ?: continue
                add(videoFrom(e, "", i + 1))
            }
        }
        return Fetched.Playlist(v.str("title").ifEmpty { "Playlist" }, entries)
    }

    // ------------------------------------------------------------ progress

    sealed class Event {
        data class Progress(val downloaded: Double, val total: Double?, val speed: Double?, val eta: Double?, val formatId: String) : Event()
        data object Processing : Event()
    }

    /** One line of yt-dlp output, if it is one of ours. */
    fun parseLine(raw: String): Event? {
        val line = raw.trim()
        if (line.startsWith("UVDPP|")) return Event.Processing
        if (!line.startsWith("UVDP|")) return null
        val p = line.removePrefix("UVDP|").split('|')
        if (p.size < 6) return null
        fun num(s: String) = s.trim().toDoubleOrNull()?.takeIf { it.isFinite() }
        val downloaded = num(p[0]) ?: return null
        return Event.Progress(downloaded, num(p[1]) ?: num(p[2]), num(p[3]), num(p[4]), p[5].trim())
    }

    // ------------------------------------------------------------ errors

    /**
     * GONE is TikTok's "IP address is blocked": its status 10204, which TikTok's own page reports as a
     * deleted post ("status_deleted") or one only its author can see ("status_self_see").
     */
    enum class Problem { AGE, GONE, BLOCKED, LOGIN, NO_VIDEO, PRIVATE, UNAVAILABLE, NOT_FOUND, UNSUPPORTED, NETWORK, OTHER }

    /** Sorts the error text of yt-dlp or gallery-dl into the handful of cases the app explains to the user. */
    fun classify(raw: String): Problem {
        val low = raw.lowercase(Locale.ROOT)
        fun has(vararg parts: String) = parts.any { it in low }
        return when {
            has("confirm your age", "age-restricted", "inappropriate for some users", "not be comfortable for some audiences") -> Problem.AGE
            has("ip address is blocked") && has("tiktok") -> Problem.GONE
            has("ip address is blocked") -> Problem.BLOCKED
            has("not a bot", "sign in to confirm", "nsfw", "requires authentication", "login required", "log in for access", "log into",
                "requiring login", "use --cookies", "login page", "rate-limit reached", "authentication is required",
                "authrequired", "authenticationerror", "authorizationerror", "cookies needed") -> Problem.LOGIN
            // Posts without a video, as each site words it. (YouTube's "No video formats found" is about
            // access, not about the post, and stays out of this.)
            has("no video could be found", "is not a video", "no video in this", "no video found", "no media found") -> Problem.NO_VIDEO
            has("notfounderror", "could not be found") -> Problem.NOT_FOUND
            has("private video") -> Problem.PRIVATE
            has("video unavailable", "is not available") -> Problem.UNAVAILABLE
            has("unsupported url", "is not a valid url") -> Problem.UNSUPPORTED
            has("getaddrinfo", "timed out", "connection", "unable to resolve", "network is unreachable") -> Problem.NETWORK
            else -> Problem.OTHER
        }
    }

    /** The last "ERROR: …" line of yt-dlp's output, shortened and without its "[site] id:" prefix. */
    fun shortError(raw: String): String {
        val line = raw.lines().map { it.trim() }.lastOrNull { it.startsWith("ERROR") } ?: raw.trim().lines().lastOrNull().orEmpty()
        var msg = line.removePrefix("ERROR:").trim()
        if (msg.startsWith("[")) {
            val afterTag = msg.substringAfter("] ", msg)
            msg = afterTag.substringAfter(": ", afterTag)
        }
        return if (msg.length > 200) msg.take(200) + "…" else msg
    }

    // ------------------------------------------------------------ formatting

    fun formatBytes(b: Double): String {
        val units = listOf("KB", "MB", "GB", "TB")
        var v = b / 1024.0
        var i = 0
        while (v >= 1024.0 && i < units.size - 1) {
            v /= 1024.0
            i++
        }
        return if (v >= 100.0 || i == 0) String.format(Locale.ROOT, "%.0f %s", v, units[i]) else String.format(Locale.ROOT, "%.1f %s", v, units[i])
    }

    fun formatDuration(secs: Double): String {
        val t = Math.round(maxOf(secs, 0.0))
        val h = t / 3600
        val m = (t % 3600) / 60
        val s = t % 60
        return if (h > 0) String.format(Locale.ROOT, "%d:%02d:%02d", h, m, s) else String.format(Locale.ROOT, "%d:%02d", m, s)
    }

    /** Makes a playlist title safe to use as a folder name. */
    fun safeFolderName(name: String): String {
        val cleaned = name.map { c -> if (c.isISOControl() || c in "<>:\"/\\|?*") '_' else c }.joinToString("")
        val trimmed = cleaned.trim().trimEnd('.').take(80).trim()
        return trimmed.ifEmpty { "Playlist" }
    }
}

package com.pylypchuk.uvd

import com.pylypchuk.uvd.Engine.Event
import com.pylypchuk.uvd.Engine.Fetched
import com.pylypchuk.uvd.Engine.Problem
import com.pylypchuk.uvd.Engine.Site
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EngineTest {
    private val opts = Engine.Options(audio = false, quality = 3, container = 0, audioFormat = 0, subtitles = false, subLangs = "en, uk", embedThumb = true, cookiesFile = null)

    private fun List<String>.hasPair(k: String, v: String) = (0 until size - 1).any { this[it] == k && this[it + 1] == v }

    @Test fun sites() {
        assertEquals(Site.TIKTOK, Engine.siteOf("https://www.tiktok.com/@user/video/123"))
        assertEquals(Site.TIKTOK, Engine.siteOf("https://vm.tiktok.com/ZMabc/"))
        assertEquals(Site.X, Engine.siteOf("https://mobile.twitter.com/user/status/1?s=20"))
        assertEquals(Site.YOUTUBE, Engine.siteOf("https://youtu.be/abc"))
        assertEquals(Site.INSTAGRAM, Engine.siteOf("https://www.instagram.com/reel/Cabc123/"))
        assertEquals(Site.OTHER, Engine.siteOf("https://netflix.com/x.com/tiktok.com"))
        assertEquals(Site.OTHER, Engine.siteOf("https://notx.com/a"))
        assertTrue(Engine.isSingleVideoLink("https://www.youtube.com/watch?v=abc&list=PL1"))
        assertFalse(Engine.isSingleVideoLink("https://www.youtube.com/playlist?list=PL1"))
    }

    @Test fun flacAndCoverRemux() {
        val flac = Engine.downloadArgs(opts.copy(audio = true, audioFormat = 3), "/out", "u", null)
        assertTrue(flac.hasPair("--audio-format", "flac") && "--embed-thumbnail" in flac)
        assertFalse("audio is converted, not remuxed", "--remux-video" in flac)
        assertEquals("Audio · FLAC", opts.copy(audio = true, audioFormat = 3).label("Best", "Audio"))
        // A video is rewrapped where yt-dlp can't embed a cover, and only when a cover is wanted.
        val video = Engine.downloadArgs(opts, "/out", "u", null)
        assertTrue(video.indexOf("--remux-video") in 0 until video.indexOf("--embed-thumbnail"))
        assertFalse("--remux-video" in Engine.downloadArgs(opts.copy(embedThumb = false), "/out", "u", null))
    }

    @Test fun cookiesFirstOrLast() {
        val tt = "https://www.tiktok.com/@u/video/1"
        assertEquals(null to listOf("/c.txt"), Engine.cookiePlan("/c.txt", tt))
        assertEquals("/c.txt" to listOf(null), Engine.cookiePlan("/c.txt", "https://youtu.be/a"))
        assertEquals(null to emptyList<String?>(), Engine.cookiePlan(null, tt))

        val forbidden = "ERROR: [TikTok] 7705071818968730898: Unable to download webpage: HTTP Error 403: Forbidden"
        assertTrue(Engine.worthOtherCookies(forbidden, true) && !Engine.worthOtherCookies(forbidden, false))
        val login = "ERROR: [TikTok] 1: TikTok is requiring login for access to this content"
        assertTrue(Engine.worthOtherCookies(login, false) && !Engine.worthOtherCookies(login, true))
        for (hopeless in listOf("ERROR: Unsupported URL: https://example.com/a", "ERROR: [TikTok] 1: Your IP address is blocked from accessing this post")) {
            assertFalse(Engine.worthOtherCookies(hopeless, true) || Engine.worthOtherCookies(hopeless, false))
        }
        assertEquals(login, Engine.tellingError(login, forbidden))
        assertEquals(login, Engine.tellingError(forbidden, login))
    }

    @Test fun tiktokPosts() {
        val e = "ERROR: Unsupported URL: https://www.tiktok.com/@nasa/photo/7701866987609197837"
        assertEquals("https://www.tiktok.com/@nasa/photo/7701866987609197837", Engine.tiktokPhotoUrl(e))
        assertNull(Engine.tiktokPhotoUrl("ERROR: Unsupported URL: https://example.com/photo/1"))
        assertEquals("https://www.tiktok.com/@nasa/video/77", Engine.tiktokAsVideo("https://www.tiktok.com/@nasa/photo/77"))
        // TikTok's 10204 is a deleted or private post, not a blocked connection.
        assertEquals(Problem.GONE, Engine.classify("ERROR: [TikTok] 7656316584696319239: Your IP address is blocked from accessing this post"))
        assertEquals(Problem.BLOCKED, Engine.classify("ERROR: [youtube] a: Your IP address is blocked"))
        // A photo post seen through yt-dlp: nothing but its soundtrack.
        val photo = """{"id":"7","title":"t","webpage_url":"https://www.tiktok.com/@nasa/video/7","extractor_key":"TikTok","formats":[{"format_id":"audio","vcodec":"none","acodec":"aac"}]}"""
        val clip = """{"id":"8","title":"t","webpage_url":"https://www.tiktok.com/@nasa/video/8","extractor_key":"TikTok","formats":[{"format_id":"audio","vcodec":"none"},{"format_id":"h264_540p","vcodec":"h264"}]}"""
        assertTrue((Engine.parseInfo(photo, "src") as Fetched.Single).info.audioOnly)
        assertFalse((Engine.parseInfo(clip, "src") as Fetched.Single).info.audioOnly)
        // Posts without a video, as each site words it; YouTube's "no formats" is about access instead.
        for (noVideo in listOf(
            "ERROR: [twitter] 1: No video could be found in this tweet", "ERROR: [Instagram] C1: There is no video in this post",
            "ERROR: [facebook] 1: No video found", "ERROR: [Reddit] x: No media found",
        )) assertEquals(noVideo, Problem.NO_VIDEO, Engine.classify(noVideo))
        assertEquals(Problem.OTHER, Engine.classify("ERROR: [youtube] a: No video formats found!"))
    }

    @Test fun photosAndGifs() {
        val x = Engine.galleryArgs("https://x.com/user/status/1", "/work", "/c.txt")
        assertTrue(x.hasPair("-D", "/work") && x.hasPair("--filter", "type != 'video'") && x.hasPair("--cookies", "/c.txt"))
        assertEquals("https://x.com/user/status/1", x.last())
        assertTrue(Engine.galleryArgs("https://www.instagram.com/p/C1/", "/work", null).hasPair("-o", "videos=false"))
        assertTrue(Engine.galleryArgs("https://www.tiktok.com/@u/photo/1", "/work", null).hasPair("-o", "audio=false"))
        assertFalse("--cookies" in Engine.galleryArgs("https://example.com/a", "/work", null))

        // A GIF from X arrives as a silent clip and is converted; photos only lose their mark.
        assertEquals("12_1.gif" to true, Engine.finalName("12_1_animated_gif.mp4"))
        assertEquals("12_2.jpg" to false, Engine.finalName("12_2_photo.jpg"))
        assertEquals("picture.png" to false, Engine.finalName("picture.png"))
        assertEquals("noext" to false, Engine.finalName("noext"))

        assertTrue(Engine.isSavedLine("/work/a.jpg"))
        assertFalse(Engine.isSavedLine("# /work/a.jpg") || Engine.isSavedLine("  "))

        val err = "[twitter][info] something\n[twitter][error] AuthRequired: authenticated cookies needed to access this timeline\n"
        assertEquals("AuthRequired: authenticated cookies needed to access this timeline", Engine.galleryError(err))
        assertEquals(Problem.LOGIN, Engine.classify(Engine.galleryError(err)))
        assertEquals(Problem.NOT_FOUND, Engine.classify("NotFoundError: Requested tweet could not be found"))
        assertEquals("", Engine.galleryError("[twitter][warning] only a warning"))
        assertEquals("Photos", opts.copy(images = true).label("Best", "Audio", "Photos"))
    }

    @Test fun videoArguments() {
        val a = Engine.downloadArgs(opts, "/out", "https://www.youtube.com/watch?v=1", null)
        assertTrue(a.hasPair("-S", "res:1080,vcodec:h264,acodec:aac"))
        assertTrue(a.hasPair("--merge-output-format", "mp4"))
        assertTrue("--no-playlist" in a && "--embed-thumbnail" in a)
        assertFalse("--write-subs" in a || "--cookies" in a)

        val best = Engine.downloadArgs(opts.copy(quality = 0, container = 1, subtitles = true, cookiesFile = "/c.txt"), "/out", "u", null)
        assertTrue(best.hasPair("-S", "res") && best.hasPair("--sub-langs", "en,uk") && best.hasPair("--cookies", "/c.txt"))
        assertTrue(Engine.downloadArgs(opts.copy(quality = 1), "/out", "u", null).hasPair("-S", "res:2160,ext:mp4:m4a"))

        // TikTok: no codec preference, so the best stream wins.
        assertTrue(Engine.downloadArgs(opts, "/out", "https://www.tiktok.com/@u/video/1", null).hasPair("-S", "res:1080"))

        // Second video of a multi-video post.
        val second = Engine.downloadArgs(opts, "/out", "https://x.com/u/status/1", 2)
        assertTrue(second.hasPair("--playlist-items", "2") && "--yes-playlist" in second && "--no-playlist" !in second)
    }

    @Test fun audioArguments() {
        val o = opts.copy(audio = true, audioFormat = 1, subtitles = true)
        val a = Engine.downloadArgs(o, "/out", "u", null)
        assertTrue(a.hasPair("--audio-format", "m4a") && "-x" in a)
        assertFalse("--embed-subs" in a)
        assertEquals("Audio · M4A", o.label("Best", "Audio"))
        assertEquals("1080p · MP4", opts.label("Best", "Audio"))
        assertEquals("Найкраща · MKV", opts.copy(quality = 0, container = 1).label("Найкраща", "Аудіо"))
    }

    @Test fun infoArguments() {
        assertTrue("--no-playlist" in Engine.infoArgs("https://youtu.be/abc", null))
        assertFalse("--no-playlist" in Engine.infoArgs("https://x.com/u/status/1", null))
    }

    @Test fun progressLines() {
        assertEquals(Event.Progress(1048576.0, 10485760.0, 524288.5, 18.0, "137"), Engine.parseLine("UVDP|1048576|10485760|NA|524288.5|18|137\n"))
        assertEquals(Event.Progress(100.0, 2000.0, null, null, "251"), Engine.parseLine("UVDP|100|NA|2000.0|NA|NA|251"))
        assertEquals(Event.Processing, Engine.parseLine("UVDPP|Merger"))
        assertNull(Engine.parseLine("[download] something"))
        assertNull(Engine.parseLine("UVDP|NA|NA"))
    }

    @Test fun metadata() {
        val single = Engine.parseInfo("""{"id":"abc","title":"T","webpage_url":"https://www.youtube.com/watch?v=abc","extractor_key":"Youtube","uploader":"U","duration":75,"age_limit":18}""", "src")
        single as Fetched.Single
        assertEquals("T", single.info.title)
        assertTrue(single.info.ageRestricted)
        assertEquals("https://i.ytimg.com/vi/abc/mqdefault.jpg", single.info.thumbUrl)
        assertEquals("YouTube", single.info.site)

        val list = Engine.parseInfo("""{"_type":"playlist","title":"PL","entries":[{"id":"a","title":"A","url":"https://www.youtube.com/watch?v=a","ie_key":"Youtube","channel":"C","duration":null},null,{"id":"b","title":"B","url":"https://www.youtube.com/watch?v=b","ie_key":"Youtube"}]}""", "src")
        list as Fetched.Playlist
        assertEquals("PL", list.title)
        assertEquals(listOf(1, 3), list.entries.map { it.index })
        assertEquals("C", list.entries[0].uploader)
        assertNull(list.entries[0].duration)

        val tiktok = Engine.parseInfo("""{"id":"7","title":"clip","webpage_url":"https://www.tiktok.com/@u/video/7","extractor_key":"TikTok","thumbnail":"https://cdn/t.jpg"}""", "src") as Fetched.Single
        assertEquals("TikTok" to "https://cdn/t.jpg", tiktok.info.site to tiktok.info.thumbUrl)
    }

    @Test fun errors() {
        assertEquals(Problem.AGE, Engine.classify("ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users."))
        assertEquals(Problem.LOGIN, Engine.classify("ERROR: [twitter] 1: NSFW tweet requires authentication. Use --cookies"))
        assertEquals(Problem.LOGIN, Engine.classify("ERROR: [Instagram] C: Requested content is not available, rate-limit reached or login required."))
        assertEquals(Problem.PRIVATE, Engine.classify("ERROR: [youtube] x: Private video"))
        assertEquals(Problem.OTHER, Engine.classify("ERROR: [youtube] abc: Something odd happened"))
        assertEquals("Something odd happened", Engine.shortError("WARNING: x\nERROR: [youtube] abc: Something odd happened"))
    }

    @Test fun formatting() {
        assertEquals("1.5 MB", Engine.formatBytes(1536.0 * 1024.0))
        assertEquals("250 MB", Engine.formatBytes(250.0 * 1024.0 * 1024.0))
        assertEquals("1:15", Engine.formatDuration(75.0))
        assertEquals("1:02:05", Engine.formatDuration(3725.0))
        assertEquals("My_ List_ _ 2026", Engine.safeFolderName("  My: List? / 2026. "))
    }
}

class CookiesTest {
    @Test fun cookiesTxt() {
        val text = Cookies.toCookiesTxt(listOf(
            Cookies.Cookie(".youtube.com", "/", true, true, 1900000000, "LOGIN_INFO", "tok"),
            Cookies.Cookie("www.example.com", "", false, false, -5, "session", "s1"),
            Cookies.Cookie(".example.com", "/", false, false, 0, "bad", "a\tb"),
        ))
        assertTrue(text.startsWith("# Netscape HTTP Cookie File\n"))
        assertTrue("#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1900000000\tLOGIN_INFO\ttok\n" in text)
        assertTrue("\nwww.example.com\tFALSE\t/\tFALSE\t0\tsession\ts1\n" in text)
        assertFalse("bad" in text)
    }

    @Test fun chromeTime() {
        assertEquals(0L, Cookies.chromeTimeToUnix(0))
        // 2030-03-17 17:46:40 UTC
        assertEquals(1900000000L, Cookies.chromeTimeToUnix((1900000000L + 11_644_473_600L) * 1_000_000))
    }
}

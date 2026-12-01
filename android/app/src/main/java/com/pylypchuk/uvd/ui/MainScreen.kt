package com.pylypchuk.uvd.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil.compose.AsyncImage
import com.pylypchuk.uvd.Detail
import com.pylypchuk.uvd.Downloads
import com.pylypchuk.uvd.Engine
import com.pylypchuk.uvd.EngineState
import com.pylypchuk.uvd.Job
import com.pylypchuk.uvd.R
import com.pylypchuk.uvd.Settings
import com.pylypchuk.uvd.Status
import com.pylypchuk.uvd.Storage
import com.pylypchuk.uvd.isFinished

@Composable
fun MainScreen(
    url: String,
    onUrlChange: (String) -> Unit,
    onDownload: () -> Unit,
    onOpenSettings: () -> Unit,
    onChooseFolder: () -> Unit,
    onOpenFile: (Job) -> Unit,
) {
    val jobs by Downloads.jobs.collectAsStateWithLifecycle()
    val prefs by Settings.state.collectAsStateWithLifecycle()
    val engine by Downloads.engine.collectAsStateWithLifecycle()
    val signedIn by Settings.signedIn.collectAsStateWithLifecycle()
    val clipboard = LocalClipboardManager.current
    val active = jobs.count { !it.status.isFinished }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // header
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.ic_dragon), contentDescription = null, modifier = Modifier.size(44.dp))
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Row {
                        Text(stringResource(R.string.app_short), Modifier.alignByBaseline(), color = Palette.text, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.width(7.dp))
                        Text(stringResource(R.string.by_author), Modifier.alignByBaseline(), color = Palette.muted, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Text(
                        if (active > 0) stringResource(R.string.downloads_in_progress, active) else stringResource(R.string.tagline),
                        color = Palette.muted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    )
                }
                Spacer(Modifier.width(10.dp))
                IconAction(UvdIcons.Sliders, stringResource(R.string.settings), framed = true, onClick = onOpenSettings)
            }
        }

        // link field
        item {
            val shape = RoundedCornerShape(12.dp)
            Box(
                Modifier.fillMaxWidth().height(48.dp).clip(shape).background(Palette.surface).border(1.dp, Palette.border, shape).padding(horizontal = 14.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (url.isEmpty()) Text(stringResource(R.string.paste_hint), color = Palette.muted, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                BasicTextField(
                    value = url,
                    onValueChange = onUrlChange,
                    singleLine = true,
                    textStyle = TextStyle(color = Palette.text, fontSize = 15.sp),
                    cursorBrush = SolidColor(Palette.accent),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { onDownload() }),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                UvdButton(stringResource(R.string.paste), Modifier.weight(1f), icon = UvdIcons.Paste) {
                    clipboard.getText()?.text?.let { onUrlChange(it.trim()) }
                }
                UvdButton(
                    stringResource(R.string.download), Modifier.weight(1.4f), primary = true, icon = UvdIcons.Download,
                    // While yt-dlp updates itself the link already goes into the queue and waits there.
                    enabled = url.isNotBlank() && (engine == EngineState.Ready || engine == EngineState.Updating), onClick = onDownload,
                )
            }
        }

        // engine state (first start unpacks the bundled tools)
        when (val state = engine) {
            EngineState.Starting -> item { Hint(stringResource(R.string.preparing)) }
            EngineState.Updating -> item { Hint(stringResource(R.string.engine_updating)) }
            is EngineState.Failed -> item { Hint(stringResource(R.string.engine_failed, state.reason), Palette.err) }
            EngineState.Ready -> {}
        }

        // what to download
        item {
            Segmented(listOf(stringResource(R.string.video), stringResource(R.string.audio), stringResource(R.string.photos_gifs)), prefs.mode, fill = true) { i ->
                Settings.update { it.copy(mode = i) }
            }
        }
        when (prefs.mode) {
            0 -> {
                item {
                    Segmented(listOf(stringResource(R.string.best)) + Engine.QUALITY_LABELS.drop(1), prefs.quality, Modifier.fillMaxWidth()) { i -> Settings.update { it.copy(quality = i) } }
                }
                item {
                    Segmented(Engine.CONTAINERS.map { it.uppercase() }, prefs.container, fill = true) { i -> Settings.update { it.copy(container = i) } }
                }
            }
            1 -> item {
                Segmented(Engine.AUDIO_FORMATS.map { it.uppercase() }, prefs.audioFormat, fill = true) { i -> Settings.update { it.copy(audioFormat = i) } }
            }
            else -> item { Hint(stringResource(R.string.photos_hint)) }
        }
        if (prefs.mode != 2 || signedIn) {
            item {
                Column {
                    if (prefs.mode == 0) LabeledSwitch(stringResource(R.string.subtitles), prefs.subtitles) { v -> Settings.update { it.copy(subtitles = v) } }
                    if (prefs.mode != 2) LabeledSwitch(stringResource(R.string.embed_cover), prefs.embedThumb) { v -> Settings.update { it.copy(embedThumb = v) } }
                    if (signedIn) LabeledSwitch(stringResource(R.string.use_sign_in), prefs.useSignIn) { v -> Settings.update { it.copy(useSignIn = v) } }
                }
            }
        }

        // where the files go
        item {
            val shape = RoundedCornerShape(12.dp)
            Row(
                Modifier.fillMaxWidth().clip(shape).background(Palette.surface).border(1.dp, Palette.border, shape).padding(start = 14.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(UvdIcons.Folder, contentDescription = null, tint = Palette.muted, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(10.dp))
                Text(
                    prefs.folderLabel.ifEmpty { Storage.DEFAULT_FOLDER_LABEL }, Modifier.weight(1f),
                    color = Palette.text, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.width(8.dp))
                UvdButton(stringResource(R.string.change_folder), Modifier.height(38.dp), onClick = onChooseFolder)
            }
        }

        // queue
        if (jobs.isEmpty()) {
            item {
                Card(Modifier.padding(top = 6.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(Palette.gradient), contentAlignment = Alignment.Center) {
                            Icon(UvdIcons.Share, contentDescription = null, tint = Color.White, modifier = Modifier.size(20.dp))
                        }
                        Spacer(Modifier.width(12.dp))
                        Text(stringResource(R.string.share_title), color = Palette.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                    }
                    Spacer(Modifier.height(10.dp))
                    Hint(stringResource(R.string.share_hint))
                }
            }
        } else {
            items(jobs, key = { it.id }) { job -> QueueCard(job, onOpenFile) }
            item {
                Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                    UvdButton(stringResource(R.string.clear_finished), enabled = jobs.any { it.status.isFinished }) { Downloads.clearFinished() }
                }
            }
        }
    }
}

@Composable
private fun detailText(job: Job): String = when (val d = job.detail) {
    is Detail.Text -> stringResource(d.res, *d.args.toTypedArray())
    is Detail.Raw -> d.text
    is Detail.Saved -> stringResource(R.string.saved) + if (d.bytes > 0) "  ·  " + Engine.formatBytes(d.bytes.toDouble()) else ""
    is Detail.Files -> stringResource(if (d.done) R.string.saved_files else R.string.downloading_files, d.count.toString())
    is Detail.Progress -> buildList {
        add("${(job.progress * 100).toInt()}%")
        add(if (d.total != null) stringResource(R.string.x_of_y, Engine.formatBytes(d.downloaded), Engine.formatBytes(d.total)) else Engine.formatBytes(d.downloaded))
        if (d.speed != null && d.speed > 0) add(Engine.formatBytes(d.speed) + "/s")
        if (d.eta != null) add(stringResource(R.string.time_left, Engine.formatDuration(d.eta)))
    }.joinToString("  ·  ")
}

@Composable
private fun QueueCard(job: Job, onOpenFile: (Job) -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    val subtitle = buildList {
        if (job.site.isNotEmpty()) add(job.site)
        if (job.uploader.isNotEmpty()) add(job.uploader)
        job.duration?.takeIf { it > 0 }?.let { add(Engine.formatDuration(it)) }
        // A file another app shared as a file has no link and no format to speak of.
        add(if (job.url.isEmpty()) stringResource(R.string.shared_file) else job.opts.label(stringResource(R.string.best), stringResource(R.string.audio), stringResource(R.string.photos_gifs)))
    }.joinToString("  ·  ")

    Column(Modifier.fillMaxWidth().clip(shape).background(Palette.surface).border(1.dp, Palette.border, shape).padding(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            // preview
            Box(Modifier.width(104.dp).aspectRatio(16f / 9f).clip(RoundedCornerShape(9.dp)).background(Palette.surface3), contentAlignment = Alignment.Center) {
                val placeholder = when {
                    job.opts.images -> UvdIcons.Image
                    job.opts.audio -> UvdIcons.Music
                    else -> UvdIcons.Video
                }
                Icon(placeholder, contentDescription = null, tint = Palette.muted, modifier = Modifier.size(22.dp))
                if (job.thumbUrl != null) {
                    AsyncImage(model = job.thumbUrl, contentDescription = null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
                }
                if (job.age) {
                    Text(
                        "18+", color = Palette.warn, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                        modifier = Modifier.align(Alignment.TopStart).padding(5.dp).clip(RoundedCornerShape(5.dp)).background(Color(0xC0000000)).padding(horizontal = 5.dp, vertical = 1.dp),
                    )
                }
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(job.title, color = Palette.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Spacer(Modifier.height(3.dp))
                Text(subtitle, color = Palette.muted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }

        if (job.status != Status.FAILED && job.status != Status.CANCELLED) {
            Spacer(Modifier.height(10.dp))
            val bar = Modifier.fillMaxWidth().height(5.dp).clip(RoundedCornerShape(3.dp))
            when (job.status) {
                Status.FETCHING, Status.PROCESSING ->
                    LinearProgressIndicator(modifier = bar, color = Palette.accent2, trackColor = Palette.surface3, strokeCap = StrokeCap.Round)
                else ->
                    LinearProgressIndicator(
                        progress = { job.progress.coerceIn(0f, 1f) }, modifier = bar,
                        color = if (job.status == Status.DONE) Palette.ok else Palette.accent2, trackColor = Palette.surface3,
                        strokeCap = StrokeCap.Round, gapSize = 0.dp, drawStopIndicator = {},
                    )
            }
        }

        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            when (job.status) {
                Status.DONE -> Icon(UvdIcons.Check, null, tint = Palette.ok, modifier = Modifier.size(15.dp))
                Status.FAILED -> Icon(UvdIcons.Alert, null, tint = Palette.err, modifier = Modifier.size(15.dp))
                else -> {}
            }
            if (job.status == Status.DONE || job.status == Status.FAILED) Spacer(Modifier.width(6.dp))
            Text(
                detailText(job),
                Modifier.weight(1f),
                color = when (job.status) {
                    Status.FAILED -> Palette.err
                    Status.DONE -> Palette.ok
                    else -> Palette.muted
                },
                fontSize = 13.sp, lineHeight = 17.sp, maxLines = 4, overflow = TextOverflow.Ellipsis,
            )
            when {
                job.status == Status.DONE -> {
                    IconAction(UvdIcons.Open, stringResource(R.string.open)) { onOpenFile(job) }
                    IconAction(UvdIcons.Trash, stringResource(R.string.remove)) { Downloads.remove(job.id) }
                }
                job.status.isFinished -> {
                    if (job.url.isNotEmpty()) IconAction(UvdIcons.Retry, stringResource(R.string.retry)) { Downloads.retry(job.id) }
                    IconAction(UvdIcons.Trash, stringResource(R.string.remove)) { Downloads.remove(job.id) }
                }
                else -> IconAction(UvdIcons.Close, stringResource(R.string.cancel)) { Downloads.cancel(job.id) }
            }
        }
    }
}

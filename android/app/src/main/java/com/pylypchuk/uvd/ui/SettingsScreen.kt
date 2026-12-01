package com.pylypchuk.uvd.ui

import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.pylypchuk.uvd.Account
import com.pylypchuk.uvd.BuildConfig
import com.pylypchuk.uvd.Downloads
import com.pylypchuk.uvd.EngineState
import com.pylypchuk.uvd.R
import com.pylypchuk.uvd.Settings
import com.pylypchuk.uvd.Storage

private val LANGUAGE_TAGS = listOf("en", "uk", "de", "it", "es")
private val LANGUAGE_NAMES = listOf("English", "Українська", "Deutsch", "Italiano", "Español")

/** Which of our five languages is showing right now. */
private fun currentLanguageIndex(fallbackTag: String): Int {
    val chosen = AppCompatDelegate.getApplicationLocales()
    val tag = (if (chosen.isEmpty) fallbackTag else chosen[0]?.language.orEmpty()).lowercase()
    return LANGUAGE_TAGS.indexOf(tag.substringBefore('-')).coerceAtLeast(0)
}

@Composable
fun SettingsScreen(
    /** A message about the last sign-in or sign-out, already translated, with whether it is an error. */
    signInMessage: Pair<String, Boolean>?,
    systemLanguage: String,
    onBack: () -> Unit,
    onChooseFolder: () -> Unit,
    onResetFolder: () -> Unit,
    onSignIn: (Account) -> Unit,
    onSignOut: () -> Unit,
) {
    val prefs by Settings.state.collectAsStateWithLifecycle()
    val signedIn by Settings.signedIn.collectAsStateWithLifecycle()
    val version by Downloads.ytdlpVersion.collectAsStateWithLifecycle()
    val engine by Downloads.engine.collectAsStateWithLifecycle()
    var pressed by remember { mutableStateOf(false) }
    // Also while yt-dlp updates itself on start.
    val updating = pressed || engine == EngineState.Updating
    var updateNote by remember { mutableStateOf(0) }

    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 6.dp, end = 16.dp, top = 8.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(48.dp).clip(RoundedCornerShape(12.dp)).clickable(onClick = onBack), contentAlignment = Alignment.Center) {
                Icon(UvdIcons.Back, contentDescription = stringResource(R.string.back), tint = Palette.text, modifier = Modifier.size(22.dp))
            }
            Spacer(Modifier.width(4.dp))
            Text(stringResource(R.string.settings), color = Palette.text, fontSize = 20.sp, fontWeight = FontWeight.Bold)
        }

        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Language comes first so it can be found whatever language is showing.
            SectionTitle(stringResource(R.string.language))
            Segmented(LANGUAGE_NAMES, currentLanguageIndex(systemLanguage)) { i ->
                AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(LANGUAGE_TAGS[i]))
            }
            Divider()

            SectionTitle(stringResource(R.string.folder))
            Card {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(UvdIcons.Folder, contentDescription = null, tint = Palette.accent2, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(10.dp))
                    Text(prefs.folderLabel.ifEmpty { Storage.DEFAULT_FOLDER_LABEL }, color = Palette.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                }
                Spacer(Modifier.height(8.dp))
                Hint(stringResource(R.string.folder_hint))
                Spacer(Modifier.height(12.dp))
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    UvdButton(stringResource(R.string.change_folder), primary = true, onClick = onChooseFolder)
                    if (prefs.folderUri.isNotEmpty()) UvdButton(stringResource(R.string.default_folder), onClick = onResetFolder)
                }
            }
            Card {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(UvdIcons.Share, contentDescription = null, tint = Palette.accent2, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(10.dp))
                    Text(stringResource(R.string.share_title), color = Palette.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                }
                Spacer(Modifier.height(8.dp))
                Hint(stringResource(R.string.share_hint))
            }
            Divider()

            SectionTitle(stringResource(R.string.sign_in_title))
            Hint(stringResource(R.string.sign_in_hint))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Account.entries.forEach { account -> UvdButton(account.label) { onSignIn(account) } }
            }
            if (signInMessage != null) Hint(signInMessage.first, if (signInMessage.second) Palette.err else Palette.ok)
            if (signedIn) {
                LabeledSwitch(stringResource(R.string.use_sign_in), prefs.useSignIn) { v -> Settings.update { it.copy(useSignIn = v) } }
                Row { UvdButton(stringResource(R.string.sign_out), onClick = onSignOut) }
            }
            Divider()

            SectionTitle(stringResource(R.string.subtitle_langs))
            val shape = RoundedCornerShape(12.dp)
            Box(Modifier.fillMaxWidth().clip(shape).background(Palette.surface).border(1.dp, Palette.border, shape).padding(14.dp)) {
                if (prefs.subLangs.isEmpty()) Text("en,uk", color = Palette.muted, fontSize = 15.sp)
                BasicTextField(
                    value = prefs.subLangs,
                    onValueChange = { v -> Settings.update { it.copy(subLangs = v.filterNot { c -> c == '\n' }) } },
                    singleLine = true,
                    textStyle = TextStyle(color = Palette.text, fontSize = 15.sp),
                    cursorBrush = SolidColor(Palette.accent),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Hint(stringResource(R.string.subtitle_langs_hint))
            Divider()

            SectionTitle(stringResource(R.string.concurrent))
            Segmented(listOf("1", "2", "3", "4"), prefs.concurrency - 1) { i ->
                Settings.update { it.copy(concurrency = i + 1) }
                Downloads.settingsChanged()
            }
            Divider()

            SectionTitle(stringResource(R.string.font))
            Segmented(listOf("Inter", "Literata"), prefs.font) { i -> Settings.update { it.copy(font = i) } }
            Divider()

            SectionTitle("yt-dlp")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Hint(if (version.isEmpty()) stringResource(R.string.ytdlp_version_unknown) else stringResource(R.string.ytdlp_version, version))
                    if (updateNote != 0) Hint(stringResource(updateNote), if (updateNote == R.string.update_failed) Palette.err else Palette.ok)
                }
                Spacer(Modifier.width(10.dp))
                UvdButton(stringResource(if (updating) R.string.updating else R.string.check_update), enabled = !updating && engine == EngineState.Ready) {
                    pressed = true
                    updateNote = 0
                    Downloads.updateYtDlp { result ->
                        pressed = false
                        updateNote = when (result) {
                            Downloads.UpdateResult.UPDATED -> R.string.updated
                            Downloads.UpdateResult.UP_TO_DATE -> R.string.up_to_date
                            Downloads.UpdateResult.FAILED -> R.string.update_failed
                        }
                    }
                }
            }
            Hint(stringResource(R.string.update_hint))
        }

        // Always visible at the bottom.
        Divider()
        Column(Modifier.fillMaxWidth().background(Color.Transparent).padding(horizontal = 16.dp, vertical = 12.dp)) {
            Text(stringResource(R.string.version, BuildConfig.VERSION_NAME), color = Palette.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            Text(stringResource(R.string.developed_by), color = Palette.muted, fontSize = 12.sp)
        }
    }
}

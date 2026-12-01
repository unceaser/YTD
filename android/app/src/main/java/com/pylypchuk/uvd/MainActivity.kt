package com.pylypchuk.uvd

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.pylypchuk.uvd.ui.MainScreen
import com.pylypchuk.uvd.ui.Palette
import com.pylypchuk.uvd.ui.SettingsScreen
import com.pylypchuk.uvd.ui.UvdTheme

class MainActivity : AppCompatActivity() {
    private var url by mutableStateOf("")
    private var signInMessage by mutableStateOf<Pair<String, Boolean>?>(null)

    /** A download waiting for the user to answer a permission question. */
    private var pendingDownload: String? = null

    private val askPermissions = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        val text = pendingDownload ?: return@registerForActivityResult
        pendingDownload = null
        val storageRefused = granted[Manifest.permission.WRITE_EXTERNAL_STORAGE] == false
        if (storageRefused) {
            Toast.makeText(this, R.string.err_storage_permission, Toast.LENGTH_LONG).show()
        } else {
            start(text)
        }
    }

    // Refusing notifications is fine: downloads still run, there are just no progress and result notifications.
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    private val signIn = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        signInMessage = if (result.resultCode == Activity.RESULT_OK) getString(R.string.signed_in) to false else getString(R.string.sign_in_cancelled) to true
    }

    private val pickFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree: Uri? ->
        if (tree == null) return@registerForActivityResult
        val access = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        // Keep the access after a restart of the phone, and give up the folder chosen before.
        runCatching { contentResolver.takePersistableUriPermission(tree, access) }
        val old = Settings.state.value.folderUri
        if (old.isNotEmpty() && old != tree.toString()) runCatching { contentResolver.releasePersistableUriPermission(Uri.parse(old), access) }
        val label = Storage.folderLabel(this, tree)
        Settings.update { it.copy(folderUri = tree.toString(), folderLabel = label) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Shared links are downloaded in the background, and notifications are how the user hears about them.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !Settings.askedForNotifications &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            Settings.askedForNotifications = true
            askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        setContent {
            val prefs by Settings.state.collectAsStateWithLifecycle()
            var showSettings by rememberSaveable { mutableStateOf(false) }
            UvdTheme(prefs.font) {
                Box(Modifier.fillMaxSize().background(Palette.bg).safeDrawingPadding()) {
                    if (showSettings) {
                        BackHandler { showSettings = false }
                        SettingsScreen(
                            signInMessage = signInMessage,
                            systemLanguage = resources.configuration.locales[0].language,
                            onBack = { showSettings = false },
                            onChooseFolder = ::chooseFolder,
                            onResetFolder = ::resetFolder,
                            onSignIn = { account ->
                                signInMessage = null
                                signIn.launch(Intent(this@MainActivity, SignInActivity::class.java).putExtra(SignInActivity.EXTRA_ACCOUNT, account.ordinal))
                            },
                            onSignOut = {
                                SignInActivity.signOut(this@MainActivity)
                                signInMessage = getString(R.string.signed_out) to false
                            },
                        )
                    } else {
                        MainScreen(
                            url = url,
                            onUrlChange = { url = it },
                            onDownload = { download(url) },
                            onOpenSettings = { showSettings = true },
                            onChooseFolder = ::chooseFolder,
                            onOpenFile = ::openFile,
                        )
                    }
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        Notifier.appVisible = true
    }

    override fun onStop() {
        Notifier.appVisible = false
        super.onStop()
    }

    private fun chooseFolder() {
        runCatching { pickFolder.launch(Settings.state.value.folderUri.takeIf { it.isNotEmpty() }?.let(Uri::parse)) }
            .onFailure { Toast.makeText(this, R.string.err_no_app, Toast.LENGTH_LONG).show() }
    }

    private fun resetFolder() {
        val old = Settings.state.value.folderUri
        if (old.isNotEmpty()) {
            runCatching {
                contentResolver.releasePersistableUriPermission(Uri.parse(old), Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            }
        }
        Settings.update { it.copy(folderUri = "", folderLabel = "") }
    }

    private fun download(text: String) {
        if (text.isBlank()) return
        // Android 9 and older need a permission to write into Download/UVD; a chosen folder needs none.
        val needsStorage = Storage.needsLegacyPermission && Storage.usesDefaultFolder &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED
        if (needsStorage) {
            pendingDownload = text
            askPermissions.launch(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE))
        } else {
            start(text)
        }
    }

    private fun start(text: String) {
        if (Downloads.add(text) > 0) url = ""
    }

    private fun openFile(job: Job) {
        val uri = job.uri ?: return
        val view = Intent(Intent.ACTION_VIEW).setDataAndType(uri, job.mime ?: "*/*").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            startActivity(view)
        } catch (e: Exception) {
            Toast.makeText(this, R.string.err_no_app, Toast.LENGTH_LONG).show()
        }
    }
}

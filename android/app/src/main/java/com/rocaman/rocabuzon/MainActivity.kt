package com.rocaman.rocabuzon

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.FileProvider
import androidx.lifecycle.lifecycleScope
import com.rocaman.rocabuzon.data.QueueItem
import com.rocaman.rocabuzon.data.UpdateChecker
import com.rocaman.rocabuzon.data.UpdateInfo
import com.rocaman.rocabuzon.net.P2PEngine
import com.rocaman.rocabuzon.ui.PendingPayload
import com.rocaman.rocabuzon.ui.RocaBuzonScreen
import kotlinx.coroutines.launch
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : ComponentActivity() {
    private lateinit var engine: P2PEngine
    private val pendingPayload = mutableStateOf<PendingPayload?>(null)
    private val updateInfo = mutableStateOf<UpdateInfo?>(null)
    private var pendingCameraFile: File? = null
    private var pendingCameraUri: Uri? = null
    private var isInForeground: Boolean = false

    private val notifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { }

    private val pickFilesLauncher = registerForActivityResult(
        ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        if (uris.isNotEmpty()) {
            val current = pendingPayload.value
            if (current is PendingPayload.Files) {
                pendingPayload.value = PendingPayload.Files(current.uris + uris)
            } else {
                pendingPayload.value = PendingPayload.Files(uris)
            }
        }
    }

    private val pickFolderLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree()
    ) { treeUri ->
        if (treeUri != null) {
            pendingPayload.value = PendingPayload.Folder(treeUri)
        }
    }

    private val takePictureLauncher = registerForActivityResult(
        ActivityResultContracts.TakePicture()
    ) { saved ->
        val uri = pendingCameraUri
        val file = pendingCameraFile
        pendingCameraUri = null
        pendingCameraFile = null
        if (saved && uri != null) {
            val current = pendingPayload.value
            if (current is PendingPayload.Files) {
                pendingPayload.value = PendingPayload.Files(current.uris + uri)
            } else {
                pendingPayload.value = PendingPayload.Files(listOf(uri))
            }
        } else {
            runCatching { file?.delete() }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.parseColor("#131922")),
            navigationBarStyle = SystemBarStyle.dark(Color.parseColor("#131922"))
        )
        super.onCreate(savedInstanceState)
        engine = P2PEngine(applicationContext)
        createNotificationChannel()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        engine.onItemReceivedListener = { item ->
            if (!isInForeground) {
                showIncomingNotification(item)
            }
        }
        engine.start()
        handleShareIntent(intent)
        lifecycleScope.launch {
            updateInfo.value = UpdateChecker.checkForUpdate(applicationContext)
        }

        setContent {
            val snapshot by engine.state.collectAsState()
            val staged by pendingPayload
            val availableUpdate by updateInfo
            RocaBuzonScreen(
                snapshot = snapshot,
                pendingPayload = staged,
                updateInfo = availableUpdate,
                onDismissUpdateBanner = { updateInfo.value = null },
                onOpenRocaStore = { info ->
                    if (info.rocastoreInstalledPackage == null) {
                        UpdateChecker.markStoreTipShown(applicationContext)
                    }
                    UpdateChecker.openRocaStoreOrWeb(applicationContext, info.rocastoreInstalledPackage)
                },
                onDirectUpdateDownload = { info ->
                    if (info.rocastoreInstalledPackage == null) {
                        UpdateChecker.markStoreTipShown(applicationContext)
                    }
                    UpdateChecker.openUrl(applicationContext, info.directDownloadUrl)
                },
                onDismissPending = { pendingPayload.value = null },
                onConfirmSend = { payload, targetContactId, groupId ->
                    when (payload) {
                        is PendingPayload.Files -> payload.uris.forEach { engine.enqueueFile(it, targetContactId, groupId) }
                        is PendingPayload.Folder -> engine.enqueueFolder(payload.treeUri, targetContactId, groupId)
                        is PendingPayload.Text -> engine.enqueueMessage(payload.text, targetContactId, groupId)
                    }
                    pendingPayload.value = null
                },
                onPickFiles = { pickFilesLauncher.launch(arrayOf("*/*")) },
                onPickFolder = { pickFolderLauncher.launch(null) },
                onTakePhoto = { launchCamera() },
                onRemovePendingFile = { uri ->
                    val current = pendingPayload.value
                    if (current is PendingPayload.Files) {
                        val next = current.uris.filter { it != uri }
                        pendingPayload.value = if (next.isEmpty()) null else PendingPayload.Files(next)
                    }
                },
                onStageText = { text ->
                    if (text.isNotBlank()) pendingPayload.value = PendingPayload.Text(text)
                },
                onPasteClipboard = { handlePasteFromClipboard() },
                onSync = { engine.syncNow() },
                onSaveContact = { contact -> engine.saveContact(contact) },
                onDeleteContact = { id -> engine.deleteContact(id) },
                onSaveGroup = { group -> engine.saveGroup(group) },
                onDeleteGroup = { id -> engine.deleteGroup(id) },
                onAddDiscovered = { peer -> engine.addDiscoveredAsContact(peer) },
                onOpenItem = { item -> openItem(item) },
                onCopyText = { text -> copyText(text) },
                onOpenUrl = { url -> openUrl(url) },
                onRetryItem = { id -> engine.retryItem(id) },
                onDeleteItem = { id -> engine.deleteItem(id) },
                onClearHistory = { engine.clearHistory() },
                onUpdateConfig = { name, icon, auto, vlan, pin -> engine.updateConfig(name, icon, auto, vlan, pin) },
                onForceExit = { finish() }
            )
        }
    }

    override fun onResume() {
        super.onResume()
        isInForeground = true
        if (::engine.isInitialized) {
            engine.syncNow()
        }
    }

    override fun onPause() {
        isInForeground = false
        super.onPause()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShareIntent(intent)
    }

    override fun onDestroy() {
        engine.stop()
        super.onDestroy()
    }

    private fun handlePasteFromClipboard() {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        val clip = cm?.primaryClip
        if (clip == null || clip.itemCount == 0) {
            Toast.makeText(this, "El portapapeles está vacío", Toast.LENGTH_SHORT).show()
            return
        }
        val item = clip.getItemAt(0)
        val uri = item.uri
        val text = item.coerceToText(this)?.toString()?.trim()
        when {
            uri != null -> pendingPayload.value = PendingPayload.Files(listOf(uri))
            !text.isNullOrBlank() -> pendingPayload.value = PendingPayload.Text(text)
            else -> Toast.makeText(this, "No hay texto ni archivo en el portapapeles", Toast.LENGTH_SHORT).show()
        }
    }

    private fun handleShareIntent(intent: Intent?) {
        if (intent == null) return
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val streamUri = getParcelableUri(intent, Intent.EXTRA_STREAM)
                val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT)
                when {
                    streamUri != null -> pendingPayload.value = PendingPayload.Files(listOf(streamUri))
                    !sharedText.isNullOrBlank() -> pendingPayload.value = PendingPayload.Text(sharedText)
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val uris = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                }
                if (!uris.isNullOrEmpty()) {
                    pendingPayload.value = PendingPayload.Files(uris)
                }
            }
        }
    }

    private fun getParcelableUri(intent: Intent, key: String): Uri? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(key, Uri::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra<Uri>(key)
        }

    private fun launchCamera() {
        runCatching {
            val dir = File(cacheDir, "camera_photos").apply { mkdirs() }
            val stamp = SimpleDateFormat("yyyyMMdd_HHmmss_SSS", Locale.US).format(Date())
            val file = File(dir, "Foto_$stamp.jpg")
            val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
            pendingCameraFile = file
            pendingCameraUri = uri
            takePictureLauncher.launch(uri)
        }.onFailure {
            Toast.makeText(this, "No se pudo abrir la cámara", Toast.LENGTH_SHORT).show()
        }
    }

    private fun openItem(item: QueueItem) {
        val path = item.filePath ?: return
        val file = File(path)
        if (!file.exists()) {
            Toast.makeText(this, "Archivo no encontrado", Toast.LENGTH_SHORT).show()
            return
        }
        val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
        val ext = file.extension.lowercase()
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "*/*"
        val viewIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, mime)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        runCatching { startActivity(Intent.createChooser(viewIntent, "Abrir con...")) }
            .onFailure { Toast.makeText(this, "No hay app para abrir este archivo", Toast.LENGTH_SHORT).show() }
    }

    private fun copyText(text: String) {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        cm.setPrimaryClip(ClipData.newPlainText("RocaBuzon", text))
        Toast.makeText(this, "Texto copiado", Toast.LENGTH_SHORT).show()
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                "rocabuzon_incoming",
                "Envíos recibidos",
                NotificationManager.IMPORTANCE_HIGH
            ).apply {
                description = "Avisos cuando recibes un archivo o mensaje en RocaBuzon"
            }
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            nm?.createNotificationChannel(ch)
        }
    }

    private fun showIncomingNotification(item: QueueItem) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pi = PendingIntent.getActivity(
            this,
            item.id.hashCode(),
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val notif = NotificationCompat.Builder(this, "rocabuzon_incoming")
            .setSmallIcon(R.drawable.rocabuzon_logo)
            .setContentTitle("${item.peerName} te envió algo")
            .setContentText(item.title)
            .setAutoCancel(true)
            .setContentIntent(pi)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .build()
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        nm?.notify(item.id.hashCode(), notif)
    }

    private fun openUrl(url: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
        runCatching { startActivity(intent) }
            .onFailure { Toast.makeText(this, "No se pudo abrir el enlace", Toast.LENGTH_SHORT).show() }
    }
}

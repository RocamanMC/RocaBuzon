package com.rocaman.rocabuzon.ui

import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.rocaman.rocabuzon.R
import com.rocaman.rocabuzon.data.*
import java.io.File

private var BgMain by mutableStateOf(Color(0xFF081622))
private var BgSidebar by mutableStateOf(Color(0xFF062428))
private var BgCard by mutableStateOf(Color(0xFF0D2332))
private var BgInput by mutableStateOf(Color(0xFF091A26))
private var BorderCol by mutableStateOf(Color(0xFF1C5C72))
private var TextPrimary by mutableStateOf(Color(0xFFE8F8FC))
private var TextSecondary by mutableStateOf(Color(0xFF82BECE))
private var TextMuted by mutableStateOf(Color(0xFF5C96A8))
private var AccentBlue by mutableStateOf(Color(0xFF10D694))
private val AccentEmerald = Color(0xFF10B981)
private val AccentAmber = Color(0xFFF59E0B)
private val AccentRose = Color(0xFFE55B73)

private val THEME_OPTIONS = listOf(
    Triple("turquesa", "Turquesa", Color(0xFF10D694)),
    Triple("ambar", "Ámbar", Color(0xFFF59E0B)),
    Triple("azul", "Azul", Color(0xFF3B82F6)),
    Triple("esmeralda", "Esmeralda", Color(0xFF10B981))
)

private fun normalizeThemeId(id: String): String = when (id) {
    "esmeralda", "verde_roca" -> "esmeralda"
    "ambar" -> "ambar"
    "azul" -> "azul"
    "turquesa", "rocarust" -> "turquesa"
    else -> "turquesa"
}

private fun applyTheme(id: String) {
    when (normalizeThemeId(id)) {
        "esmeralda" -> {
            BgMain = Color(0xFF111315)
            BgSidebar = Color(0xFF15181B)
            BgCard = Color(0xFF1C2025)
            BgInput = Color(0xFF13161A)
            BorderCol = Color(0xFF2A3038)
            TextPrimary = Color(0xFFF1F3F5)
            TextSecondary = Color(0xFFA0A8B4)
            TextMuted = Color(0xFF6C7482)
            AccentBlue = Color(0xFF10B981)
        }
        "ambar" -> {
            BgMain = Color(0xFF141210)
            BgSidebar = Color(0xFF181512)
            BgCard = Color(0xFF211D19)
            BgInput = Color(0xFF161310)
            BorderCol = Color(0xFF332C25)
            TextPrimary = Color(0xFFF6F2EC)
            TextSecondary = Color(0xFFB5ABA0)
            TextMuted = Color(0xFF7C7267)
            AccentBlue = Color(0xFFF59E0B)
        }
        "azul" -> {
            BgMain = Color(0xFF0B0F14)
            BgSidebar = Color(0xFF0F151D)
            BgCard = Color(0xFF121A24)
            BgInput = Color(0xFF0D131B)
            BorderCol = Color(0xFF1D2735)
            TextPrimary = Color(0xFFE8EDF5)
            TextSecondary = Color(0xFF93A3B8)
            TextMuted = Color(0xFF5D6D82)
            AccentBlue = Color(0xFF3B82F6)
        }
        else -> {
            BgMain = Color(0xFF081622)
            BgSidebar = Color(0xFF062428)
            BgCard = Color(0xFF0D2332)
            BgInput = Color(0xFF091A26)
            BorderCol = Color(0xFF1C5C72)
            TextPrimary = Color(0xFFE8F8FC)
            TextSecondary = Color(0xFF82BECE)
            TextMuted = Color(0xFF5C96A8)
            AccentBlue = Color(0xFF10D694)
        }
    }
}

sealed class PendingPayload {
    data class Files(val uris: List<Uri>) : PendingPayload()
    data class Folder(val treeUri: Uri) : PendingPayload()
    data class Text(val text: String) : PendingPayload()
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RocaBuzonScreen(
    snapshot: AppSnapshot,
    pendingPayload: PendingPayload?,
    updateInfo: UpdateInfo?,
    onDismissUpdateBanner: () -> Unit,
    onOpenRocaStore: (UpdateInfo) -> Unit,
    onDirectUpdateDownload: (UpdateInfo) -> Unit,
    onDismissPending: () -> Unit,
    onConfirmSend: (PendingPayload, String?, String?) -> Unit,
    onPickFiles: () -> Unit,
    onPickFolder: () -> Unit,
    onTakePhoto: () -> Unit,
    onRemovePendingFile: (Uri) -> Unit,
    onStageText: (String) -> Unit,
    onPasteClipboard: () -> Unit,
    onSync: () -> Unit,
    onSaveContact: (Contact) -> String?,
    onDeleteContact: (String) -> Unit,
    onSaveGroup: (DeviceGroup) -> String?,
    onDeleteGroup: (String) -> Unit,
    onAddDiscovered: (DiscoveredPeer) -> Unit,
    onOpenItem: (QueueItem) -> Unit,
    onCopyText: (String) -> Unit,
    onOpenUrl: (String) -> Unit,
    onRetryItem: (String) -> Unit,
    onDeleteItem: (String) -> Unit,
    onClearHistory: () -> Unit,
    onUpdateConfig: (AppConfig) -> Unit,
    onForceExit: () -> Unit
) {
    val activeTheme = normalizeThemeId(snapshot.config.theme)
    LaunchedEffect(activeTheme) { applyTheme(activeTheme) }
    applyTheme(activeTheme)

    var currentTab by remember { mutableIntStateOf(0) } // 0 = Buzón, 1 = Equipos
    var selectedContactId by remember { mutableStateOf<String?>(null) }
    var statusFilter by remember { mutableStateOf(StatusFilter.All) }

    var showMsgDialog by remember { mutableStateOf(false) }
    var showContactDialog by remember { mutableStateOf(false) }
    var editingContact by remember { mutableStateOf<Contact?>(null) }
    var showGroupDialog by remember { mutableStateOf(false) }
    var editingGroup by remember { mutableStateOf<DeviceGroup?>(null) }
    var showSettingsDialog by remember { mutableStateOf(false) }
    var showCloseConfirm by remember { mutableStateOf(false) }
    var showUpdateDialog by remember { mutableStateOf(false) }
    var viewingPhoto by remember { mutableStateOf<QueueItem?>(null) }

    LaunchedEffect(updateInfo?.latestVersionCode) {
        if (updateInfo != null && updateInfo.showInstallStoreTip) {
            showUpdateDialog = true
        }
    }

    val pendingOutgoingCount = remember(snapshot.items) {
        snapshot.items.count { it.direction == ItemDirection.Outgoing && it.status == ItemStatus.Pending }
    }

    BackHandler(enabled = pendingOutgoingCount > 0) {
        showCloseConfirm = true
    }

    val selectedContact = remember(selectedContactId, snapshot.contacts) {
        snapshot.contacts.firstOrNull { it.id == selectedContactId }
    }

    Scaffold(
        containerColor = BgMain,
        topBar = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(BgSidebar)
                    .statusBarsPadding()
                    .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 12.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Image(
                            painter = painterResource(R.drawable.rocabuzon_logo),
                            contentDescription = "RocaBuzon",
                            modifier = Modifier
                                .size(42.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .border(1.dp, BorderCol, RoundedCornerShape(12.dp))
                        )
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text("RocaBuzon", color = TextPrimary, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(AccentEmerald)
                                )
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    when {
                                        snapshot.tailscaleIp != null && snapshot.config.hasSecurity() -> "Wi-Fi + VPN · 🔒 Protegido"
                                        snapshot.tailscaleIp != null -> "P2P Wi-Fi + VPN"
                                        snapshot.config.hasSecurity() -> "Red local · 🔒 Protegido"
                                        else -> "P2P red local"
                                    },
                                    color = AccentEmerald,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Medium
                                )
                            }
                        }
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                                .clickable { onSync() },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                Icons.Default.Refresh,
                                contentDescription = "Sincronizar",
                                tint = AccentEmerald,
                                modifier = Modifier.size(20.dp)
                            )
                        }
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                                .clickable { showSettingsDialog = true },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                Icons.Default.Settings,
                                contentDescription = "Ajustes",
                                tint = TextSecondary,
                                modifier = Modifier.size(20.dp)
                            )
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    IpChip(
                        label = "LAN",
                        value = "${snapshot.localIp}:${snapshot.config.tcpPort}",
                        accent = AccentEmerald
                    )
                    if (snapshot.tailscaleIp != null) {
                        IpChip(
                            label = "VPN",
                            value = "${snapshot.tailscaleIp}:${snapshot.config.tcpPort}",
                            accent = AccentBlue
                        )
                    }
                }
            }
            HorizontalDivider(color = BorderCol, thickness = 1.dp)
        },
        bottomBar = {
            Column(modifier = Modifier.background(BgSidebar)) {
                HorizontalDivider(color = BorderCol, thickness = 1.dp)
                NavigationBar(
                    containerColor = BgSidebar,
                    windowInsets = WindowInsets.navigationBars,
                    tonalElevation = 0.dp
                ) {
                    NavigationBarItem(
                        selected = currentTab == 0,
                        onClick = { currentTab = 0 },
                        icon = { Icon(Icons.Default.Inbox, contentDescription = "Buzón") },
                        label = { Text("Buzón", fontWeight = if (currentTab == 0) FontWeight.SemiBold else FontWeight.Normal) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = AccentBlue,
                            selectedTextColor = TextPrimary,
                            indicatorColor = Color(0xFF1E2B42),
                            unselectedIconColor = TextMuted,
                            unselectedTextColor = TextMuted
                        )
                    )
                    NavigationBarItem(
                        selected = currentTab == 1,
                        onClick = { currentTab = 1 },
                        icon = { Icon(Icons.Default.ChatBubbleOutline, contentDescription = "Chat") },
                        label = { Text("Chat", fontWeight = if (currentTab == 1) FontWeight.SemiBold else FontWeight.Normal) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = AccentBlue,
                            selectedTextColor = TextPrimary,
                            indicatorColor = Color(0xFF1E2B42),
                            unselectedIconColor = TextMuted,
                            unselectedTextColor = TextMuted
                        )
                    )
                    NavigationBarItem(
                        selected = currentTab == 2,
                        onClick = { currentTab = 2 },
                        icon = { Icon(Icons.Default.Devices, contentDescription = "Equipos") },
                        label = { Text("Equipos (${snapshot.contacts.size})", fontWeight = if (currentTab == 2) FontWeight.SemiBold else FontWeight.Normal) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = AccentBlue,
                            selectedTextColor = TextPrimary,
                            indicatorColor = Color(0xFF1E2B42),
                            unselectedIconColor = TextMuted,
                            unselectedTextColor = TextMuted
                        )
                    )
                }
            }
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            if (currentTab == 0) {
                if (updateInfo != null) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 16.dp, end = 16.dp, top = 12.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(Color(0xFF102A33))
                            .border(1.dp, AccentEmerald.copy(alpha = 0.55f), RoundedCornerShape(12.dp))
                            .clickable { showUpdateDialog = true }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.weight(1f)
                        ) {
                            Icon(
                                Icons.Default.SystemUpdate,
                                contentDescription = null,
                                tint = AccentEmerald,
                                modifier = Modifier.size(20.dp)
                            )
                            Spacer(Modifier.width(10.dp))
                            Column {
                                Text(
                                    "Nueva versión v${updateInfo.latestVersionName} disponible",
                                    color = TextPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                                Text(
                                    if (updateInfo.rocastoreInstalledPackage != null) {
                                        "Recomendado: actualizar desde RocaStore"
                                    } else {
                                        "Recomendado con RocaStore o descarga directa"
                                    },
                                    color = AccentEmerald,
                                    fontSize = 11.sp
                                )
                            }
                        }
                        TextButton(
                            onClick = { showUpdateDialog = true },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                        ) {
                            Text("Ver", color = AccentEmerald, fontWeight = FontWeight.Bold, fontSize = 12.sp)
                        }
                    }
                }
                // Compact 4-column send bar + full-width camera button (sin emojis, máxima área libre)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        CompactSendTile(
                            icon = Icons.Default.InsertDriveFile,
                            label = "Archivo",
                            tint = Color(0xFF93C5FD),
                            bg = Color(0xFF15253A),
                            border = Color(0xFF284870),
                            modifier = Modifier.weight(1f),
                            onClick = onPickFiles
                        )
                        CompactSendTile(
                            icon = Icons.Default.Folder,
                            label = "Carpeta",
                            tint = Color(0xFFCBD5E1),
                            bg = BgCard,
                            border = BorderCol,
                            modifier = Modifier.weight(1f),
                            onClick = onPickFolder
                        )
                        CompactSendTile(
                            icon = Icons.Default.TextFields,
                            label = "Texto",
                            tint = Color(0xFFCBD5E1),
                            bg = BgCard,
                            border = BorderCol,
                            modifier = Modifier.weight(1f),
                            onClick = { showMsgDialog = true }
                        )
                        CompactSendTile(
                            icon = Icons.Default.ContentPaste,
                            label = "Pegar",
                            tint = Color(0xFFCBD5E1),
                            bg = BgCard,
                            border = BorderCol,
                            modifier = Modifier.weight(1f),
                            onClick = onPasteClipboard
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(40.dp)
                            .clip(RoundedCornerShape(11.dp))
                            .background(Color(0xFF0E262E))
                            .border(1.dp, Color(0xFF164E63), RoundedCornerShape(11.dp))
                            .clickable { onTakePhoto() },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center
                    ) {
                        Icon(
                            Icons.Default.PhotoCamera,
                            contentDescription = "Foto rápida",
                            tint = Color(0xFF67E8F9),
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(7.dp))
                        Text(
                            "Foto rápida (varias seguidas)",
                            color = Color(0xFF67E8F9),
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }

                // Active target chip (con icono vectorial, sin emoji)
                if (selectedContact != null) {
                    Row(
                        modifier = Modifier
                            .padding(horizontal = 14.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0xFF162436))
                            .border(1.dp, Color(0xFF284870), RoundedCornerShape(8.dp))
                            .padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            presetIconVector(selectedContact.icon),
                            contentDescription = null,
                            tint = Color(0xFF93C5FD),
                            modifier = Modifier.size(14.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            selectedContact.name,
                            color = TextPrimary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium
                        )
                        Spacer(Modifier.width(8.dp))
                        Icon(
                            Icons.Default.Close,
                            contentDescription = "Quitar filtro",
                            tint = TextSecondary,
                            modifier = Modifier
                                .size(16.dp)
                                .clickable { selectedContactId = null }
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                }

                val historyCount = remember(snapshot.items) {
                    snapshot.items.count { it.status == ItemStatus.Delivered || it.status == ItemStatus.Received }
                }

                // Filter chips + fixed Clear history icon (never clipped!)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        StatusFilter.entries.forEach { f ->
                            val active = statusFilter == f
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(20.dp))
                                    .background(if (active) Color(0xFF172840) else Color.Transparent)
                                    .border(1.dp, if (active) Color(0xFF2F5580) else BorderCol, RoundedCornerShape(20.dp))
                                    .clickable { statusFilter = f }
                                    .padding(horizontal = 11.dp, vertical = 5.dp)
                            ) {
                                Text(
                                    f.label,
                                    color = if (active) TextPrimary else TextSecondary,
                                    fontSize = 11.5.sp,
                                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                    maxLines = 1
                                )
                            }
                        }
                    }
                    if (historyCount > 0) {
                        Box(
                            modifier = Modifier
                                .size(32.dp)
                                .clip(RoundedCornerShape(9.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(9.dp))
                                .clickable { onClearHistory() },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                Icons.Default.DeleteSweep,
                                contentDescription = "Limpiar historial",
                                tint = TextSecondary,
                                modifier = Modifier.size(17.dp)
                            )
                        }
                    }
                }

                val filtered = remember(snapshot.items, statusFilter, selectedContactId, selectedContact) {
                    snapshot.items.filter { item ->
                        val statusOk = when (statusFilter) {
                            StatusFilter.All -> true
                            StatusFilter.Pending -> item.status == ItemStatus.Pending
                            StatusFilter.Delivered -> item.status == ItemStatus.Delivered
                            StatusFilter.Received -> item.direction == ItemDirection.Incoming
                        }
                        val peerOk = if (selectedContact == null) true else {
                            item.peerId == selectedContact.id ||
                                item.peerId == selectedContact.deviceId ||
                                (item.peerIp != null && selectedContact.matchesIp(item.peerIp))
                        }
                        statusOk && peerOk
                    }
                }

                LazyColumn(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (filtered.isEmpty()) {
                        item {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 28.dp)
                                    .clip(RoundedCornerShape(18.dp))
                                    .background(BgCard)
                                    .border(1.dp, BorderCol, RoundedCornerShape(18.dp))
                                    .padding(horizontal = 24.dp, vertical = 34.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                    Image(
                                        painter = painterResource(R.drawable.rocabuzon_logo),
                                        contentDescription = null,
                                        modifier = Modifier
                                            .size(68.dp)
                                            .clip(RoundedCornerShape(18.dp))
                                            .border(1.dp, BorderCol, RoundedCornerShape(18.dp))
                                    )
                                    Spacer(Modifier.height(14.dp))
                                    Text(
                                        "Tu buzón está vacío",
                                        color = TextPrimary,
                                        fontSize = 17.sp,
                                        fontWeight = FontWeight.Bold
                                    )
                                    Spacer(Modifier.height(6.dp))
                                    Text(
                                        "Envía un archivo o mensaje, o comparte desde cualquier app hacia RocaBuzon.",
                                        color = TextMuted,
                                        fontSize = 13.sp,
                                        lineHeight = 19.sp,
                                        textAlign = TextAlign.Center
                                    )
                                    Spacer(Modifier.height(16.dp))
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(20.dp))
                                            .background(Color(0xFF1E2B42))
                                            .border(1.dp, AccentBlue.copy(alpha = 0.45f), RoundedCornerShape(20.dp))
                                            .clickable { currentTab = 2 }
                                            .padding(horizontal = 14.dp, vertical = 7.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Icon(
                                            Icons.Default.Devices,
                                            contentDescription = null,
                                            tint = AccentBlue,
                                            modifier = Modifier.size(15.dp)
                                        )
                                        Spacer(Modifier.width(6.dp))
                                        Text(
                                            "Ver equipos (${snapshot.contacts.size})",
                                            color = TextPrimary,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium
                                        )
                                    }
                                }
                            }
                        }
                    } else {
                        items(filtered, key = { it.id + it.direction.wire }) { item ->
                            ItemCard(
                                item = item,
                                onOpen = { onOpenItem(item) },
                                onViewPhoto = { viewingPhoto = item },
                                onCopy = { item.messageText?.let(onCopyText) },
                                onOpenUrl = onOpenUrl,
                                onRetry = { onRetryItem(item.id) },
                                onDelete = { onDeleteItem(item.id) }
                            )
                        }
                    }
                }
            } else if (currentTab == 1) {
                // Chat tab (conversación en tiempo real usando la misma cola P2P + PUSH)
                ChatTabContent(
                    snapshot = snapshot,
                    initialContactId = selectedContactId,
                    onSendText = { text, contactId, groupId ->
                        onConfirmSend(PendingPayload.Text(text), contactId, groupId)
                    },
                    onPickFiles = onPickFiles,
                    onTakePhoto = onTakePhoto,
                    onOpenItem = onOpenItem,
                    onViewPhoto = { viewingPhoto = it },
                    onCopyText = onCopyText,
                    onOpenUrl = onOpenUrl
                )
            } else {
                // Equipos tab
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text("DISPOSITIVOS GUARDADOS", color = TextMuted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    Button(
                        onClick = {
                            editingContact = null
                            showContactDialog = true
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = AccentBlue),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        shape = RoundedCornerShape(8.dp)
                    ) {
                        Text("+ Añadir", fontSize = 13.sp)
                    }
                }

                val unsaved = remember(snapshot.discovered, snapshot.contacts) {
                    snapshot.discovered.values.filter { p ->
                        snapshot.contacts.none { c ->
                            c.deviceId == p.deviceId || c.matchesIp(p.ip) ||
                                (p.tailscaleIp != null && c.matchesIp(p.tailscaleIp))
                        }
                    }
                }

                LazyColumn(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(snapshot.contacts, key = { it.id }) { contact ->
                        val online = snapshot.discovered[contact.deviceId]?.let { nowUnix() - it.lastSeen <= 65 } == true ||
                            snapshot.discovered.values.any {
                                (contact.matchesIp(it.ip) || (it.tailscaleIp != null && contact.matchesIp(it.tailscaleIp))) &&
                                    nowUnix() - it.lastSeen <= 65
                            }
                        ContactCard(
                            contact = contact,
                            online = online,
                            selected = selectedContactId == contact.id,
                            onSelect = {
                                selectedContactId = if (selectedContactId == contact.id) null else contact.id
                                currentTab = 0
                            },
                            onEdit = {
                                editingContact = contact
                                showContactDialog = true
                            },
                            onDelete = {
                                if (selectedContactId == contact.id) selectedContactId = null
                                onDeleteContact(contact.id)
                            }
                        )
                    }

                    if (snapshot.contacts.isEmpty()) {
                        item {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(BgCard)
                                    .border(1.dp, BorderCol, RoundedCornerShape(12.dp))
                                    .padding(20.dp)
                            ) {
                                Text(
                                    "Añade la IP Wi-Fi o VPN (Tailscale, ZeroTier, WireGuard...) de tu PC para enviar y recibir archivos.",
                                    color = TextMuted,
                                    fontSize = 13.sp
                                )
                            }
                        }
                    }

                    item {
                        Spacer(Modifier.height(10.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("GRUPOS", color = TextMuted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                            TextButton(
                                onClick = {
                                    editingGroup = null
                                    showGroupDialog = true
                                }
                            ) {
                                Text("+ Grupo", color = AccentAmber, fontSize = 13.sp)
                            }
                        }
                    }

                    items(snapshot.groups, key = { it.id }) { grp ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(12.dp))
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(iconGlyph(grp.icon), fontSize = 22.sp)
                            Spacer(Modifier.width(12.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(grp.name, color = TextPrimary, fontWeight = FontWeight.SemiBold)
                                Text("${grp.memberIds.size} equipos independientes", color = TextMuted, fontSize = 11.sp)
                            }
                            IconButton(onClick = {
                                editingGroup = grp
                                showGroupDialog = true
                            }) {
                                Icon(Icons.Default.Edit, contentDescription = "Editar grupo", tint = TextSecondary, modifier = Modifier.size(18.dp))
                            }
                            IconButton(onClick = { onDeleteGroup(grp.id) }) {
                                Icon(Icons.Default.Delete, contentDescription = "Eliminar grupo", tint = AccentRose, modifier = Modifier.size(18.dp))
                            }
                        }
                    }

                    if (unsaved.isNotEmpty()) {
                        item {
                            Spacer(Modifier.height(10.dp))
                            Text("DETECTADOS EN LAN", color = TextMuted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        }
                        items(unsaved, key = { it.deviceId }) { peer ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(BgCard)
                                    .border(1.dp, BorderCol, RoundedCornerShape(12.dp))
                                    .padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                                    Text(iconGlyph(peer.icon), fontSize = 20.sp)
                                    Spacer(Modifier.width(10.dp))
                                    Column {
                                        Text(peer.deviceName, color = TextPrimary, fontWeight = FontWeight.Medium)
                                        Text(
                                            buildString {
                                                append(peer.ip)
                                                if (!peer.tailscaleIp.isNullOrBlank() && peer.tailscaleIp != peer.ip) {
                                                    append(" · VPN ${peer.tailscaleIp}")
                                                }
                                            },
                                            color = TextMuted,
                                            fontSize = 11.sp
                                        )
                                    }
                                }
                                TextButton(onClick = { onAddDiscovered(peer) }) {
                                    Text("Guardar", color = AccentEmerald)
                                }
                            }
                        }
                    }
                }
            }

            // Status footer
            val pendingCount = remember(snapshot.items) {
                snapshot.items.count { it.direction == ItemDirection.Outgoing && it.status == ItemStatus.Pending }
            }
            HorizontalDivider(color = BorderCol.copy(alpha = 0.6f), thickness = 1.dp)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(BgSidebar)
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f)
                ) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(if (pendingCount > 0) AccentAmber else AccentEmerald)
                    )
                    Spacer(Modifier.width(7.dp))
                    Text(
                        snapshot.lastEvent,
                        color = TextSecondary,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    "$pendingCount pend.",
                    color = TextMuted,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium
                )
            }
        }
    }

    if (showMsgDialog) {
        var msg by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showMsgDialog = false },
            containerColor = BgSidebar,
            title = { Text("Escribir texto o enlace", color = TextPrimary) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Después elegirás a qué equipo enviárselo.",
                        color = TextSecondary,
                        fontSize = 12.sp
                    )
                    OutlinedTextField(
                        value = msg,
                        onValueChange = { msg = it },
                        placeholder = { Text("Escribe una nota, mensaje o enlace...", color = TextMuted) },
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 3,
                        colors = darkFieldColors()
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (msg.isNotBlank()) {
                            showMsgDialog = false
                            onStageText(msg)
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentBlue)
                ) { Text("Siguiente") }
            },
            dismissButton = {
                TextButton(onClick = { showMsgDialog = false }) { Text("Cancelar", color = TextSecondary) }
            }
        )
    }

    if (pendingPayload != null) {
        RecipientPickerDialog(
            payload = pendingPayload,
            contacts = snapshot.contacts,
            groups = snapshot.groups,
            discovered = snapshot.discovered,
            onDismiss = onDismissPending,
            onTakeAnotherPhoto = onTakePhoto,
            onAddMoreFiles = onPickFiles,
            onRemoveFile = onRemovePendingFile,
            onPickContact = { targetId -> onConfirmSend(pendingPayload, targetId, null) },
            onPickGroup = { groupId -> onConfirmSend(pendingPayload, null, groupId) }
        )
    }

    if (showGroupDialog) {
        GroupDialog(
            initial = editingGroup,
            contacts = snapshot.contacts,
            onDismiss = { showGroupDialog = false },
            onSave = { grp ->
                val err = onSaveGroup(grp)
                if (err == null) showGroupDialog = false
                err
            }
        )
    }

    if (showCloseConfirm) {
        AlertDialog(
            onDismissRequest = { showCloseConfirm = false },
            containerColor = BgSidebar,
            title = { Text("¿Seguro que quieres cerrar?", color = TextPrimary, fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    "Tienes $pendingOutgoingCount envío(s) pendiente(s) en cola. Si cierras ahora, no se entregarán hasta que vuelvas a abrir RocaBuzon.",
                    color = TextSecondary,
                    fontSize = 13.sp
                )
            },
            confirmButton = {
                Button(
                    onClick = { showCloseConfirm = false },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentBlue)
                ) { Text("Seguir abierto") }
            },
            dismissButton = {
                TextButton(onClick = {
                    showCloseConfirm = false
                    onForceExit()
                }) { Text("Cerrar igual", color = AccentRose) }
            }
        )
    }

    if (showContactDialog) {
        ContactDialog(
            initial = editingContact,
            defaultPort = snapshot.config.tcpPort,
            onDismiss = { showContactDialog = false },
            onSave = { contact ->
                val err = onSaveContact(contact)
                if (err == null) showContactDialog = false
                err
            }
        )
    }

    if (showUpdateDialog && updateInfo != null) {
        val hasStore = updateInfo.rocastoreInstalledPackage != null
        AlertDialog(
            onDismissRequest = { showUpdateDialog = false },
            containerColor = BgSidebar,
            title = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        Icons.Default.SystemUpdate,
                        contentDescription = null,
                        tint = AccentEmerald,
                        modifier = Modifier.size(22.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        "Actualización v${updateInfo.latestVersionName}",
                        color = TextPrimary,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold
                    )
                }
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        updateInfo.changelog,
                        color = TextSecondary,
                        fontSize = 13.sp,
                        lineHeight = 18.sp
                    )
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF102A33))
                            .border(1.dp, AccentEmerald.copy(alpha = 0.4f), RoundedCornerShape(10.dp))
                            .padding(10.dp)
                    ) {
                        Text(
                            if (hasStore) {
                                "Tienes RocaStore instalada. Recomendamos actualizar desde ahí para no tener que autorizar fuentes desconocidas cada vez."
                            } else {
                                "Recomendamos instalar RocaStore: así solo autorizas una fuente de instalación en Android para todas las apps de Rocaman."
                            },
                            color = Color(0xFFA7F3D0),
                            fontSize = 12.sp,
                            lineHeight = 17.sp
                        )
                    }
                    Button(
                        onClick = {
                            showUpdateDialog = false
                            onOpenRocaStore(updateInfo)
                        },
                        modifier = Modifier.fillMaxWidth(),
                        colors = ButtonDefaults.buttonColors(containerColor = AccentEmerald),
                        shape = RoundedCornerShape(10.dp)
                    ) {
                        Text(
                            if (hasStore) "Actualizar desde RocaStore (Recomendado)"
                            else "Descargar RocaStore (Recomendado)",
                            color = Color(0xFF042F2E),
                            fontWeight = FontWeight.Bold,
                            fontSize = 13.sp
                        )
                    }
                    OutlinedButton(
                        onClick = {
                            showUpdateDialog = false
                            onDirectUpdateDownload(updateInfo)
                        },
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(10.dp),
                        border = androidx.compose.foundation.BorderStroke(1.dp, BorderCol)
                    ) {
                        Text(
                            "Descargar actualización aquí",
                            color = TextPrimary,
                            fontSize = 13.sp
                        )
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(onClick = {
                    showUpdateDialog = false
                    onDismissUpdateBanner()
                }) { Text("Más tarde", color = TextSecondary) }
            }
        )
    }

    if (viewingPhoto != null) {
        val photoItem = viewingPhoto!!
        PhotoViewerDialog(
            item = photoItem,
            onOpenExternal = { onOpenItem(photoItem) },
            onDismiss = { viewingPhoto = null }
        )
    }

        // Full-screen clean Settings sheet (replaces cramped AlertDialog)
    if (showSettingsDialog) {
        var name by remember { mutableStateOf(snapshot.config.deviceName) }
        var icon by remember { mutableStateOf(snapshot.config.icon) }
        var autoSync by remember { mutableStateOf(snapshot.config.autoSync) }
        var vlan by remember { mutableStateOf(snapshot.config.vlanName) }
        var pin by remember { mutableStateOf(snapshot.config.networkPin) }
        var tcpPort by remember { mutableStateOf(snapshot.config.tcpPort.toString()) }
        var udpPort by remember { mutableStateOf(snapshot.config.udpPort.toString()) }
        var retentionHours by remember { mutableIntStateOf(snapshot.config.historyRetentionHours) }
        var refreshSecs by remember { mutableIntStateOf(snapshot.config.refreshIntervalSecs) }
        var receiveMode by remember { mutableStateOf(snapshot.config.receiveMode) }
        var notificationsEnabled by remember { mutableStateOf(snapshot.config.notificationsEnabled) }
        var downloadSubfolder by remember { mutableStateOf(snapshot.config.downloadSubfolder) }

        Dialog(
            onDismissRequest = { showSettingsDialog = false },
            properties = DialogProperties(usePlatformDefaultWidth = false)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(BgMain)
                    .statusBarsPadding()
                    .navigationBarsPadding()
            ) {
                // Header
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(BgSidebar)
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(36.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                                .clickable { showSettingsDialog = false },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                Icons.Default.ArrowBack,
                                contentDescription = "Volver",
                                tint = TextPrimary,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                        Spacer(Modifier.width(12.dp))
                        Text("Ajustes", color = TextPrimary, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                    }
                    TextButton(onClick = {
                        onUpdateConfig(
                            snapshot.config.copy(
                                deviceName = name,
                                icon = icon,
                                autoSync = autoSync,
                                vlanName = vlan,
                                networkPin = pin,
                                tcpPort = tcpPort.toIntOrNull() ?: DEFAULT_TCP_PORT,
                                udpPort = udpPort.toIntOrNull() ?: DEFAULT_UDP_PORT,
                                historyRetentionHours = retentionHours,
                                refreshIntervalSecs = refreshSecs,
                                receiveMode = receiveMode,
                                notificationsEnabled = notificationsEnabled,
                                downloadSubfolder = downloadSubfolder
                            )
                        )
                        showSettingsDialog = false
                    }) {
                        Text("Guardar", color = AccentEmerald, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    }
                }
                HorizontalDivider(color = BorderCol, thickness = 1.dp)

                // Scrollable grouped sections
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Text("TEMA VISUAL", color = TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.8.sp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(BgCard)
                            .border(1.dp, BorderCol, RoundedCornerShape(14.dp))
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            THEME_OPTIONS.forEach { (themeId, label, swatch) ->
                                val selected = normalizeThemeId(snapshot.config.theme) == themeId
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(if (selected) BgInput else Color.Transparent)
                                        .border(
                                            width = if (selected) 2.dp else 1.dp,
                                            color = if (selected) swatch else BorderCol,
                                            shape = RoundedCornerShape(10.dp)
                                        )
                                        .clickable {
                                            applyTheme(themeId)
                                            onUpdateConfig(snapshot.config.copy(theme = themeId))
                                        }
                                        .padding(vertical = 10.dp, horizontal = 4.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(18.dp)
                                            .clip(CircleShape)
                                            .background(swatch)
                                    )
                                    Text(
                                        label,
                                        color = if (selected) TextPrimary else TextSecondary,
                                        fontSize = 10.sp,
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        }
                    }

                    Text("IDENTIDAD", color = TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.8.sp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(BgCard)
                            .border(1.dp, BorderCol, RoundedCornerShape(14.dp))
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        OutlinedTextField(
                            value = name,
                            onValueChange = { name = it },
                            label = { Text("Nombre visible") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            colors = darkFieldColors()
                        )
                        IconPicker(selected = icon, onSelect = { icon = it })
                    }

                    Text("SEGURIDAD Y RED", color = TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.8.sp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(BgCard)
                            .border(1.dp, BorderCol, RoundedCornerShape(14.dp))
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        OutlinedTextField(
                            value = vlan,
                            onValueChange = { vlan = it },
                            label = { Text("Subred / VLAN (opcional)") },
                            placeholder = { Text("ej. casa, familia", color = TextMuted) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            colors = darkFieldColors()
                        )
                        OutlinedTextField(
                            value = pin,
                            onValueChange = { pin = it },
                            label = { Text("PIN / Contraseña (E2EE)") },
                            placeholder = { Text("Vacío = red abierta", color = TextMuted) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            colors = darkFieldColors()
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                value = tcpPort,
                                onValueChange = { tcpPort = it },
                                label = { Text("Puerto TCP") },
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                                colors = darkFieldColors()
                            )
                            OutlinedTextField(
                                value = udpPort,
                                onValueChange = { udpPort = it },
                                label = { Text("Puerto UDP") },
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                                colors = darkFieldColors()
                            )
                        }
                        OutlinedTextField(
                            value = downloadSubfolder,
                            onValueChange = { downloadSubfolder = it },
                            label = { Text("Subcarpeta en Descargas") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            colors = darkFieldColors()
                        )
                    }

                    Text("COMPORTAMIENTO", color = TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.8.sp)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(BgCard)
                            .border(1.dp, BorderCol, RoundedCornerShape(14.dp))
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Auto-limpieza del historial", color = TextSecondary, fontSize = 12.sp)
                            Row(
                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                listOf(0 to "Nunca", 1 to "1 h", 6 to "6 h", 24 to "24 h", 168 to "7 días").forEach { (h, lbl) ->
                                    val sel = retentionHours == h
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (sel) Color(0xFF172840) else BgInput)
                                            .border(1.dp, if (sel) Color(0xFF2F5580) else BorderCol, RoundedCornerShape(8.dp))
                                            .clickable { retentionHours = h }
                                            .padding(horizontal = 11.dp, vertical = 7.dp)
                                    ) {
                                        Text(lbl, color = if (sel) TextPrimary else TextSecondary, fontSize = 12.sp)
                                    }
                                }
                            }
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Modo de energía (refresco)", color = TextSecondary, fontSize = 12.sp)
                            Row(
                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                listOf(2 to "Tiempo real (2 s)", 5 to "Equilibrado (5 s)", 15 to "Ahorro (15 s)").forEach { (s, lbl) ->
                                    val sel = refreshSecs == s
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (sel) Color(0xFF172840) else BgInput)
                                            .border(1.dp, if (sel) Color(0xFF2F5580) else BorderCol, RoundedCornerShape(8.dp))
                                            .clickable { refreshSecs = s }
                                            .padding(horizontal = 11.dp, vertical = 7.dp)
                                    ) {
                                        Text(lbl, color = if (sel) TextPrimary else TextSecondary, fontSize = 12.sp)
                                    }
                                }
                            }
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Modo de recepción", color = TextSecondary, fontSize = 12.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                listOf("auto" to "Aceptar siempre", "contacts_only" to "Solo guardados").forEach { (mode, lbl) ->
                                    val sel = receiveMode == mode
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(if (sel) Color(0xFF172840) else BgInput)
                                            .border(1.dp, if (sel) Color(0xFF2F5580) else BorderCol, RoundedCornerShape(8.dp))
                                            .clickable { receiveMode = mode }
                                            .padding(horizontal = 11.dp, vertical = 7.dp)
                                    ) {
                                        Text(lbl, color = if (sel) TextPrimary else TextSecondary, fontSize = 12.sp)
                                    }
                                }
                            }
                        }
                        HorizontalDivider(color = BorderCol, thickness = 1.dp)
                        Row(
                            modifier = Modifier.fillMaxWidth().clickable { autoSync = !autoSync },
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Sincronizar automáticamente", color = TextPrimary, fontSize = 13.5.sp)
                            Switch(
                                checked = autoSync,
                                onCheckedChange = { autoSync = it },
                                colors = SwitchDefaults.colors(checkedTrackColor = AccentEmerald)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().clickable { notificationsEnabled = !notificationsEnabled },
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Notificaciones en segundo plano", color = TextPrimary, fontSize = 13.5.sp)
                            Switch(
                                checked = notificationsEnabled,
                                onCheckedChange = { notificationsEnabled = it },
                                colors = SwitchDefaults.colors(checkedTrackColor = AccentEmerald)
                            )
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                }
            }
        }
    }
}

@Composable
private fun ItemCard(
    item: QueueItem,
    onOpen: () -> Unit,
    onViewPhoto: () -> Unit,
    onCopy: () -> Unit,
    onOpenUrl: (String) -> Unit,
    onRetry: () -> Unit,
    onDelete: () -> Unit
) {
    val badgeColor = when (item.status) {
        ItemStatus.Delivered, ItemStatus.Received -> AccentEmerald
        ItemStatus.Pending, ItemStatus.Transferring -> AccentAmber
        ItemStatus.Failed -> AccentRose
    }
    val isImage = item.kind == ItemKind.File && item.filePath != null && isImagePath(item.filePath)
    val foundUrl = remember(item.messageText) { item.messageText?.let(::extractFirstUrl) }
    val inlineThumb = remember(item.filePath, isImage) {
        if (isImage && item.filePath != null) decodeSampledBitmap(item.filePath, 720) else null
    }
    val (itemIcon, iconTint, iconBg) = when {
        isImage -> Triple(Icons.Default.Image, Color(0xFF60A5FA), Color(0xFF132438))
        foundUrl != null -> Triple(Icons.Default.Link, Color(0xFF38BDF8), Color(0xFF122836))
        item.direction == ItemDirection.Outgoing && item.kind == ItemKind.File ->
            Triple(Icons.Default.UploadFile, AccentBlue, Color(0xFF15243A))
        item.direction == ItemDirection.Incoming && item.kind == ItemKind.File ->
            Triple(Icons.Default.FileDownload, AccentEmerald, Color(0xFF102A24))
        item.direction == ItemDirection.Outgoing && item.kind == ItemKind.Message ->
            Triple(Icons.Default.ChatBubbleOutline, Color(0xFFA78BDA), Color(0xFF211C34))
        else -> Triple(Icons.Default.Forum, Color(0xFF22D3EE), Color(0xFF132833))
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(BgCard)
            .border(1.dp, BorderCol, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // Inline photo preview so the user immediately sees the image without tapping "Ver foto"
        if (inlineThumb != null) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(170.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(BgInput)
                    .clickable { onViewPhoto() }
            ) {
                Image(
                    bitmap = inlineThumb.asImageBitmap(),
                    contentDescription = item.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize()
                )
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(Color(0xB80B0F14))
                        .padding(horizontal = 8.dp, vertical = 3.dp)
                ) {
                    Text(
                        item.deliveryBadge(),
                        color = badgeColor,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }

        if (item.kind == ItemKind.Message && !item.messageText.isNullOrBlank()) {
            // Single clean message text (no duplicated title!)
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(if (item.direction == ItemDirection.Incoming) AccentEmerald else AccentBlue)
                    )
                    Spacer(Modifier.width(7.dp))
                    Text(
                        "${item.peerName} · ${formatRelativeTime(item.updatedAt)}",
                        color = TextMuted,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Spacer(Modifier.width(8.dp))
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(badgeColor.copy(alpha = 0.14f))
                        .padding(horizontal = 7.dp, vertical = 3.dp)
                ) {
                    Text(
                        item.deliveryBadge(),
                        color = badgeColor,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
            Text(
                item.messageText,
                color = TextPrimary,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                maxLines = 5,
                overflow = TextOverflow.Ellipsis
            )
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (inlineThumb == null) {
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(iconBg),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            itemIcon,
                            contentDescription = null,
                            tint = iconTint,
                            modifier = Modifier.size(19.dp)
                        )
                    }
                    Spacer(Modifier.width(10.dp))
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        item.title,
                        color = TextPrimary,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        "${item.peerName} · ${formatBytes(item.sizeBytes)} · ${formatRelativeTime(item.updatedAt)}",
                        color = TextMuted,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                if (inlineThumb == null) {
                    Spacer(Modifier.width(6.dp))
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(badgeColor.copy(alpha = 0.14f))
                            .padding(horizontal = 7.dp, vertical = 3.dp)
                    ) {
                        Text(
                            item.deliveryBadge(),
                            color = badgeColor,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }
            }
        }

        // Clean, calm icon action row (no screaming red text buttons!)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (item.kind == ItemKind.Message && !item.messageText.isNullOrBlank()) {
                ActionIconPill(Icons.Default.ContentCopy, "Copiar", AccentEmerald, onCopy)
                if (foundUrl != null) {
                    Spacer(Modifier.width(6.dp))
                    ActionIconPill(Icons.Default.OpenInNew, "Enlace", AccentBlue) { onOpenUrl(foundUrl) }
                }
            }
            if (item.kind == ItemKind.File && item.filePath != null) {
                if (isImage) {
                    ActionIconPill(Icons.Default.Fullscreen, "Ampliar", TextSecondary, onViewPhoto)
                    Spacer(Modifier.width(6.dp))
                }
                ActionIconPill(Icons.Default.FolderOpen, "Abrir", TextSecondary, onOpen)
            }
            if (item.status == ItemStatus.Failed) {
                Spacer(Modifier.width(6.dp))
                ActionIconPill(Icons.Default.Refresh, "Reintentar", AccentAmber, onRetry)
            }
            Spacer(Modifier.width(6.dp))
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(BgInput)
                    .clickable { onDelete() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    Icons.Default.DeleteOutline,
                    contentDescription = "Borrar",
                    tint = TextMuted,
                    modifier = Modifier.size(17.dp)
                )
            }
        }
    }
}

@Composable
private fun ActionIconPill(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .height(32.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(BgInput)
            .clickable { onClick() }
            .padding(horizontal = 9.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(15.dp))
        Spacer(Modifier.width(4.dp))
        Text(label, color = tint, fontSize = 11.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun PhotoViewerDialog(
    item: QueueItem,
    onOpenExternal: () -> Unit,
    onDismiss: () -> Unit
) {
    val bitmap = remember(item.filePath) {
        item.filePath?.let { decodeSampledBitmap(it, 1600) }
    }
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xF0080B10))
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        item.title,
                        color = TextPrimary,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        "${item.peerName} · ${formatBytes(item.sizeBytes)}",
                        color = TextMuted,
                        fontSize = 12.sp
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(onClick = onOpenExternal) {
                        Text("Abrir", color = AccentBlue, fontSize = 13.sp)
                    }
                    Button(
                        onClick = onDismiss,
                        colors = ButtonDefaults.buttonColors(containerColor = BgCard),
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp)
                    ) {
                        Text("Cerrar", color = TextPrimary, fontSize = 13.sp)
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(BgMain)
                    .border(1.dp, BorderCol, RoundedCornerShape(14.dp)),
                contentAlignment = Alignment.Center
            ) {
                if (bitmap != null) {
                    Image(
                        bitmap = bitmap.asImageBitmap(),
                        contentDescription = item.title,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxSize().padding(8.dp)
                    )
                } else {
                    Text(
                        "No se pudo cargar la imagen",
                        color = TextMuted,
                        fontSize = 14.sp
                    )
                }
            }
        }
    }
}

private fun isImagePath(path: String): Boolean {
    val ext = path.substringAfterLast('.', "").lowercase()
    return ext in setOf("png", "jpg", "jpeg", "webp", "gif", "bmp")
}

private fun extractFirstUrl(text: String): String? {
    for (raw in text.split(Regex("\\s+"))) {
        val trimmed = raw.trim('(', ')', '[', ']', '<', '>', '"', '\'', ',', ';').trimEnd('.')
        val lower = trimmed.lowercase()
        if ((lower.startsWith("http://") || lower.startsWith("https://")) && trimmed.length > 10) {
            return trimmed
        }
        if (lower.startsWith("www.") && trimmed.length > 7 && trimmed.contains('.')) {
            return "https://$trimmed"
        }
    }
    return null
}

private fun decodeSampledBitmap(path: String, maxDim: Int): android.graphics.Bitmap? {
    val file = File(path)
    if (!file.exists()) return null
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, bounds)
    var sample = 1
    while (bounds.outWidth / sample > maxDim || bounds.outHeight / sample > maxDim) {
        sample *= 2
    }
    val opts = BitmapFactory.Options().apply { inSampleSize = sample }
    return runCatching { BitmapFactory.decodeFile(path, opts) }.getOrNull()
}

private data class PendingPreviewData(
    val emoji: String,
    val title: String,
    val subtitle: String,
    val highlightSubtitle: Boolean = false
)

private fun buildPendingPreview(context: android.content.Context, payload: PendingPayload): PendingPreviewData {
    return when (payload) {
        is PendingPayload.Files -> {
            if (payload.uris.size == 1) {
                val uri = payload.uris[0]
                val (name, size) = queryUriMeta(context, uri)
                val mime = context.contentResolver.getType(uri).orEmpty()
                val isImg = mime.startsWith("image/") || isImagePath(name)
                PendingPreviewData(
                    emoji = if (isImg) "🖼️" else "📄",
                    title = name,
                    subtitle = "${if (isImg) "Imagen" else "Archivo"} · ${if (size > 0L) formatBytes(size) else "Listo para enviar"}"
                )
            } else {
                var total = 0L
                val names = mutableListOf<String>()
                payload.uris.forEachIndexed { idx, uri ->
                    val (n, s) = queryUriMeta(context, uri)
                    total += s
                    if (idx < 2) names.add(n)
                }
                val more = if (payload.uris.size > 2) " +${payload.uris.size - 2} más" else ""
                PendingPreviewData(
                    emoji = "📦",
                    title = "${payload.uris.size} archivos · ${if (total > 0L) formatBytes(total) else "Listos"}",
                    subtitle = names.joinToString(", ") + more
                )
            }
        }
        is PendingPayload.Folder -> {
            val (name, _) = queryUriMeta(context, payload.treeUri)
            PendingPreviewData(
                emoji = "📁",
                title = name.ifBlank { "Carpeta seleccionada" },
                subtitle = "Se comprimirá automáticamente en .zip"
            )
        }
        is PendingPayload.Text -> {
            val hasUrl = extractFirstUrl(payload.text) != null
            PendingPreviewData(
                emoji = if (hasUrl) "🔗" else "💬",
                title = payload.text.trim().take(120),
                subtitle = if (hasUrl) "Enlace detectado · ${payload.text.length} caract." else "Texto · ${payload.text.length} caract.",
                highlightSubtitle = hasUrl
            )
        }
    }
}

private fun queryUriMeta(context: android.content.Context, uri: Uri): Pair<String, Long> {
    var name = uri.lastPathSegment?.substringAfterLast('/') ?: "archivo"
    var size = 0L
    runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                val nameIdx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                val sizeIdx = c.getColumnIndex(OpenableColumns.SIZE)
                if (nameIdx >= 0 && !c.isNull(nameIdx)) name = c.getString(nameIdx)
                if (sizeIdx >= 0 && !c.isNull(sizeIdx)) size = c.getLong(sizeIdx)
            }
        }
    }
    return name to size
}

private fun decodeSampledUriBitmap(context: android.content.Context, uri: Uri, maxDim: Int): android.graphics.Bitmap? {
    return runCatching {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
        var sample = 1
        while (bounds.outWidth / sample > maxDim || bounds.outHeight / sample > maxDim) {
            sample *= 2
        }
        val opts = BitmapFactory.Options().apply { inSampleSize = sample }
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, opts) }
    }.getOrNull()
}

@Composable
private fun ContactCard(
    contact: Contact,
    online: Boolean,
    selected: Boolean,
    onSelect: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(if (selected) Color(0xFF1E2B42) else BgCard)
            .border(1.dp, if (selected) AccentBlue else BorderCol, RoundedCornerShape(12.dp))
            .clickable { onSelect() }
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(CircleShape)
                .background(Color(0xFF232F44)),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                presetIconVector(contact.icon),
                contentDescription = null,
                tint = AccentBlue,
                modifier = Modifier.size(20.dp)
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(if (online) AccentEmerald else TextMuted)
                )
                Spacer(Modifier.width(6.dp))
                Text(contact.name, color = TextPrimary, fontWeight = FontWeight.SemiBold)
            }
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                if (contact.ip.isNotBlank()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(4.dp))
                                .background(AccentEmerald.copy(alpha = 0.14f))
                                .padding(horizontal = 5.dp, vertical = 1.dp)
                        ) {
                            Text("LAN", color = AccentEmerald, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                        }
                        Spacer(Modifier.width(6.dp))
                        Text("${contact.ip}:${contact.port}", color = TextSecondary, fontSize = 11.sp, maxLines = 1)
                    }
                }
                val ts = contact.normalizedTailscaleIp()
                if (ts != null) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(4.dp))
                                .background(AccentBlue.copy(alpha = 0.14f))
                                .padding(horizontal = 5.dp, vertical = 1.dp)
                        ) {
                            Text("VPN", color = AccentBlue, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                        }
                        Spacer(Modifier.width(6.dp))
                        Text("$ts:${contact.port}", color = TextSecondary, fontSize = 11.sp, maxLines = 1)
                    }
                }
            }
        }
        IconButton(onClick = onEdit) {
            Icon(Icons.Default.Edit, contentDescription = "Editar", tint = TextSecondary, modifier = Modifier.size(18.dp))
        }
        IconButton(onClick = onDelete) {
            Icon(Icons.Default.Delete, contentDescription = "Eliminar", tint = AccentRose, modifier = Modifier.size(18.dp))
        }
    }
}

@Composable
private fun ContactDialog(
    initial: Contact?,
    defaultPort: Int,
    onDismiss: () -> Unit,
    onSave: (Contact) -> String?
) {
    var name by remember { mutableStateOf(initial?.name ?: "") }
    var ip by remember { mutableStateOf(initial?.ip ?: "") }
    var tsIp by remember { mutableStateOf(initial?.tailscaleIp ?: "") }
    var port by remember { mutableStateOf((initial?.port ?: defaultPort).toString()) }
    var icon by remember { mutableStateOf(initial?.icon ?: "pc") }
    var error by remember { mutableStateOf<String?>(null) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = BgSidebar,
        title = { Text(if (initial != null) "Editar equipo" else "Añadir equipo", color = TextPrimary) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Nombre (ej. Mi PC)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = darkFieldColors()
                )
                OutlinedTextField(
                    value = ip,
                    onValueChange = { ip = it },
                    label = { Text("IP Wi-Fi / LAN (opcional)") },
                    placeholder = { Text("192.168.1.42", color = TextMuted) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = darkFieldColors()
                )
                OutlinedTextField(
                    value = tsIp,
                    onValueChange = { tsIp = it },
                    label = { Text("IP VPN (opcional · Tailscale, ZeroTier...)") },
                    placeholder = { Text("100.x.y.z", color = TextMuted) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = darkFieldColors()
                )
                OutlinedTextField(
                    value = port,
                    onValueChange = { port = it.filter(Char::isDigit) },
                    label = { Text("Puerto") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = darkFieldColors()
                )
                IconPicker(selected = icon, onSelect = { icon = it })
                if (error != null) {
                    Text(error!!, color = AccentRose, fontSize = 12.sp)
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    val contact = Contact(
                        id = initial?.id ?: java.util.UUID.randomUUID().toString(),
                        name = name,
                        ip = ip,
                        tailscaleIp = tsIp.takeIf { it.isNotBlank() },
                        port = port.toIntOrNull() ?: defaultPort,
                        icon = icon,
                        deviceId = initial?.deviceId,
                        notes = initial?.notes ?: "",
                        lastSeen = initial?.lastSeen ?: 0L
                    )
                    error = onSave(contact)
                },
                colors = ButtonDefaults.buttonColors(containerColor = AccentBlue)
            ) { Text("Guardar") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancelar", color = TextSecondary) }
        }
    )
}

@Composable
private fun SendActionTile(
    icon: ImageVector,
    label: String,
    accent: Color,
    highlighted: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Row(
        modifier = modifier
            .height(50.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (highlighted) accent else BgCard)
            .border(
                1.dp,
                if (highlighted) accent else BorderCol,
                RoundedCornerShape(12.dp)
            )
            .clickable { onClick() }
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (highlighted) Color.White else accent,
            modifier = Modifier.size(20.dp)
        )
        Spacer(Modifier.width(8.dp))
        Text(
            label,
            color = if (highlighted) Color.White else TextPrimary,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1
        )
    }
}

@Composable
private fun RecipientPickerDialog(
    payload: PendingPayload,
    contacts: List<Contact>,
    groups: List<DeviceGroup>,
    discovered: Map<String, DiscoveredPeer>,
    onDismiss: () -> Unit,
    onTakeAnotherPhoto: () -> Unit,
    onAddMoreFiles: () -> Unit,
    onRemoveFile: (Uri) -> Unit,
    onPickContact: (String?) -> Unit,
    onPickGroup: (String) -> Unit
) {
    val context = LocalContext.current
    val previewCardData = remember(payload) {
        buildPendingPreview(context, payload)
    }
    val thumbBitmap = remember(payload) {
        if (payload is PendingPayload.Files && payload.uris.size == 1) {
            val uri = payload.uris[0]
            val mime = context.contentResolver.getType(uri).orEmpty()
            if (mime.startsWith("image/") || isImagePath(previewCardData.title)) {
                decodeSampledUriBitmap(context, uri, 220)
            } else {
                null
            }
        } else {
            null
        }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = BgSidebar,
        title = { Text("¿A quién se lo envías?", color = TextPrimary, fontSize = 18.sp, fontWeight = FontWeight.Bold) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // Vista previa de lo que se va a enviar
                if (payload is PendingPayload.Files && payload.uris.size > 1) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(BgInput)
                            .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Text(
                            previewCardData.title,
                            color = TextPrimary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            payload.uris.forEach { uri ->
                                val itemThumb = remember(uri) {
                                    val (n, _) = queryUriMeta(context, uri)
                                    val mime = context.contentResolver.getType(uri).orEmpty()
                                    if (mime.startsWith("image/") || isImagePath(n)) {
                                        decodeSampledUriBitmap(context, uri, 180)
                                    } else {
                                        null
                                    }
                                }
                                Box(modifier = Modifier.size(62.dp)) {
                                    if (itemThumb != null) {
                                        Image(
                                            bitmap = itemThumb.asImageBitmap(),
                                            contentDescription = null,
                                            contentScale = ContentScale.Crop,
                                            modifier = Modifier
                                                .fillMaxSize()
                                                .clip(RoundedCornerShape(8.dp))
                                                .border(1.dp, BorderCol, RoundedCornerShape(8.dp))
                                        )
                                    } else {
                                        Box(
                                            modifier = Modifier
                                                .fillMaxSize()
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(BgCard)
                                                .border(1.dp, BorderCol, RoundedCornerShape(8.dp)),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Icon(
                                                Icons.Default.InsertDriveFile,
                                                contentDescription = null,
                                                tint = AccentBlue,
                                                modifier = Modifier.size(22.dp)
                                            )
                                        }
                                    }
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.TopEnd)
                                            .padding(2.dp)
                                            .size(20.dp)
                                            .clip(CircleShape)
                                            .background(Color(0xCC0D1117))
                                            .clickable { onRemoveFile(uri) },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            Icons.Default.Close,
                                            contentDescription = "Quitar",
                                            tint = Color.White,
                                            modifier = Modifier.size(12.dp)
                                        )
                                    }
                                }
                            }
                        }
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(BgInput)
                            .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (thumbBitmap != null) {
                            Image(
                                bitmap = thumbBitmap.asImageBitmap(),
                                contentDescription = previewCardData.title,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .size(54.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .border(1.dp, BorderCol, RoundedCornerShape(8.dp))
                            )
                        } else {
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(BgCard)
                                    .border(1.dp, BorderCol, RoundedCornerShape(8.dp)),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    when (payload) {
                                        is PendingPayload.Folder -> Icons.Default.FolderZip
                                        is PendingPayload.Text -> if (previewCardData.highlightSubtitle) Icons.Default.Link else Icons.Default.ChatBubbleOutline
                                        is PendingPayload.Files -> Icons.Default.InsertDriveFile
                                    },
                                    contentDescription = null,
                                    tint = AccentBlue,
                                    modifier = Modifier.size(22.dp)
                                )
                            }
                        }
                        Spacer(Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                previewCardData.title,
                                color = TextPrimary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                previewCardData.subtitle,
                                color = if (previewCardData.highlightSubtitle) AccentBlue else TextMuted,
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
                if (payload is PendingPayload.Files) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color(0xFF102A33))
                                .border(1.dp, Color(0xFF06B6D4).copy(alpha = 0.6f), RoundedCornerShape(10.dp))
                                .clickable { onTakeAnotherPhoto() }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.Center
                        ) {
                            Icon(
                                Icons.Default.AddAPhoto,
                                contentDescription = null,
                                tint = Color(0xFF22D3EE),
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(6.dp))
                            Text(
                                "Otra foto",
                                color = Color(0xFF67E8F9),
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgCard)
                                .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                                .clickable { onAddMoreFiles() }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.Center
                        ) {
                            Icon(
                                Icons.Default.Add,
                                contentDescription = null,
                                tint = AccentBlue,
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(4.dp))
                            Text(
                                "Más archivos",
                                color = TextPrimary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium
                            )
                        }
                    }
                }
                Spacer(Modifier.height(2.dp))
                // Cualquier equipo (broadcast)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(BgCard)
                        .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                        .clickable { onPickContact(null) }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("🗂", fontSize = 20.sp)
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Cualquier equipo", color = TextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                        Text("El primero que se conecte lo recoge", color = TextMuted, fontSize = 11.sp)
                    }
                    Icon(Icons.Default.Send, contentDescription = null, tint = AccentBlue, modifier = Modifier.size(18.dp))
                }

                // Groups
                if (groups.isNotEmpty()) {
                    Text("GRUPOS", color = TextMuted, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                    groups.forEach { grp ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgCard)
                                .border(1.dp, AccentAmber.copy(alpha = 0.6f), RoundedCornerShape(10.dp))
                                .clickable { onPickGroup(grp.id) }
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(iconGlyph(grp.icon), fontSize = 20.sp)
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(grp.name, color = TextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                                Text("${grp.memberIds.size} destinatarios independientes", color = TextMuted, fontSize = 11.sp)
                            }
                            Icon(Icons.Default.Send, contentDescription = null, tint = AccentAmber, modifier = Modifier.size(18.dp))
                        }
                    }
                }

                // Saved contacts
                contacts.forEach { contact ->
                    val online = discovered[contact.deviceId]?.let { nowUnix() - it.lastSeen <= 65 } == true ||
                        discovered.values.any {
                            (contact.matchesIp(it.ip) || (it.tailscaleIp != null && contact.matchesIp(it.tailscaleIp))) &&
                                nowUnix() - it.lastSeen <= 65
                        }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(BgCard)
                            .border(1.dp, if (online) AccentEmerald.copy(alpha = 0.5f) else BorderCol, RoundedCornerShape(10.dp))
                            .clickable { onPickContact(contact.id) }
                            .padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(iconGlyph(contact.icon), fontSize = 20.sp)
                        Spacer(Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(if (online) AccentEmerald else TextMuted)
                                )
                                Spacer(Modifier.width(6.dp))
                                Text(contact.name, color = TextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                            }
                            val addr = buildString {
                                if (contact.ip.isNotBlank()) append(contact.ip)
                                val ts = contact.normalizedTailscaleIp()
                                if (ts != null) {
                                    if (isNotEmpty()) append(" · ")
                                    append("VPN $ts")
                                }
                            }
                            Text(addr, color = TextMuted, fontSize = 11.sp)
                        }
                        Icon(Icons.Default.Send, contentDescription = null, tint = AccentEmerald, modifier = Modifier.size(18.dp))
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancelar", color = TextSecondary) }
        }
    )
}

@Composable
private fun GroupDialog(
    initial: DeviceGroup?,
    contacts: List<Contact>,
    onDismiss: () -> Unit,
    onSave: (DeviceGroup) -> String?
) {
    var name by remember { mutableStateOf(initial?.name ?: "") }
    var icon by remember { mutableStateOf(initial?.icon ?: "family") }
    var members by remember { mutableStateOf(initial?.memberIds?.toSet() ?: emptySet()) }
    var error by remember { mutableStateOf<String?>(null) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = BgSidebar,
        title = { Text(if (initial != null) "Editar grupo" else "Crear grupo", color = TextPrimary) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Nombre (ej. Familia, PCs Casa)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = darkFieldColors()
                )
                Text("Equipos en este grupo", color = TextSecondary, fontSize = 12.sp)
                contacts.forEach { c ->
                    val checked = members.contains(c.id)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (checked) Color(0xFF1E3A5F) else BgCard)
                            .border(1.dp, if (checked) AccentBlue else BorderCol, RoundedCornerShape(8.dp))
                            .clickable {
                                members = if (checked) members - c.id else members + c.id
                            }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(
                            checked = checked,
                            onCheckedChange = {
                                members = if (checked) members - c.id else members + c.id
                            }
                        )
                        Text(iconGlyph(c.icon), fontSize = 18.sp)
                        Spacer(Modifier.width(8.dp))
                        Text(c.name, color = TextPrimary, fontSize = 13.sp)
                    }
                }
                if (error != null) {
                    Text(error!!, color = AccentRose, fontSize = 12.sp)
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    val grp = DeviceGroup(
                        id = initial?.id ?: java.util.UUID.randomUUID().toString(),
                        name = name,
                        icon = icon,
                        memberIds = members.toList()
                    )
                    error = onSave(grp)
                },
                colors = ButtonDefaults.buttonColors(containerColor = AccentBlue)
            ) { Text("Guardar grupo") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancelar", color = TextSecondary) }
        }
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun IconPicker(selected: String, onSelect: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text("Icono del equipo", color = TextSecondary, fontSize = 12.sp)
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ICON_PRESETS.forEach { (key, _) ->
                val active = selected == key
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (active) Color(0xFF1E3A5F) else BgInput)
                        .border(1.dp, if (active) AccentBlue else BorderCol, RoundedCornerShape(8.dp))
                        .clickable { onSelect(key) },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        presetIconVector(key),
                        contentDescription = null,
                        tint = if (active) Color(0xFF93C5FD) else TextSecondary,
                        modifier = Modifier.size(19.dp)
                    )
                }
            }
        }
    }
}

private fun presetIconVector(key: String): ImageVector = when (key) {
    "pc" -> Icons.Default.DesktopWindows
    "laptop" -> Icons.Default.Laptop
    "phone" -> Icons.Default.PhoneAndroid
    "tablet" -> Icons.Default.TabletAndroid
    "server" -> Icons.Default.Dns
    "sister", "person" -> Icons.Default.Person
    "family" -> Icons.Default.Group
    "home" -> Icons.Default.Home
    "work" -> Icons.Default.Work
    "gaming" -> Icons.Default.SportsEsports
    "tv" -> Icons.Default.Tv
    "star" -> Icons.Default.Star
    "heart" -> Icons.Default.Favorite
    "box" -> Icons.Default.Inbox
    "rocket" -> Icons.Default.RocketLaunch
    "cloud" -> Icons.Default.Cloud
    "music" -> Icons.Default.MusicNote
    "camera" -> Icons.Default.PhotoCamera
    "cat", "dog" -> Icons.Default.Pets
    "coffee" -> Icons.Default.LocalCafe
    "bolt" -> Icons.Default.Bolt
    "shield" -> Icons.Default.Security
    "folder" -> Icons.Default.Folder
    else -> Icons.Default.Devices
}

@Composable
private fun ChatTabContent(
    snapshot: AppSnapshot,
    initialContactId: String?,
    onSendText: (String, String?, String?) -> Unit,
    onPickFiles: () -> Unit,
    onTakePhoto: () -> Unit,
    onOpenItem: (QueueItem) -> Unit,
    onViewPhoto: (QueueItem) -> Unit,
    onCopyText: (String) -> Unit,
    onOpenUrl: (String) -> Unit
) {
    var chatContactId by remember { mutableStateOf<String?>(initialContactId) }
    var chatGroupId by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }

    val selectedContact = remember(chatContactId, snapshot.contacts) {
        snapshot.contacts.firstOrNull { it.id == chatContactId }
    }
    val selectedGroup = remember(chatGroupId, snapshot.groups) {
        snapshot.groups.firstOrNull { it.id == chatGroupId }
    }

    val messages = remember(snapshot.items, chatContactId, chatGroupId, selectedContact) {
        snapshot.items
            .filter { item ->
                when {
                    selectedGroup != null -> item.groupId == selectedGroup.id
                    selectedContact != null -> item.peerId == selectedContact.id ||
                        item.peerId == selectedContact.deviceId ||
                        (item.peerIp != null && selectedContact.matchesIp(item.peerIp))
                    else -> true
                }
            }
            .sortedBy { it.createdAt }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        // Horizontal peer/group selector strip
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(BgSidebar)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ChatTargetChip(
                label = "General",
                online = false,
                selected = chatContactId == null && chatGroupId == null,
                onClick = { chatContactId = null; chatGroupId = null }
            )
            snapshot.groups.forEach { grp ->
                ChatTargetChip(
                    label = grp.name,
                    online = false,
                    selected = chatGroupId == grp.id,
                    onClick = { chatGroupId = grp.id; chatContactId = null }
                )
            }
            snapshot.contacts.forEach { c ->
                val online = snapshot.discovered[c.deviceId]?.let { nowUnix() - it.lastSeen <= 65 } == true ||
                    snapshot.discovered.values.any {
                        (c.matchesIp(it.ip) || (it.tailscaleIp != null && c.matchesIp(it.tailscaleIp))) &&
                            nowUnix() - it.lastSeen <= 65
                    }
                ChatTargetChip(
                    label = c.name,
                    online = online,
                    selected = chatContactId == c.id,
                    onClick = { chatContactId = c.id; chatGroupId = null }
                )
            }
        }
        HorizontalDivider(color = BorderCol, thickness = 1.dp)

        // Messages list
        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (messages.isEmpty()) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 48.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Icon(
                                Icons.Default.ChatBubbleOutline,
                                contentDescription = null,
                                tint = TextMuted,
                                modifier = Modifier.size(36.dp)
                            )
                            Spacer(Modifier.height(8.dp))
                            Text(
                                when {
                                    selectedContact != null -> "Empieza a hablar con ${selectedContact.name}"
                                    selectedGroup != null -> "Empieza a hablar en ${selectedGroup.name}"
                                    else -> "Sin mensajes todavía"
                                },
                                color = TextMuted,
                                fontSize = 13.sp
                            )
                        }
                    }
                }
            } else {
                items(messages, key = { "chat-${it.id}-${it.direction.wire}" }) { item ->
                    val isOut = item.direction == ItemDirection.Outgoing
                    val isImage = item.kind == ItemKind.File && item.filePath != null && isImagePath(item.filePath)
                    val thumb = remember(item.filePath, isImage) {
                        if (isImage && item.filePath != null) decodeSampledBitmap(item.filePath, 540) else null
                    }
                    val url = remember(item.messageText) { item.messageText?.let(::extractFirstUrl) }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = if (isOut) Arrangement.End else Arrangement.Start
                    ) {
                        Column(
                            modifier = Modifier
                                .widthIn(max = 285.dp)
                                .clip(
                                    RoundedCornerShape(
                                        topStart = 14.dp,
                                        topEnd = 14.dp,
                                        bottomStart = if (isOut) 14.dp else 4.dp,
                                        bottomEnd = if (isOut) 4.dp else 14.dp
                                    )
                                )
                                .background(if (isOut) Color(0xFF193354) else Color(0xFF16202E))
                                .border(1.dp, if (isOut) Color(0xFF284B78) else BorderCol, RoundedCornerShape(14.dp))
                                .padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(5.dp)
                        ) {
                            if (chatContactId == null) {
                                Text(
                                    if (isOut) "→ ${item.peerName}" else item.peerName,
                                    color = if (isOut) AccentBlue else AccentEmerald,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }
                            if (thumb != null) {
                                Image(
                                    bitmap = thumb.asImageBitmap(),
                                    contentDescription = item.title,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(145.dp)
                                        .clip(RoundedCornerShape(9.dp))
                                        .clickable { onViewPhoto(item) }
                                )
                            }
                            if (item.kind == ItemKind.Message && !item.messageText.isNullOrBlank()) {
                                Text(
                                    item.messageText,
                                    color = TextPrimary,
                                    fontSize = 14.sp,
                                    lineHeight = 19.sp
                                )
                            } else if (thumb == null) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    modifier = Modifier.clickable { onOpenItem(item) }
                                ) {
                                    Icon(
                                        Icons.Default.InsertDriveFile,
                                        contentDescription = null,
                                        tint = AccentBlue,
                                        modifier = Modifier.size(18.dp)
                                    )
                                    Spacer(Modifier.width(6.dp))
                                    Text(
                                        item.title,
                                        color = TextPrimary,
                                        fontSize = 13.sp,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    if (item.kind == ItemKind.Message && !item.messageText.isNullOrBlank()) {
                                        Text(
                                            "Copiar",
                                            color = AccentEmerald,
                                            fontSize = 10.sp,
                                            modifier = Modifier.clickable { onCopyText(item.messageText) }
                                        )
                                    }
                                    if (url != null) {
                                        Text(
                                            "Abrir",
                                            color = Color(0xFF60A5FA),
                                            fontSize = 10.sp,
                                            modifier = Modifier.clickable { onOpenUrl(url) }
                                        )
                                    }
                                }
                                Text(
                                    "${formatRelativeTime(item.updatedAt)} · ${if (isOut) item.deliveryBadge() else "✓"}",
                                    color = TextMuted,
                                    fontSize = 10.sp
                                )
                            }
                        }
                    }
                }
            }
        }

        // Composer bar
        HorizontalDivider(color = BorderCol, thickness = 1.dp)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(BgSidebar)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            IconButton(onClick = onPickFiles, modifier = Modifier.size(38.dp)) {
                Icon(Icons.Default.AttachFile, contentDescription = "Archivo", tint = TextSecondary, modifier = Modifier.size(20.dp))
            }
            IconButton(onClick = onTakePhoto, modifier = Modifier.size(38.dp)) {
                Icon(Icons.Default.PhotoCamera, contentDescription = "Foto", tint = Color(0xFF22D3EE), modifier = Modifier.size(20.dp))
            }
            OutlinedTextField(
                value = draft,
                onValueChange = { draft = it },
                placeholder = { Text("Escribe un mensaje...", color = TextMuted, fontSize = 13.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f),
                shape = RoundedCornerShape(22.dp),
                colors = darkFieldColors()
            )
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(if (draft.isNotBlank()) AccentBlue else BgCard)
                    .clickable(enabled = draft.isNotBlank()) {
                        val txt = draft.trim()
                        if (txt.isNotEmpty()) {
                            onSendText(txt, chatContactId, chatGroupId)
                            draft = ""
                        }
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    Icons.Default.Send,
                    contentDescription = "Enviar",
                    tint = if (draft.isNotBlank()) Color.White else TextMuted,
                    modifier = Modifier.size(18.dp)
                )
            }
        }
    }
}

@Composable
private fun ChatTargetChip(
    label: String,
    online: Boolean,
    selected: Boolean,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(18.dp))
            .background(if (selected) Color(0xFF1E3A5F) else BgCard)
            .border(1.dp, if (selected) AccentBlue else BorderCol, RoundedCornerShape(18.dp))
            .clickable { onClick() }
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (online) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(AccentEmerald)
            )
            Spacer(Modifier.width(5.dp))
        }
        Text(
            label,
            color = if (selected) TextPrimary else TextSecondary,
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1
        )
    }
}

@Composable
private fun CompactSendTile(
    icon: ImageVector,
    label: String,
    tint: Color,
    bg: Color,
    border: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(12.dp))
            .clickable { onClick() }
            .padding(vertical = 10.dp, horizontal = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(19.dp))
        Text(label, color = tint, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
private fun IpChip(label: String, value: String, accent: Color) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(BgCard)
            .border(1.dp, accent.copy(alpha = 0.35f), RoundedCornerShape(8.dp))
            .padding(horizontal = 9.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            label,
            color = accent,
            fontSize = 10.sp,
            fontWeight = FontWeight.Bold
        )
        Spacer(Modifier.width(6.dp))
        Text(
            value,
            color = TextPrimary,
            fontSize = 11.sp
        )
    }
}

@Composable
private fun darkFieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = TextPrimary,
    unfocusedTextColor = TextPrimary,
    focusedBorderColor = AccentBlue,
    unfocusedBorderColor = BorderCol,
    focusedContainerColor = BgInput,
    unfocusedContainerColor = BgInput,
    focusedLabelColor = AccentBlue,
    unfocusedLabelColor = TextSecondary
)

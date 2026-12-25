package com.rocaman.rocabuzon.ui

import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rocaman.rocabuzon.R
import com.rocaman.rocabuzon.data.*

private val BgMain = Color(0xFF0D1117)
private val BgSidebar = Color(0xFF131922)
private val BgCard = Color(0xFF19212E)
private val BgInput = Color(0xFF0F151E)
private val BorderCol = Color(0xFF273245)
private val TextPrimary = Color(0xFFE6EDF3)
private val TextSecondary = Color(0xFF9AA6B8)
private val TextMuted = Color(0xFF64748B)
private val AccentBlue = Color(0xFF3B82F6)
private val AccentEmerald = Color(0xFF10B981)
private val AccentAmber = Color(0xFFF59E0B)
private val AccentRose = Color(0xFFF43F5E)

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
    onDismissPending: () -> Unit,
    onConfirmSend: (PendingPayload, String?) -> Unit,
    onPickFiles: () -> Unit,
    onPickFolder: () -> Unit,
    onStageText: (String) -> Unit,
    onPasteClipboard: () -> Unit,
    onSync: () -> Unit,
    onSaveContact: (Contact) -> String?,
    onDeleteContact: (String) -> Unit,
    onAddDiscovered: (DiscoveredPeer) -> Unit,
    onOpenItem: (QueueItem) -> Unit,
    onRetryItem: (String) -> Unit,
    onDeleteItem: (String) -> Unit,
    onUpdateConfig: (String, String, Boolean) -> Unit
) {
    var currentTab by remember { mutableIntStateOf(0) } // 0 = Buzón, 1 = Equipos
    var selectedContactId by remember { mutableStateOf<String?>(null) }
    var statusFilter by remember { mutableStateOf(StatusFilter.All) }

    var showMsgDialog by remember { mutableStateOf(false) }
    var showContactDialog by remember { mutableStateOf(false) }
    var editingContact by remember { mutableStateOf<Contact?>(null) }
    var showSettingsDialog by remember { mutableStateOf(false) }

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
                                    if (snapshot.tailscaleIp != null) "P2P Wi-Fi + VPN" else "P2P red local",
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
                        icon = { Icon(Icons.Default.Devices, contentDescription = "Equipos") },
                        label = { Text("Equipos (${snapshot.contacts.size})", fontWeight = if (currentTab == 1) FontWeight.SemiBold else FontWeight.Normal) },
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
                // Action grid (estilo LocalSend: Archivo / Carpeta / Texto / Pegar)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SendActionTile(
                            icon = Icons.Default.InsertDriveFile,
                            label = "Archivo",
                            accent = AccentBlue,
                            highlighted = true,
                            modifier = Modifier.weight(1f),
                            onClick = onPickFiles
                        )
                        SendActionTile(
                            icon = Icons.Default.Folder,
                            label = "Carpeta",
                            accent = AccentAmber,
                            highlighted = false,
                            modifier = Modifier.weight(1f),
                            onClick = onPickFolder
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SendActionTile(
                            icon = Icons.Default.TextFields,
                            label = "Texto",
                            accent = AccentEmerald,
                            highlighted = false,
                            modifier = Modifier.weight(1f),
                            onClick = { showMsgDialog = true }
                        )
                        SendActionTile(
                            icon = Icons.Default.ContentPaste,
                            label = "Pegar",
                            accent = Color(0xFFA78BFA),
                            highlighted = false,
                            modifier = Modifier.weight(1f),
                            onClick = onPasteClipboard
                        )
                    }
                }

                // Active target chip
                if (selectedContact != null) {
                    Row(
                        modifier = Modifier
                            .padding(horizontal = 16.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0xFF1E2B42))
                            .border(1.dp, AccentBlue, RoundedCornerShape(8.dp))
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            "Destino: ${iconGlyph(selectedContact.icon)} ${selectedContact.name}",
                            color = TextPrimary,
                            fontSize = 12.sp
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

                // Filter chips
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    StatusFilter.entries.forEach { f ->
                        val active = statusFilter == f
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(20.dp))
                                .background(if (active) Color(0xFF1E3A5F) else BgCard)
                                .border(1.dp, if (active) AccentBlue else BorderCol, RoundedCornerShape(20.dp))
                                .clickable { statusFilter = f }
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text(
                                f.label,
                                color = if (active) TextPrimary else TextSecondary,
                                fontSize = 12.sp,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal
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
                                            .clickable { currentTab = 1 }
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
                                onRetry = { onRetryItem(item.id) },
                                onDelete = { onDeleteItem(item.id) }
                            )
                        }
                    }
                }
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
            discovered = snapshot.discovered,
            onDismiss = onDismissPending,
            onPick = { targetId -> onConfirmSend(pendingPayload, targetId) }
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

    if (showSettingsDialog) {
        var name by remember { mutableStateOf(snapshot.config.deviceName) }
        var icon by remember { mutableStateOf(snapshot.config.icon) }
        var autoSync by remember { mutableStateOf(snapshot.config.autoSync) }

        AlertDialog(
            onDismissRequest = { showSettingsDialog = false },
            containerColor = BgSidebar,
            title = { Text("Ajustes de este móvil", color = TextPrimary) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = name,
                        onValueChange = { name = it },
                        label = { Text("Nombre visible") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        colors = darkFieldColors()
                    )
                    IconPicker(selected = icon, onSelect = { icon = it })
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.clickable { autoSync = !autoSync }
                    ) {
                        Checkbox(checked = autoSync, onCheckedChange = { autoSync = it })
                        Text("Sincronizar automáticamente", color = TextPrimary, fontSize = 13.sp)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        onUpdateConfig(name, icon, autoSync)
                        showSettingsDialog = false
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentBlue)
                ) { Text("Guardar") }
            },
            dismissButton = {
                TextButton(onClick = { showSettingsDialog = false }) { Text("Cancelar", color = TextSecondary) }
            }
        )
    }
}

@Composable
private fun ItemCard(
    item: QueueItem,
    onOpen: () -> Unit,
    onRetry: () -> Unit,
    onDelete: () -> Unit
) {
    val badgeColor = when (item.status) {
        ItemStatus.Delivered, ItemStatus.Received -> AccentEmerald
        ItemStatus.Pending, ItemStatus.Transferring -> AccentAmber
        ItemStatus.Failed -> AccentRose
    }
    val emoji = when (item.direction to item.kind) {
        ItemDirection.Outgoing to ItemKind.File -> "📤"
        ItemDirection.Outgoing to ItemKind.Message -> "✉️"
        ItemDirection.Incoming to ItemKind.File -> "📥"
        else -> "💬"
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(BgCard)
            .border(1.dp, BorderCol, RoundedCornerShape(12.dp))
            .padding(12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(emoji, fontSize = 22.sp)
            Spacer(Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    item.title,
                    color = TextPrimary,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    "${item.peerName} · ${formatBytes(item.sizeBytes)} · ${formatRelativeTime(item.updatedAt)}",
                    color = TextMuted,
                    fontSize = 11.sp
                )
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .background(badgeColor.copy(alpha = 0.16f))
                    .padding(horizontal = 8.dp, vertical = 3.dp)
            ) {
                Text(item.status.label, color = badgeColor, fontSize = 11.sp, fontWeight = FontWeight.Medium)
            }
        }
        if (item.kind == ItemKind.Message && !item.messageText.isNullOrBlank()) {
            Spacer(Modifier.height(6.dp))
            Text(
                item.messageText,
                color = TextSecondary,
                fontSize = 13.sp,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis
            )
        }
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End
        ) {
            if (item.kind == ItemKind.File && item.filePath != null) {
                TextButton(onClick = onOpen, contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)) {
                    Text("Abrir", color = AccentBlue, fontSize = 12.sp)
                }
            }
            if (item.status == ItemStatus.Failed) {
                TextButton(onClick = onRetry, contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)) {
                    Text("Reintentar", color = AccentAmber, fontSize = 12.sp)
                }
            }
            TextButton(onClick = onDelete, contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)) {
                Text("Borrar", color = AccentRose, fontSize = 12.sp)
            }
        }
    }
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
            Text(iconGlyph(contact.icon), fontSize = 18.sp)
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
            val addr = buildString {
                if (contact.ip.isNotBlank()) append(contact.ip)
                val ts = contact.normalizedTailscaleIp()
                if (ts != null) {
                    if (isNotEmpty()) append(" · ")
                    append("VPN $ts")
                }
                append(":${contact.port}")
            }
            Text(addr, color = TextMuted, fontSize = 11.sp)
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
    discovered: Map<String, DiscoveredPeer>,
    onDismiss: () -> Unit,
    onPick: (String?) -> Unit
) {
    val summary = when (payload) {
        is PendingPayload.Files -> if (payload.uris.size == 1) "1 archivo seleccionado" else "${payload.uris.size} archivos seleccionados"
        is PendingPayload.Folder -> "Carpeta comprimida (.zip)"
        is PendingPayload.Text -> payload.text.lineSequence().firstOrNull()?.take(48).orEmpty()
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = BgSidebar,
        title = { Text("¿A quién se lo envías?", color = TextPrimary, fontSize = 18.sp, fontWeight = FontWeight.Bold) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    summary,
                    color = AccentBlue,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Spacer(Modifier.height(2.dp))
                // Cualquier equipo (broadcast)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(BgCard)
                        .border(1.dp, BorderCol, RoundedCornerShape(10.dp))
                        .clickable { onPick(null) }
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
                            .clickable { onPick(contact.id) }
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
                    Text(iconGlyph(key), fontSize = 18.sp)
                }
            }
        }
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

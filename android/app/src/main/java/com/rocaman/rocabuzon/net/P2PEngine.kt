package com.rocaman.rocabuzon.net

import android.content.Context
import android.net.Uri
import android.net.wifi.WifiManager
import com.rocaman.rocabuzon.data.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.*
import java.net.*
import java.security.MessageDigest
import java.util.UUID

class P2PEngine(context: Context) {
    private val appContext = context.applicationContext
    private val store = LocalStore(appContext)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Any()

    private var config: AppConfig = store.loadConfig()
    private val contacts = store.loadContacts().toMutableList()
    private val groups = store.loadGroups().toMutableList()
    private val items = store.loadQueue().toMutableList()
    private val discovered = mutableMapOf<String, DiscoveredPeer>()
    private var lastEvent: String = "Buzón P2P listo"
    private var syncInProgress = false
    private var multicastLock: WifiManager.MulticastLock? = null

    private var localIp: String = "0.0.0.0"
    private var tailscaleIp: String? = null

    private val _state = MutableStateFlow(buildSnapshot())
    val state: StateFlow<AppSnapshot> = _state.asStateFlow()

    var onItemReceivedListener: ((QueueItem) -> Unit)? = null

    private var started = false
    private var serverSocket: ServerSocket? = null
    private var udpSocket: DatagramSocket? = null

    fun start() {
        if (started) return
        started = true
        pruneExpiredHistory()
        refreshAddresses()
        lastEvent = tailscaleIp?.let { "Buzón P2P listo (Wi-Fi + VPN $it)" }
            ?: "Buzón P2P listo en red local"
        emit()

        runCatching {
            val wm = appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            multicastLock = wm?.createMulticastLock("RocaBuzonUDP")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        }

        scope.launch { runTcpServer() }
        scope.launch { runUdpBeaconSender() }
        scope.launch { runUdpBeaconListener() }
        scope.launch { runPeriodicSync() }
    }

    fun stop() {
        started = false
        runCatching { serverSocket?.close() }
        runCatching { udpSocket?.close() }
        runCatching { multicastLock?.release() }
        scope.cancel()
    }

    fun syncNow() {
        scope.launch {
            refreshAddresses()
            emit()
            syncAllPeers()
        }
    }

    fun enqueueFile(uri: Uri, targetContactId: String?, groupId: String? = null) {
        scope.launch {
            runCatching {
                val (file, displayName, hashAndSize) = store.copyUriToOutbox(uri)
                val (hash, size) = hashAndSize
                val now = nowUnix()
                val target = resolveTargetOrGroup(targetContactId, groupId)
                val item = QueueItem(
                    id = UUID.randomUUID().toString(),
                    direction = ItemDirection.Outgoing,
                    kind = ItemKind.File,
                    title = displayName,
                    filePath = file.absolutePath,
                    fileName = displayName,
                    sizeBytes = size,
                    sha256 = hash,
                    peerId = target.peerId,
                    peerName = target.peerName,
                    peerIp = target.peerIp,
                    groupId = target.groupId,
                    targetContactIds = target.targetContactIds,
                    status = ItemStatus.Pending,
                    createdAt = now,
                    updatedAt = now
                )
                synchronized(lock) {
                    items.add(0, item)
                    store.saveQueue(items)
                    lastEvent = "En cola para ${target.peerName}: $displayName"
                }
                emit()
                notifyAllPeers()
                syncAllPeers()
            }.onFailure { err ->
                synchronized(lock) {
                    lastEvent = "Error añadiendo archivo: ${err.message}"
                }
                emit()
            }
        }
    }

    fun enqueueFolder(treeUri: Uri, targetContactId: String?, groupId: String? = null) {
        scope.launch {
            synchronized(lock) { lastEvent = "Comprimiendo carpeta..." }
            emit()
            runCatching {
                val (file, zipName, hashAndSize) = store.zipTreeToOutbox(treeUri)
                val (hash, size) = hashAndSize
                val now = nowUnix()
                val target = resolveTargetOrGroup(targetContactId, groupId)
                val item = QueueItem(
                    id = UUID.randomUUID().toString(),
                    direction = ItemDirection.Outgoing,
                    kind = ItemKind.File,
                    title = zipName,
                    filePath = file.absolutePath,
                    fileName = zipName,
                    sizeBytes = size,
                    sha256 = hash,
                    peerId = target.peerId,
                    peerName = target.peerName,
                    peerIp = target.peerIp,
                    groupId = target.groupId,
                    targetContactIds = target.targetContactIds,
                    status = ItemStatus.Pending,
                    createdAt = now,
                    updatedAt = now
                )
                synchronized(lock) {
                    items.add(0, item)
                    store.saveQueue(items)
                    lastEvent = "Carpeta en cola para ${target.peerName}: $zipName"
                }
                emit()
                notifyAllPeers()
                syncAllPeers()
            }.onFailure { err ->
                synchronized(lock) {
                    lastEvent = "Error comprimiendo carpeta: ${err.message}"
                }
                emit()
            }
        }
    }

    fun enqueueMessage(text: String, targetContactId: String?, groupId: String? = null) {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return
        scope.launch {
            val bytes = trimmed.toByteArray(Charsets.UTF_8)
            val hash = LocalStore.sha256Bytes(bytes)
            val title = trimmed.lineSequence().firstOrNull()?.trim().orEmpty().let {
                if (it.length > 48) it.take(48) + "…" else it
            }
            val now = nowUnix()
            val target = resolveTargetOrGroup(targetContactId, groupId)
            val item = QueueItem(
                id = UUID.randomUUID().toString(),
                direction = ItemDirection.Outgoing,
                kind = ItemKind.Message,
                title = title,
                messageText = trimmed,
                sizeBytes = bytes.size.toLong(),
                sha256 = hash,
                peerId = target.peerId,
                peerName = target.peerName,
                peerIp = target.peerIp,
                groupId = target.groupId,
                targetContactIds = target.targetContactIds,
                status = ItemStatus.Pending,
                createdAt = now,
                updatedAt = now
            )
            synchronized(lock) {
                items.add(0, item)
                store.saveQueue(items)
                lastEvent = "Mensaje en cola para ${target.peerName}"
            }
            emit()
            notifyAllPeers()
            syncAllPeers()
        }
    }

    fun saveContact(contact: Contact): String? {
        var cleanIp = contact.ip.trim()
        var cleanTs = contact.tailscaleIp?.trim()?.takeIf { it.isNotEmpty() }
        if (cleanIp.isNotEmpty() && isTailscaleIp(cleanIp) && cleanTs == null) {
            cleanTs = cleanIp
            cleanIp = ""
        }
        val cleanName = contact.name.trim()
        if (cleanName.isEmpty() || (cleanIp.isEmpty() && cleanTs == null)) {
            return "El nombre y al menos una IP (Wi-Fi o VPN) son obligatorios"
        }

        val updated = contact.copy(name = cleanName, ip = cleanIp, tailscaleIp = cleanTs)
        synchronized(lock) {
            val idx = contacts.indexOfFirst { it.id == updated.id }
            val match = discovered.values.firstOrNull { p ->
                (cleanIp.isNotEmpty() && p.ip == cleanIp) ||
                    (cleanTs != null && (p.tailscaleIp == cleanTs || p.ip == cleanTs))
            }
            val merged = updated.copy(
                deviceId = updated.deviceId ?: match?.deviceId,
                tailscaleIp = updated.tailscaleIp ?: match?.tailscaleIp,
                lastSeen = if (updated.lastSeen == 0L) match?.lastSeen ?: 0L else updated.lastSeen
            )
            if (idx >= 0) contacts[idx] = merged else contacts.add(merged)
            store.saveContacts(contacts)
            lastEvent = "Equipo guardado: ${merged.name}"
        }
        emit()
        scope.launch {
            for ((ip, port) in updated.endpoints()) {
                runCatching { syncWithPeer(ip, port) }
            }
        }
        return null
    }

    fun deleteContact(id: String) {
        synchronized(lock) {
            contacts.removeAll { it.id == id }
            for (i in groups.indices) {
                val g = groups[i]
                if (g.memberIds.contains(id)) {
                    groups[i] = g.copy(memberIds = g.memberIds.filter { it != id })
                }
            }
            store.saveContacts(contacts)
            store.saveGroups(groups)
            lastEvent = "Equipo eliminado"
        }
        emit()
    }

    fun saveGroup(group: DeviceGroup): String? {
        val cleanName = group.name.trim()
        if (cleanName.isEmpty()) return "El nombre del grupo es obligatorio"
        if (group.memberIds.isEmpty()) return "Selecciona al menos un equipo"
        synchronized(lock) {
            val clean = group.copy(name = cleanName)
            val idx = groups.indexOfFirst { it.id == clean.id }
            if (idx >= 0) groups[idx] = clean else groups.add(clean)
            store.saveGroups(groups)
            lastEvent = "Grupo guardado: ${clean.name} (${clean.memberIds.size} equipos)"
        }
        emit()
        return null
    }

    fun deleteGroup(id: String) {
        synchronized(lock) {
            groups.removeAll { it.id == id }
            store.saveGroups(groups)
            lastEvent = "Grupo eliminado"
        }
        emit()
    }

    fun addDiscoveredAsContact(peer: DiscoveredPeer) {
        val isTs = isTailscaleIp(peer.ip)
        saveContact(
            Contact(
                name = peer.deviceName,
                ip = if (isTs) "" else peer.ip,
                tailscaleIp = peer.tailscaleIp ?: if (isTs) peer.ip else null,
                port = peer.tcpPort,
                icon = peer.icon,
                deviceId = peer.deviceId,
                notes = "Detectado en red",
                lastSeen = peer.lastSeen
            )
        )
    }

    fun deleteItem(id: String) {
        synchronized(lock) {
            items.removeAll { it.id == id }
            store.saveQueue(items)
        }
        emit()
    }

    fun clearHistory(): Int {
        val removed = synchronized(lock) {
            val before = items.size
            items.removeAll { it.status == ItemStatus.Delivered || it.status == ItemStatus.Received }
            val count = before - items.size
            store.saveQueue(items)
            lastEvent = if (count > 0) {
                "Historial limpiado ($count elemento/s)"
            } else {
                "No hay elementos completados para limpiar"
            }
            count
        }
        emit()
        return removed
    }

    fun retryItem(id: String) {
        synchronized(lock) {
            val idx = items.indexOfFirst { it.id == id }
            if (idx >= 0) {
                items[idx] = items[idx].copy(status = ItemStatus.Pending, error = null, updatedAt = nowUnix())
                store.saveQueue(items)
            }
        }
        emit()
        notifyAllPeers()
        syncNow()
    }

    fun updateConfig(cfg: AppConfig) {
        val cleanName = cfg.deviceName.trim()
        synchronized(lock) {
            config = cfg.copy(
                deviceName = if (cleanName.isNotEmpty()) cleanName else config.deviceName,
                vlanName = cfg.vlanName.trim(),
                networkPin = cfg.networkPin.trim(),
                downloadSubfolder = cfg.downloadSubfolder.trim().ifEmpty { "RocaBuzon" },
                tcpPort = cfg.tcpPort.coerceIn(1024, 65535),
                udpPort = cfg.udpPort.coerceIn(1024, 65535),
                refreshIntervalSecs = cfg.refreshIntervalSecs.coerceIn(1, 60)
            )
            discovered.clear()
            store.saveConfig(config)
            lastEvent = if (config.hasSecurity()) {
                "Ajustes guardados · Red protegida (E2EE)"
            } else {
                "Ajustes guardados: ${config.deviceName}"
            }
        }
        emit()
        syncNow()
    }

    private data class ResolvedTarget(
        val peerId: String?,
        val peerName: String,
        val peerIp: String?,
        val groupId: String?,
        val targetContactIds: List<String>
    )

    private fun resolveTargetOrGroup(targetId: String?, groupId: String?): ResolvedTarget {
        synchronized(lock) {
            if (groupId != null) {
                val grp = groups.firstOrNull { it.id == groupId }
                if (grp != null) {
                    val valid = grp.memberIds.filter { mid -> contacts.any { it.id == mid } }
                    return ResolvedTarget(null, "Grupo: ${grp.name}", null, grp.id, valid)
                }
            }
            if (targetId != null) {
                val c = contacts.firstOrNull { it.id == targetId }
                if (c != null) {
                    val primary = c.primaryIp().takeIf { it.isNotEmpty() }
                    return ResolvedTarget(c.id, c.name, primary, null, emptyList())
                }
            }
        }
        return ResolvedTarget(null, "Cualquier equipo", null, null, emptyList())
    }

    private fun refreshAddresses() {
        var foundLan: String? = null
        var foundTs: String? = null
        runCatching {
            val interfaces = NetworkInterface.getNetworkInterfaces() ?: return@runCatching
            for (iface in interfaces) {
                if (!iface.isUp || iface.isLoopback) continue
                for (addr in iface.inetAddresses) {
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        val ip = addr.hostAddress ?: continue
                        if (isTailscaleIp(ip)) {
                            foundTs = ip
                        } else if (foundLan == null && !ip.startsWith("169.254.")) {
                            foundLan = ip
                        }
                    }
                }
            }
        }
        synchronized(lock) {
            localIp = foundLan ?: "0.0.0.0"
            tailscaleIp = foundTs
        }
    }

    private suspend fun runTcpServer() {
        val port = synchronized(lock) { config.tcpPort }
        runCatching {
            val server = ServerSocket().apply {
                reuseAddress = true
                bind(InetSocketAddress("0.0.0.0", port))
            }
            serverSocket = server
            while (started && !server.isClosed) {
                val client = server.accept()
                scope.launch { runCatching { handleClient(client) } }
            }
        }.onFailure { err ->
            synchronized(lock) { lastEvent = "Error servidor TCP: ${err.message}" }
            emit()
        }
    }

    private fun handleClient(socket: Socket) {
        socket.use { sock ->
            sock.soTimeout = 15_000
            val remoteIp = sock.inetAddress?.hostAddress ?: ""
            val reader = BufferedReader(InputStreamReader(sock.getInputStream(), Charsets.UTF_8))
            val out = BufferedOutputStream(sock.getOutputStream())

            while (started) {
                val line = reader.readLine() ?: break
                val req = runCatching { JSONObject(line) }.getOrNull() ?: continue
                when (req.optString("type")) {
                    "notify" -> {
                        val remoteAuth = req.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                        val peerId = req.optString("device_id")
                        val peerName = req.optString("device_name")
                        val peerIcon = req.optString("icon", "pc")
                        val peerPort = req.optInt("tcp_port", DEFAULT_TCP_PORT)
                        val peerTs = req.optString("tailscale_ip").takeIf { isTailscaleIp(it) }
                            ?: if (isTailscaleIp(remoteIp)) remoteIp else null
                        val authOk = synchronized(lock) {
                            val ok = config.matchesAuthHash(remoteAuth)
                            if (ok && peerId.isNotEmpty() && peerId != config.deviceId) {
                                val now = nowUnix()
                                discovered[peerId] = DiscoveredPeer(peerId, peerName, peerIcon, remoteIp, peerTs, peerPort, now)
                                updateContactPresence(peerId, remoteIp, peerTs, now)
                            }
                            ok
                        }
                        if (!authOk) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "PIN o subred (VLAN) incorrectos")
                            })
                            continue
                        }
                        sendJson(out, JSONObject().apply { put("type", "notify_ok") })
                        if (remoteIp.isNotBlank()) {
                            scope.launch { runCatching { syncWithPeer(remoteIp, peerPort) } }
                        }
                    }
                    "hello" -> {
                        val remoteAuth = req.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                        val peerId = req.optString("device_id")
                        val peerName = req.optString("device_name")
                        val peerIcon = req.optString("icon", "pc")
                        val peerPort = req.optInt("tcp_port", DEFAULT_TCP_PORT)
                        val peerTs = req.optString("tailscale_ip").takeIf { isTailscaleIp(it) }
                            ?: if (isTailscaleIp(remoteIp)) remoteIp else null
                        val (cfg, myTs, authOk) = synchronized(lock) {
                            val ok = config.matchesAuthHash(remoteAuth)
                            if (ok && peerId.isNotEmpty() && peerId != config.deviceId) {
                                val now = nowUnix()
                                discovered[peerId] = DiscoveredPeer(peerId, peerName, peerIcon, remoteIp, peerTs, peerPort, now)
                                updateContactPresence(peerId, remoteIp, peerTs, now)
                            }
                            Triple(config, tailscaleIp, ok)
                        }
                        if (!authOk) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "PIN o subred (VLAN) incorrectos")
                            })
                            continue
                        }
                        emit()
                        sendJson(out, JSONObject().apply {
                            put("type", "hello_ack")
                            put("version", PROTOCOL_VERSION)
                            put("device_id", cfg.deviceId)
                            put("device_name", cfg.deviceName)
                            put("icon", cfg.icon)
                            put("tcp_port", cfg.tcpPort)
                            put("tailscale_ip", myTs ?: JSONObject.NULL)
                            put("auth_hash", cfg.authHash() ?: JSONObject.NULL)
                        })
                    }
                    "list_pending" -> {
                        val remoteAuth = req.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                        val authOk = synchronized(lock) { config.matchesAuthHash(remoteAuth) }
                        if (!authOk) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "PIN o subred (VLAN) incorrectos")
                            })
                            continue
                        }
                        val forDeviceId = req.optString("for_device_id")
                        val forIp = req.optString("for_ip")
                        val ips = mutableListOf<String>()
                        val arr = req.optJSONArray("for_ips")
                        if (arr != null) {
                            for (i in 0 until arr.length()) {
                                val v = arr.optString(i)
                                if (v.isNotBlank() && !ips.contains(v)) ips.add(v)
                            }
                        }
                        if (forIp.isNotBlank() && !ips.contains(forIp)) ips.add(forIp)
                        if (remoteIp.isNotBlank() && !ips.contains(remoteIp)) ips.add(remoteIp)

                        val offers = JSONArray()
                        synchronized(lock) {
                            for (item in items) {
                                if (item.direction != ItemDirection.Outgoing || item.status != ItemStatus.Pending) continue
                                if (matchesRecipient(item, forDeviceId, ips)) {
                                    offers.put(itemToOfferJson(item, config))
                                }
                            }
                        }
                        sendJson(out, JSONObject().apply {
                            put("type", "pending_list")
                            put("items", offers)
                        })
                    }
                    "download" -> {
                        val remoteAuth = req.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                        val authOk = synchronized(lock) { config.matchesAuthHash(remoteAuth) }
                        if (!authOk) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "PIN o subred (VLAN) incorrectos")
                            })
                            continue
                        }
                        val itemId = req.optString("item_id")
                        val found = synchronized(lock) {
                            items.firstOrNull { it.id == itemId && it.direction == ItemDirection.Outgoing }?.let { it to config }
                        }
                        if (found == null) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "Elemento no encontrado")
                            })
                            continue
                        }
                        val (item, cfg) = found
                        sendJson(out, JSONObject().apply {
                            put("type", "download_header")
                            put("item", itemToOfferJson(item, cfg))
                        })
                        if (item.kind == ItemKind.File && item.filePath != null) {
                            val file = File(item.filePath)
                            if (file.exists()) {
                                val e2eeKey = cfg.e2eeKey()
                                var offset = 0L
                                FileInputStream(file).use { input ->
                                    val buf = ByteArray(64 * 1024)
                                    while (true) {
                                        val read = input.read(buf)
                                        if (read <= 0) break
                                        if (e2eeKey != null) {
                                            xorStreamCipher(buf, read, e2eeKey, item.id, offset)
                                        }
                                        out.write(buf, 0, read)
                                        offset += read
                                    }
                                    out.flush()
                                }
                            }
                        }
                    }
                    "ack" -> {
                        val remoteAuth = req.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                        val authOk = synchronized(lock) { config.matchesAuthHash(remoteAuth) }
                        if (!authOk) {
                            sendJson(out, JSONObject().apply {
                                put("type", "error")
                                put("message", "PIN o subred (VLAN) incorrectos")
                            })
                            continue
                        }
                        val itemId = req.optString("item_id")
                        val receiverId = req.optString("receiver_device_id")
                        val receiverName = req.optString("receiver_name", "Equipo")
                        synchronized(lock) {
                            val idx = items.indexOfFirst { it.id == itemId }
                            if (idx >= 0) {
                                val existing = items[idx]
                                val contactId = contacts.firstOrNull {
                                    it.deviceId == receiverId || it.matchesIp(remoteIp)
                                }?.id ?: receiverId
                                val newDeliveredIds = existing.deliveredToIds.toMutableList()
                                val newDeliveredNames = existing.deliveredToNames.toMutableList()
                                if (!newDeliveredIds.contains(contactId)) newDeliveredIds.add(contactId)
                                if (!newDeliveredNames.contains(receiverName)) newDeliveredNames.add(receiverName)

                                val updated = if (existing.targetContactIds.isNotEmpty()) {
                                    val done = existing.targetContactIds.count { newDeliveredIds.contains(it) }
                                    val total = existing.targetContactIds.size
                                    lastEvent = "Entregado a $receiverName ($done/$total): ${existing.title}"
                                    existing.copy(
                                        deliveredToIds = newDeliveredIds,
                                        deliveredToNames = newDeliveredNames,
                                        status = if (done >= total) ItemStatus.Delivered else ItemStatus.Pending,
                                        updatedAt = nowUnix(),
                                        error = null
                                    )
                                } else {
                                    lastEvent = "Entregado a $receiverName: ${existing.title}"
                                    existing.copy(
                                        deliveredToNames = newDeliveredNames,
                                        status = ItemStatus.Delivered,
                                        updatedAt = nowUnix(),
                                        error = null
                                    )
                                }
                                items[idx] = updated
                                store.saveQueue(items)
                                updateContactPresence(receiverId, remoteIp, null, nowUnix())
                            }
                        }
                        emit()
                        sendJson(out, JSONObject().apply {
                            put("type", "ack_ok")
                            put("item_id", itemId)
                        })
                    }
                }
            }
        }
    }

    private suspend fun runUdpBeaconSender() {
        val udpPort = synchronized(lock) { config.udpPort }
        runCatching {
            val sock = DatagramSocket()
            sock.broadcast = true
            val target = InetAddress.getByName("255.255.255.255")
            while (started) {
                val (cfg, tsIp, hasPending) = synchronized(lock) {
                    val pending = items.any { it.direction == ItemDirection.Outgoing && it.status == ItemStatus.Pending }
                    Triple(config, tailscaleIp, pending)
                }
                val payload = JSONObject().apply {
                    put("version", PROTOCOL_VERSION)
                    put("app", "RocaBuzon")
                    put("device_id", cfg.deviceId)
                    put("device_name", cfg.deviceName)
                    put("icon", cfg.icon)
                    put("tcp_port", cfg.tcpPort)
                    put("tailscale_ip", tsIp ?: JSONObject.NULL)
                    put("auth_hash", cfg.authHash() ?: JSONObject.NULL)
                }.toString().toByteArray(Charsets.UTF_8)
                runCatching {
                    sock.send(DatagramPacket(payload, payload.size, target, udpPort))
                }
                delay(if (hasPending) 6_000L else 20_000L)
            }
            sock.close()
        }
    }

    private suspend fun runUdpBeaconListener() {
        val udpPort = synchronized(lock) { config.udpPort }
        runCatching {
            val sock = DatagramSocket(null).apply {
                reuseAddress = true
                bind(InetSocketAddress("0.0.0.0", udpPort))
            }
            udpSocket = sock
            val buf = ByteArray(2048)
            while (started && !sock.isClosed) {
                val packet = DatagramPacket(buf, buf.size)
                sock.receive(packet)
                val text = String(packet.data, 0, packet.length, Charsets.UTF_8)
                val j = runCatching { JSONObject(text) }.getOrNull() ?: continue
                if (j.optString("app") != "RocaBuzon") continue
                val peerId = j.optString("device_id")
                val ip = packet.address?.hostAddress ?: continue
                val tsIp = j.optString("tailscale_ip").takeIf { isTailscaleIp(it) }
                    ?: if (isTailscaleIp(ip)) ip else null
                val peerName = j.optString("device_name", "Equipo")
                val peerIcon = j.optString("icon", "pc")
                val peerPort = j.optInt("tcp_port", DEFAULT_TCP_PORT)

                val remoteAuth = j.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                val (isNew, autoSync) = synchronized(lock) {
                    if (peerId.isEmpty() || peerId == config.deviceId) return@synchronized false to false
                    if (!config.matchesAuthHash(remoteAuth)) return@synchronized false to false
                    val newPeer = !discovered.containsKey(peerId)
                    val now = nowUnix()
                    discovered[peerId] = DiscoveredPeer(peerId, peerName, peerIcon, ip, tsIp, peerPort, now)
                    updateContactPresence(peerId, ip, tsIp, now)
                    if (newPeer) lastEvent = "Equipo detectado: $peerName ($ip)"
                    newPeer to config.autoSync
                }
                emit()
                if (isNew && autoSync) {
                    scope.launch { runCatching { syncWithPeer(ip, peerPort) } }
                }
            }
        }
    }

    private suspend fun runPeriodicSync() {
        var tickCount = 0
        // First immediate sync right after startup so pending items arrive without waiting
        delay(500L)
        if (started && synchronized(lock) { config.autoSync }) {
            syncAllPeers()
        }
        while (started) {
            val intervalMs = synchronized(lock) { (config.refreshIntervalSecs.coerceIn(1, 60)) * 1000L }
            delay(intervalMs)
            tickCount++
            if (tickCount % 30 == 0) refreshAddresses()
            if (tickCount % 300 == 0) pruneExpiredHistory()
            val auto = synchronized(lock) { config.autoSync }
            if (auto) syncAllPeers()
        }
    }

    private fun pruneExpiredHistory() {
        val retentionHours = synchronized(lock) { config.historyRetentionHours }
        if (retentionHours <= 0) return
        val maxAge = retentionHours * 3600L
        val now = nowUnix()
        val removed = synchronized(lock) {
            val before = items.size
            items.removeAll {
                (it.status == ItemStatus.Delivered || it.status == ItemStatus.Received) &&
                    (now - it.updatedAt) >= maxAge
            }
            val diff = before - items.size
            if (diff > 0) store.saveQueue(items)
            diff
        }
        if (removed > 0) emit()
    }

    private suspend fun syncAllPeers() {
        val targets = synchronized(lock) {
            syncInProgress = true
            val myId = config.deviceId
            val map = linkedMapOf<String, Int>()
            for (c in contacts) {
                if (c.deviceId == myId) continue
                for ((ip, port) in c.endpoints()) map.putIfAbsent(ip, port)
            }
            for (p in discovered.values) {
                if (p.deviceId == myId) continue
                if (p.ip.isNotBlank()) map.putIfAbsent(p.ip, p.tcpPort)
                p.tailscaleIp?.takeIf { it.isNotBlank() }?.let { map.putIfAbsent(it, p.tcpPort) }
            }
            map.toList()
        }
        emit()

        var gotAny = 0
        for ((ip, port) in targets) {
            gotAny += runCatching { syncWithPeer(ip, port) }.getOrDefault(0)
        }
        synchronized(lock) {
            syncInProgress = false
            if (gotAny > 0) {
                lastEvent = "Recibidos $gotAny elemento(s) nuevo(s)"
            }
        }
        emit()
    }

    private fun syncWithPeer(ip: String, port: Int): Int {
        Socket().use { sock ->
            sock.connect(InetSocketAddress(ip, port), 1500)
            sock.soTimeout = 15_000
            val input = BufferedInputStream(sock.getInputStream())
            val out = BufferedOutputStream(sock.getOutputStream())

            val (cfg, myLan, myTs) = synchronized(lock) { Triple(config, localIp, tailscaleIp) }
            val myAuth = cfg.authHash()

            // 1. Hello
            sendJson(out, JSONObject().apply {
                put("type", "hello")
                put("version", PROTOCOL_VERSION)
                put("device_id", cfg.deviceId)
                put("device_name", cfg.deviceName)
                put("icon", cfg.icon)
                put("tcp_port", cfg.tcpPort)
                put("tailscale_ip", myTs ?: JSONObject.NULL)
                put("auth_hash", myAuth ?: JSONObject.NULL)
            })
            val helloAck = readJsonLine(input) ?: return 0
            if (helloAck.optString("type") == "error") return 0
            if (helloAck.optString("type") == "hello_ack") {
                val remoteAuth = helloAck.optString("auth_hash").takeIf { it.isNotBlank() && it != "null" }
                if (!cfg.matchesAuthHash(remoteAuth)) return 0
                val peerId = helloAck.optString("device_id")
                if (peerId == cfg.deviceId) return 0
                val peerName = helloAck.optString("device_name", "Equipo")
                val peerIcon = helloAck.optString("icon", "pc")
                val peerPort = helloAck.optInt("tcp_port", DEFAULT_TCP_PORT)
                val peerTs = helloAck.optString("tailscale_ip").takeIf { isTailscaleIp(it) }
                    ?: if (isTailscaleIp(ip)) ip else null
                synchronized(lock) {
                    val now = nowUnix()
                    discovered[peerId] = DiscoveredPeer(peerId, peerName, peerIcon, ip, peerTs, peerPort, now)
                    updateContactPresence(peerId, ip, peerTs, now)
                }
                emit()
            }

            // 2. ListPending
            val myIps = JSONArray()
            if (myLan.isNotBlank()) myIps.put(myLan)
            if (!myTs.isNullOrBlank() && myTs != myLan) myIps.put(myTs)
            sendJson(out, JSONObject().apply {
                put("type", "list_pending")
                put("for_device_id", cfg.deviceId)
                put("for_ip", myLan)
                put("for_ips", myIps)
                put("auth_hash", myAuth ?: JSONObject.NULL)
            })
            val listResp = readJsonLine(input) ?: return 0
            if (listResp.optString("type") != "pending_list") return 0
            val offers = listResp.optJSONArray("items") ?: return 0

            var received = 0
            for (i in 0 until offers.length()) {
                val offer = offers.getJSONObject(i)
                val offerId = offer.optString("id")
                val alreadyHave = synchronized(lock) {
                    items.any { it.id == offerId && it.direction == ItemDirection.Incoming }
                }
                if (alreadyHave) {
                    sendAck(out, input, offerId, cfg)
                    continue
                }

                // 3. Download
                sendJson(out, JSONObject().apply {
                    put("type", "download")
                    put("item_id", offerId)
                    put("auth_hash", myAuth ?: JSONObject.NULL)
                })
                val dlResp = readJsonLine(input) ?: break
                if (dlResp.optString("type") != "download_header") continue
                val header = dlResp.getJSONObject("item")
                val kind = ItemKind.from(header.optString("kind"))
                val title = header.optString("title", "Elemento")
                val sizeBytes = header.optLong("size_bytes", 0L)
                val expectedSha = header.optString("sha256").takeIf { it.isNotBlank() && it != "null" }
                val fileName = header.optString("file_name").takeIf { it.isNotBlank() && it != "null" }
                val relativePath = header.optString("relative_path").takeIf { it.isNotBlank() && it != "null" }
                val messageText = header.optString("message_text").takeIf { it.isNotBlank() && it != "null" }
                val senderId = header.optString("sender_device_id")
                val senderName = header.optString("sender_name", "Equipo")
                val createdAt = header.optLong("created_at", nowUnix())

                var savedPath: String? = null
                if (kind == ItemKind.File) {
                    val tmp = File(store.receivedDir, "${UUID.randomUUID()}.rbpart")
                    val md = MessageDigest.getInstance("SHA-256")
                    val e2eeKey = cfg.e2eeKey()
                    var offset = 0L
                    var remaining = sizeBytes
                    val buf = ByteArray(64 * 1024)
                    FileOutputStream(tmp).use { fileOut ->
                        while (remaining > 0) {
                            val toRead = minOf(remaining, buf.size.toLong()).toInt()
                            val n = input.read(buf, 0, toRead)
                            if (n <= 0) {
                                tmp.delete()
                                throw IOException("Conexión cortada descargando $title")
                            }
                            if (e2eeKey != null) {
                                xorStreamCipher(buf, n, e2eeKey, offerId, offset)
                            }
                            md.update(buf, 0, n)
                            fileOut.write(buf, 0, n)
                            offset += n
                            remaining -= n
                        }
                    }
                    val gotSha = LocalStore.bytesToHex(md.digest())
                    if (expectedSha != null && gotSha != expectedSha) {
                        tmp.delete()
                        continue
                    }
                    savedPath = store.saveReceivedToDownloads(tmp, fileName ?: title, relativePath).absolutePath
                }

                val receivedItem = synchronized(lock) {
                    val friendly = contacts.firstOrNull {
                        it.deviceId == senderId || it.matchesIp(ip)
                    }?.name ?: senderName
                    val entry = QueueItem(
                        id = offerId,
                        direction = ItemDirection.Incoming,
                        kind = kind,
                        title = title,
                        messageText = messageText,
                        filePath = savedPath,
                        fileName = fileName,
                        sizeBytes = sizeBytes,
                        sha256 = expectedSha,
                        peerId = senderId,
                        peerName = friendly,
                        peerIp = ip,
                        status = ItemStatus.Received,
                        createdAt = createdAt,
                        updatedAt = nowUnix()
                    )
                    items.add(0, entry)
                    store.saveQueue(items)
                    lastEvent = "Recibido de $friendly: $title"
                    entry
                }
                emit()
                if (cfg.notificationsEnabled) {
                    onItemReceivedListener?.invoke(receivedItem)
                }

                // 4. ACK
                sendAck(out, input, offerId, cfg)
                received++
            }
            return received
        }
    }

    private fun sendAck(out: OutputStream, input: InputStream, itemId: String, cfg: AppConfig) {
        sendJson(out, JSONObject().apply {
            put("type", "ack")
            put("item_id", itemId)
            put("receiver_device_id", cfg.deviceId)
            put("receiver_name", cfg.deviceName)
            put("auth_hash", cfg.authHash() ?: JSONObject.NULL)
        })
        readJsonLine(input)
    }

    private fun matchesRecipient(item: QueueItem, forDeviceId: String, forIps: List<String>): Boolean {
        if (item.targetContactIds.isNotEmpty()) {
            val matchedCid = item.targetContactIds.firstOrNull { cid ->
                if (cid == forDeviceId) true
                else contacts.firstOrNull { it.id == cid }?.let { c ->
                    c.deviceId == forDeviceId || forIps.any { c.matchesIp(it) }
                } == true
            } ?: return false
            return !item.deliveredToIds.contains(matchedCid) && !item.deliveredToIds.contains(forDeviceId)
        }
        val targetId = item.peerId ?: return true
        if (targetId == forDeviceId) return true
        if (item.peerIp != null && forIps.contains(item.peerIp)) return true
        val contact = contacts.firstOrNull { it.id == targetId } ?: return false
        return contact.deviceId == forDeviceId || forIps.any { contact.matchesIp(it) }
    }

    private fun updateContactPresence(deviceId: String, ip: String, announcedTs: String?, now: Long) {
        var changed = false
        val incomingIsTs = isTailscaleIp(ip)
        for (i in contacts.indices) {
            var c = contacts[i]
            if (c.deviceId == deviceId || c.matchesIp(ip)) {
                c = c.copy(lastSeen = now)
                if (c.deviceId == null) {
                    c = c.copy(deviceId = deviceId)
                    changed = true
                }
                if (incomingIsTs) {
                    if (c.tailscaleIp != ip) {
                        c = c.copy(tailscaleIp = ip)
                        changed = true
                    }
                } else if (c.deviceId == deviceId && c.ip != ip && ip.isNotEmpty()) {
                    c = c.copy(ip = ip)
                    changed = true
                }
                if (announcedTs != null && isTailscaleIp(announcedTs) && c.tailscaleIp != announcedTs) {
                    c = c.copy(tailscaleIp = announcedTs)
                    changed = true
                }
                contacts[i] = c
            }
        }
        if (changed) store.saveContacts(contacts)
    }

    private fun notifyAllPeers() {
        val (cfg, myTs, targets) = synchronized(lock) {
            val myId = config.deviceId
            val seen = linkedMapOf<String, Int>()
            for (c in contacts) {
                if (c.deviceId == myId) continue
                for ((ip, port) in c.endpoints()) {
                    seen[ip] = port
                }
            }
            for (p in discovered.values) {
                if (p.deviceId == myId) continue
                if (p.ip.isNotBlank()) seen.putIfAbsent(p.ip, p.tcpPort)
                if (!p.tailscaleIp.isNullOrBlank()) seen.putIfAbsent(p.tailscaleIp, p.tcpPort)
            }
            Triple(config, tailscaleIp, seen.entries.map { it.key to it.value })
        }
        val payload = JSONObject().apply {
            put("type", "notify")
            put("version", PROTOCOL_VERSION)
            put("device_id", cfg.deviceId)
            put("device_name", cfg.deviceName)
            put("icon", cfg.icon)
            put("tcp_port", cfg.tcpPort)
            put("tailscale_ip", myTs ?: JSONObject.NULL)
            put("auth_hash", cfg.authHash() ?: JSONObject.NULL)
        }
        for ((ip, port) in targets) {
            scope.launch {
                runCatching {
                    Socket().use { sock ->
                        sock.connect(InetSocketAddress(ip, port), 900)
                        sock.soTimeout = 900
                        sendJson(sock.getOutputStream(), payload)
                    }
                }
            }
        }
    }

    private fun itemToOfferJson(item: QueueItem, cfg: AppConfig): JSONObject = JSONObject().apply {
        put("id", item.id)
        put("kind", item.kind.wire)
        put("title", item.title)
        put("message_text", item.messageText ?: JSONObject.NULL)
        put("file_name", item.fileName ?: JSONObject.NULL)
        put("size_bytes", item.sizeBytes)
        put("sha256", item.sha256 ?: JSONObject.NULL)
        put("sender_device_id", cfg.deviceId)
        put("sender_name", cfg.deviceName)
        put("created_at", item.createdAt)
    }

    private fun sendJson(out: OutputStream, obj: JSONObject) {
        val bytes = (obj.toString() + "\n").toByteArray(Charsets.UTF_8)
        out.write(bytes)
        out.flush()
    }

    private fun readJsonLine(input: InputStream): JSONObject? {
        val baos = ByteArrayOutputStream()
        while (true) {
            val b = input.read()
            if (b == -1) return if (baos.size() == 0) null else runCatching { JSONObject(baos.toString("UTF-8")) }.getOrNull()
            if (b == '\n'.code) break
            if (b != '\r'.code) baos.write(b)
        }
        return runCatching { JSONObject(baos.toString("UTF-8")) }.getOrNull()
    }

    private fun buildSnapshot(): AppSnapshot = synchronized(lock) {
        AppSnapshot(
            config = config,
            contacts = contacts.toList(),
            groups = groups.toList(),
            items = items.toList(),
            discovered = discovered.toMap(),
            localIp = localIp,
            tailscaleIp = tailscaleIp,
            lastEvent = lastEvent,
            syncInProgress = syncInProgress
        )
    }

    private fun emit() {
        _state.value = buildSnapshot()
    }
}

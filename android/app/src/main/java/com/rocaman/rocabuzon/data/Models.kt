package com.rocaman.rocabuzon.data

import java.util.UUID

const val DEFAULT_TCP_PORT = 42778
const val DEFAULT_UDP_PORT = 42777
const val PROTOCOL_VERSION = 1

val ICON_PRESETS: List<Pair<String, String>> = listOf(
    "pc" to "PC",
    "laptop" to "Portátil",
    "phone" to "Móvil",
    "tablet" to "Tablet",
    "server" to "Servidor",
    "sister" to "Persona",
    "family" to "Familia",
    "home" to "Casa",
    "work" to "Trabajo",
    "gaming" to "Gaming",
    "tv" to "TV",
    "star" to "Favorito",
    "heart" to "Corazón",
    "box" to "Buzón",
    "rocket" to "Rápido",
    "cloud" to "Nube",
    "music" to "Música",
    "camera" to "Cámara",
    "cat" to "Gato",
    "dog" to "Perro",
    "coffee" to "Café",
    "zap" to "Rayo",
    "shield" to "Seguro",
    "folder" to "Carpeta"
)

fun iconGlyph(key: String): String = when (key) {
    "pc" -> "🖥"
    "laptop" -> "💻"
    "phone" -> "📱"
    "tablet" -> "📲"
    "server" -> "🗄"
    "sister" -> "👤"
    "family" -> "👨‍👩‍👧"
    "home" -> "🏠"
    "work" -> "💼"
    "gaming" -> "🎮"
    "tv" -> "📺"
    "star" -> "⭐"
    "heart" -> "❤️"
    "box" -> "📦"
    "rocket" -> "🚀"
    "cloud" -> "☁️"
    "music" -> "🎵"
    "camera" -> "📷"
    "cat" -> "🐱"
    "dog" -> "🐶"
    "coffee" -> "☕"
    "zap" -> "⚡"
    "shield" -> "🛡️"
    "folder" -> "📁"
    else -> "📱"
}

fun nowUnix(): Long = System.currentTimeMillis() / 1000L

fun isTailscaleIp(ip: String): Boolean {
    val parts = ip.trim().split(".")
    if (parts.size != 4) return false
    val octets = parts.map { it.toIntOrNull() ?: return false }
    if (octets.any { it !in 0..255 }) return false
    return octets[0] == 100 && octets[1] in 64..127
}

fun formatBytes(bytes: Long): String {
    val kb = 1024.0
    val mb = kb * 1024.0
    val gb = mb * 1024.0
    val b = bytes.toDouble()
    return when {
        b >= gb -> String.format("%.2f GB", b / gb)
        b >= mb -> String.format("%.1f MB", b / mb)
        b >= kb -> String.format("%.0f KB", b / kb)
        else -> "$bytes B"
    }
}

fun formatRelativeTime(ts: Long): String {
    if (ts <= 0L) return "nunca"
    val diff = (nowUnix() - ts).coerceAtLeast(0L)
    return when {
        diff < 15 -> "ahora mismo"
        diff < 60 -> "hace $diff s"
        diff < 3600 -> "hace ${diff / 60} min"
        diff < 86400 -> "hace ${diff / 3600} h"
        else -> "hace ${diff / 86400} d"
    }
}

enum class ItemDirection(val wire: String) {
    Outgoing("Outgoing"),
    Incoming("Incoming");

    companion object {
        fun from(value: String?): ItemDirection =
            if (value.equals("Incoming", ignoreCase = true)) Incoming else Outgoing
    }
}

enum class ItemKind(val wire: String) {
    File("File"),
    Message("Message");

    companion object {
        fun from(value: String?): ItemKind =
            if (value.equals("Message", ignoreCase = true)) Message else File
    }
}

enum class ItemStatus(val label: String) {
    Pending("En cola"),
    Transferring("Enviando..."),
    Delivered("Entregado"),
    Received("Recibido"),
    Failed("Error");

    companion object {
        fun from(value: String?): ItemStatus =
            entries.firstOrNull { it.name.equals(value, ignoreCase = true) } ?: Pending
    }
}

enum class StatusFilter(val label: String) {
    All("Todos"),
    Pending("En cola"),
    Delivered("Entregados"),
    Received("Recibidos")
}

data class AppConfig(
    val deviceId: String = UUID.randomUUID().toString(),
    val deviceName: String = android.os.Build.MODEL ?: "Móvil",
    val icon: String = "phone",
    val tcpPort: Int = DEFAULT_TCP_PORT,
    val udpPort: Int = DEFAULT_UDP_PORT,
    val autoSync: Boolean = true,
    val vlanName: String = "",
    val networkPin: String = "",
    val historyRetentionHours: Int = 24,
    val refreshIntervalSecs: Int = 2,
    val receiveMode: String = "auto",
    val notificationsEnabled: Boolean = true,
    val downloadSubfolder: String = "RocaBuzon",
    val theme: String = "turquesa"
) {
    fun normalizedVlan(): String =
        vlanName.trim().lowercase().ifEmpty { "default" }

    fun hasSecurity(): Boolean =
        networkPin.trim().isNotEmpty() || normalizedVlan() != "default"

    fun authHash(): String? {
        if (!hasSecurity()) return null
        val payload = "rocabuzon-v1|${normalizedVlan()}|${networkPin.trim()}"
        return LocalStore.sha256Bytes(payload.toByteArray(Charsets.UTF_8))
    }

    fun matchesAuthHash(remote: String?): Boolean {
        val local = authHash()
        val rem = remote?.takeIf { it.isNotBlank() && it != "null" }
        return local == rem
    }

    fun e2eeKey(): ByteArray? {
        if (networkPin.trim().isEmpty()) return null
        val md = java.security.MessageDigest.getInstance("SHA-256")
        val seed = "rocabuzon-e2ee-v1|${normalizedVlan()}|${networkPin.trim()}"
        return md.digest(seed.toByteArray(Charsets.UTF_8))
    }
}

fun xorStreamCipher(data: ByteArray, length: Int, key: ByteArray, itemId: String, offset: Long) {
    val itemBytes = itemId.toByteArray(Charsets.UTF_8)
    var pos = 0
    var cur = offset
    val idxBuf = ByteArray(8)
    while (pos < length) {
        val blockIdx = cur / 32L
        val blockOff = (cur % 32L).toInt()
        for (i in 0..7) {
            idxBuf[i] = ((blockIdx ushr ((7 - i) * 8)) and 0xFFL).toByte()
        }
        val md = java.security.MessageDigest.getInstance("SHA-256")
        md.update(key)
        md.update(itemBytes)
        md.update(idxBuf)
        val stream = md.digest()
        val avail = minOf(32 - blockOff, length - pos)
        for (i in 0 until avail) {
            data[pos + i] = (data[pos + i].toInt() xor stream[blockOff + i].toInt()).toByte()
        }
        pos += avail
        cur += avail.toLong()
    }
}

data class DeviceGroup(
    val id: String = UUID.randomUUID().toString(),
    val name: String,
    val icon: String = "family",
    val memberIds: List<String> = emptyList()
)

data class Contact(
    val id: String = UUID.randomUUID().toString(),
    val name: String,
    val ip: String = "",
    val tailscaleIp: String? = null,
    val port: Int = DEFAULT_TCP_PORT,
    val icon: String = "pc",
    val deviceId: String? = null,
    val notes: String = "",
    val lastSeen: Long = 0L
) {
    fun primaryIp(): String {
        val lan = ip.trim()
        if (lan.isNotEmpty()) return lan
        return tailscaleIp?.trim().orEmpty()
    }

    fun normalizedTailscaleIp(): String? =
        tailscaleIp?.trim()?.takeIf { it.isNotEmpty() }

    fun endpoints(): List<Pair<String, Int>> {
        val out = mutableListOf<Pair<String, Int>>()
        val lan = ip.trim()
        if (lan.isNotEmpty()) out.add(lan to port)
        val ts = normalizedTailscaleIp()
        if (ts != null && ts != lan) out.add(ts to port)
        return out
    }

    fun matchesIp(candidate: String): Boolean {
        val t = candidate.trim()
        if (t.isEmpty()) return false
        return ip.trim() == t || normalizedTailscaleIp() == t
    }
}

data class QueueItem(
    val id: String = UUID.randomUUID().toString(),
    val direction: ItemDirection,
    val kind: ItemKind,
    val title: String,
    val messageText: String? = null,
    val filePath: String? = null,
    val fileName: String? = null,
    val sizeBytes: Long = 0L,
    val sha256: String? = null,
    val peerId: String? = null,
    val peerName: String = "Cualquier equipo",
    val peerIp: String? = null,
    val groupId: String? = null,
    val targetContactIds: List<String> = emptyList(),
    val deliveredToIds: List<String> = emptyList(),
    val deliveredToNames: List<String> = emptyList(),
    val status: ItemStatus = ItemStatus.Pending,
    val createdAt: Long = nowUnix(),
    val updatedAt: Long = nowUnix(),
    val error: String? = null
) {
    fun deliveryBadge(): String {
        if (direction == ItemDirection.Outgoing && targetContactIds.isNotEmpty()) {
            val done = deliveredToIds.size
            val total = targetContactIds.size
            return when {
                done >= total -> "Entregado ($done/$total)"
                done > 0 -> "Parcial ($done/$total)"
                else -> "En cola (0/$total)"
            }
        }
        return status.label
    }
}

data class DiscoveredPeer(
    val deviceId: String,
    val deviceName: String,
    val icon: String,
    val ip: String,
    val tailscaleIp: String? = null,
    val tcpPort: Int = DEFAULT_TCP_PORT,
    val lastSeen: Long = nowUnix()
)

data class AppSnapshot(
    val config: AppConfig,
    val contacts: List<Contact> = emptyList(),
    val groups: List<DeviceGroup> = emptyList(),
    val items: List<QueueItem> = emptyList(),
    val discovered: Map<String, DiscoveredPeer> = emptyMap(),
    val localIp: String = "0.0.0.0",
    val tailscaleIp: String? = null,
    val lastEvent: String = "Buzón P2P listo",
    val syncInProgress: Boolean = false
)

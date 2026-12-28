package com.rocaman.rocabuzon.data

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.security.MessageDigest
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class LocalStore(private val context: Context) {
    private val configFile = File(context.filesDir, "config.json")
    private val contactsFile = File(context.filesDir, "contacts.json")
    private val groupsFile = File(context.filesDir, "groups.json")
    private val queueFile = File(context.filesDir, "queue.json")
    val outboxDir = File(context.filesDir, "outbox").apply { mkdirs() }
    val receivedDir = File(context.filesDir, "received").apply { mkdirs() }

    fun loadConfig(): AppConfig {
        if (!configFile.exists()) {
            val def = AppConfig()
            saveConfig(def)
            return def
        }
        return runCatching {
            val j = JSONObject(configFile.readText())
            AppConfig(
                deviceId = j.optString("device_id").ifBlank { UUID.randomUUID().toString() },
                deviceName = j.optString("device_name").ifBlank { Build.MODEL ?: "Móvil" },
                icon = j.optString("icon").ifBlank { "phone" },
                tcpPort = j.optInt("tcp_port", DEFAULT_TCP_PORT),
                udpPort = j.optInt("udp_port", DEFAULT_UDP_PORT),
                autoSync = j.optBoolean("auto_sync", true),
                vlanName = j.optString("vlan_name", ""),
                networkPin = j.optString("network_pin", ""),
                historyRetentionHours = j.optInt("history_retention_hours", 24),
                refreshIntervalSecs = j.optInt("refresh_interval_secs", 2),
                receiveMode = j.optString("receive_mode", "auto").ifBlank { "auto" },
                notificationsEnabled = j.optBoolean("notifications_enabled", true),
                downloadSubfolder = j.optString("download_subfolder", "RocaBuzon").ifBlank { "RocaBuzon" },
                theme = j.optString("theme", "turquesa").ifBlank { "turquesa" }
            )
        }.getOrElse { AppConfig() }
    }

    fun saveConfig(cfg: AppConfig) {
        val j = JSONObject().apply {
            put("device_id", cfg.deviceId)
            put("device_name", cfg.deviceName)
            put("icon", cfg.icon)
            put("tcp_port", cfg.tcpPort)
            put("udp_port", cfg.udpPort)
            put("auto_sync", cfg.autoSync)
            put("vlan_name", cfg.vlanName)
            put("network_pin", cfg.networkPin)
            put("history_retention_hours", cfg.historyRetentionHours)
            put("refresh_interval_secs", cfg.refreshIntervalSecs)
            put("receive_mode", cfg.receiveMode)
            put("notifications_enabled", cfg.notificationsEnabled)
            put("download_subfolder", cfg.downloadSubfolder)
            put("theme", cfg.theme)
        }
        writeAtomic(configFile, j.toString(2))
    }

    fun loadGroups(): List<DeviceGroup> {
        if (!groupsFile.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(groupsFile.readText())
            buildList {
                for (i in 0 until arr.length()) {
                    val j = arr.getJSONObject(i)
                    val memArr = j.optJSONArray("member_ids")
                    val members = buildList {
                        if (memArr != null) {
                            for (k in 0 until memArr.length()) {
                                val id = memArr.optString(k)
                                if (id.isNotBlank()) add(id)
                            }
                        }
                    }
                    add(
                        DeviceGroup(
                            id = j.optString("id").ifBlank { UUID.randomUUID().toString() },
                            name = j.optString("name"),
                            icon = j.optString("icon").ifBlank { "family" },
                            memberIds = members
                        )
                    )
                }
            }
        }.getOrDefault(emptyList())
    }

    fun saveGroups(groups: List<DeviceGroup>) {
        val arr = JSONArray()
        for (g in groups) {
            arr.put(JSONObject().apply {
                put("id", g.id)
                put("name", g.name)
                put("icon", g.icon)
                put("member_ids", JSONArray(g.memberIds))
            })
        }
        writeAtomic(groupsFile, arr.toString(2))
    }

    fun loadContacts(): List<Contact> {
        if (!contactsFile.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(contactsFile.readText())
            buildList {
                for (i in 0 until arr.length()) {
                    val j = arr.getJSONObject(i)
                    add(
                        Contact(
                            id = j.optString("id").ifBlank { UUID.randomUUID().toString() },
                            name = j.optString("name"),
                            ip = j.optString("ip"),
                            tailscaleIp = j.optString("tailscale_ip").takeIf { it.isNotBlank() && it != "null" },
                            port = j.optInt("port", DEFAULT_TCP_PORT),
                            icon = j.optString("icon").ifBlank { "pc" },
                            deviceId = j.optString("device_id").takeIf { it.isNotBlank() && it != "null" },
                            notes = j.optString("notes"),
                            lastSeen = j.optLong("last_seen", 0L)
                        )
                    )
                }
            }
        }.getOrDefault(emptyList())
    }

    fun saveContacts(contacts: List<Contact>) {
        val arr = JSONArray()
        for (c in contacts) {
            arr.put(JSONObject().apply {
                put("id", c.id)
                put("name", c.name)
                put("ip", c.ip)
                put("tailscale_ip", c.tailscaleIp ?: JSONObject.NULL)
                put("port", c.port)
                put("icon", c.icon)
                put("device_id", c.deviceId ?: JSONObject.NULL)
                put("notes", c.notes)
                put("last_seen", c.lastSeen)
            })
        }
        writeAtomic(contactsFile, arr.toString(2))
    }

    fun loadQueue(): List<QueueItem> {
        if (!queueFile.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(queueFile.readText())
            buildList {
                for (i in 0 until arr.length()) {
                    val j = arr.getJSONObject(i)
                    val status = ItemStatus.from(j.optString("status"))
                    add(
                        QueueItem(
                            id = j.optString("id").ifBlank { UUID.randomUUID().toString() },
                            direction = ItemDirection.from(j.optString("direction")),
                            kind = ItemKind.from(j.optString("kind")),
                            title = j.optString("title"),
                            messageText = j.optString("message_text").takeIf { it.isNotBlank() && it != "null" },
                            filePath = j.optString("file_path").takeIf { it.isNotBlank() && it != "null" },
                            fileName = j.optString("file_name").takeIf { it.isNotBlank() && it != "null" },
                            sizeBytes = j.optLong("size_bytes", 0L),
                            sha256 = j.optString("sha256").takeIf { it.isNotBlank() && it != "null" },
                            peerId = j.optString("peer_id").takeIf { it.isNotBlank() && it != "null" },
                            peerName = j.optString("peer_name").ifBlank { "Cualquier equipo" },
                            peerIp = j.optString("peer_ip").takeIf { it.isNotBlank() && it != "null" },
                            groupId = j.optString("group_id").takeIf { it.isNotBlank() && it != "null" },
                            targetContactIds = readStringList(j.optJSONArray("target_contact_ids")),
                            deliveredToIds = readStringList(j.optJSONArray("delivered_to_ids")),
                            deliveredToNames = readStringList(j.optJSONArray("delivered_to_names")),
                            status = if (status == ItemStatus.Transferring) ItemStatus.Pending else status,
                            createdAt = j.optLong("created_at", nowUnix()),
                            updatedAt = j.optLong("updated_at", nowUnix()),
                            error = j.optString("error").takeIf { it.isNotBlank() && it != "null" }
                        )
                    )
                }
            }
        }.getOrDefault(emptyList())
    }

    fun saveQueue(items: List<QueueItem>) {
        val arr = JSONArray()
        for (item in items) {
            arr.put(JSONObject().apply {
                put("id", item.id)
                put("direction", item.direction.wire)
                put("kind", item.kind.wire)
                put("title", item.title)
                put("message_text", item.messageText ?: JSONObject.NULL)
                put("file_path", item.filePath ?: JSONObject.NULL)
                put("file_name", item.fileName ?: JSONObject.NULL)
                put("size_bytes", item.sizeBytes)
                put("sha256", item.sha256 ?: JSONObject.NULL)
                put("peer_id", item.peerId ?: JSONObject.NULL)
                put("peer_name", item.peerName)
                put("peer_ip", item.peerIp ?: JSONObject.NULL)
                put("group_id", item.groupId ?: JSONObject.NULL)
                put("target_contact_ids", JSONArray(item.targetContactIds))
                put("delivered_to_ids", JSONArray(item.deliveredToIds))
                put("delivered_to_names", JSONArray(item.deliveredToNames))
                put("status", item.status.name)
                put("created_at", item.createdAt)
                put("updated_at", item.updatedAt)
                put("error", item.error ?: JSONObject.NULL)
            })
        }
        writeAtomic(queueFile, arr.toString(2))
    }

    fun copyUriToOutbox(uri: Uri): Triple<File, String, Pair<String, Long>> {
        val displayName = sanitizeFilename(resolveDisplayName(uri))
        val target = File(outboxDir, "${UUID.randomUUID()}_$displayName")
        val md = MessageDigest.getInstance("SHA-256")
        var total = 0L
        context.contentResolver.openInputStream(uri)?.use { input ->
            FileOutputStream(target).use { output ->
                val buf = ByteArray(64 * 1024)
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    md.update(buf, 0, read)
                    output.write(buf, 0, read)
                    total += read
                }
            }
        } ?: error("No se pudo abrir el archivo seleccionado")
        return Triple(target, displayName, bytesToHex(md.digest()) to total)
    }

    fun zipTreeToOutbox(treeUri: Uri): Triple<File, String, Pair<String, Long>> {
        val docId = DocumentsContract.getTreeDocumentId(treeUri)
        val rootDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, docId)
        val folderName = sanitizeFilename(resolveDisplayName(rootDocUri).ifBlank { "carpeta" })
        val zipName = if (folderName.endsWith(".zip", ignoreCase = true)) folderName else "$folderName.zip"
        val target = File(outboxDir, "${UUID.randomUUID()}_$zipName")

        ZipOutputStream(FileOutputStream(target)).use { zos ->
            zipDocumentRecursively(treeUri, docId, "", zos)
        }

        val md = MessageDigest.getInstance("SHA-256")
        var total = 0L
        FileInputStream(target).use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val read = input.read(buf)
                if (read <= 0) break
                md.update(buf, 0, read)
                total += read
            }
        }
        return Triple(target, zipName, bytesToHex(md.digest()) to total)
    }

    private fun zipDocumentRecursively(treeUri: Uri, parentDocId: String, prefix: String, zos: ZipOutputStream) {
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE
        )
        context.contentResolver.query(childrenUri, projection, null, null, null)?.use { c ->
            val idIdx = c.getColumnIndex(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
            val nameIdx = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
            val mimeIdx = c.getColumnIndex(DocumentsContract.Document.COLUMN_MIME_TYPE)
            while (c.moveToNext()) {
                val childId = c.getString(idIdx) ?: continue
                val name = sanitizeFilename(c.getString(nameIdx) ?: "item")
                val mime = c.getString(mimeIdx) ?: ""
                val entryPath = if (prefix.isEmpty()) name else "$prefix/$name"
                if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                    zipDocumentRecursively(treeUri, childId, entryPath, zos)
                } else {
                    val fileUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, childId)
                    runCatching {
                        context.contentResolver.openInputStream(fileUri)?.use { input ->
                            zos.putNextEntry(ZipEntry(entryPath))
                            val buf = ByteArray(64 * 1024)
                            while (true) {
                                val read = input.read(buf)
                                if (read <= 0) break
                                zos.write(buf, 0, read)
                            }
                            zos.closeEntry()
                        }
                    }
                }
            }
        }
    }

    fun saveReceivedToDownloads(tempFile: File, originalName: String, relativePath: String? = null): File {
        val segments = relativePath
            ?.replace('\\', '/')
            ?.split('/')
            ?.map { it.trim().trim('.') }
            ?.filter { it.isNotEmpty() && it != "." && it != ".." && !it.contains(':') }
            ?.map { sanitizeFilename(it) }
            .orEmpty()

        val targetDir: File
        val cleanName: String
        val mediaRelPath: String
        if (segments.size >= 2) {
            val subDirs = segments.dropLast(1).joinToString("/")
            targetDir = File(receivedDir, subDirs).apply { mkdirs() }
            cleanName = segments.last()
            mediaRelPath = "${Environment.DIRECTORY_DOWNLOADS}/RocaBuzon/$subDirs"
        } else {
            targetDir = receivedDir
            cleanName = segments.firstOrNull() ?: sanitizeFilename(originalName)
            mediaRelPath = "${Environment.DIRECTORY_DOWNLOADS}/RocaBuzon"
        }

        val localCopy = uniqueFile(targetDir, cleanName)
        tempFile.copyTo(localCopy, overwrite = true)

        // Also mirror into public Downloads/RocaBuzon[/sub] so the user sees it in the Files app
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            runCatching {
                val values = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, localCopy.name)
                    put(MediaStore.Downloads.RELATIVE_PATH, mediaRelPath)
                }
                val uri = context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                if (uri != null) {
                    context.contentResolver.openOutputStream(uri)?.use { out ->
                        FileInputStream(localCopy).use { input -> input.copyTo(out) }
                    }
                }
            }
        }
        tempFile.delete()
        return localCopy
    }

    private fun resolveDisplayName(uri: Uri): String {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) {
                    val name = c.getString(idx)
                    if (!name.isNullOrBlank()) return name
                }
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: "archivo"
    }

    private fun uniqueFile(dir: File, name: String): File {
        val candidate = File(dir, name)
        if (!candidate.exists()) return candidate
        val dot = name.lastIndexOf('.')
        val stem = if (dot > 0) name.substring(0, dot) else name
        val ext = if (dot > 0) name.substring(dot) else ""
        for (i in 1..9999) {
            val next = File(dir, "$stem ($i)$ext")
            if (!next.exists()) return next
        }
        return File(dir, "${UUID.randomUUID()}_$name")
    }

    private fun writeAtomic(file: File, content: String) {
        val tmp = File(file.parentFile, "${file.name}.tmp")
        tmp.writeText(content)
        if (file.exists()) file.delete()
        tmp.renameTo(file)
    }

    private fun readStringList(arr: JSONArray?): List<String> {
        if (arr == null) return emptyList()
        return buildList {
            for (i in 0 until arr.length()) {
                val s = arr.optString(i)
                if (s.isNotBlank()) add(s)
            }
        }
    }

    companion object {
        fun sanitizeFilename(raw: String): String {
            val base = raw.substringAfterLast('/').substringAfterLast('\\')
            val cleaned = base.replace(Regex("[<>:\"/\\\\|?*\\x00-\\x1F]"), "_").trim().trim('.')
            return cleaned.ifBlank { "archivo" }
        }

        fun sha256Bytes(bytes: ByteArray): String {
            val md = MessageDigest.getInstance("SHA-256")
            return bytesToHex(md.digest(bytes))
        }

        fun bytesToHex(bytes: ByteArray): String {
            val hex = "0123456789abcdef"
            val out = StringBuilder(bytes.size * 2)
            for (b in bytes) {
                val v = b.toInt() and 0xFF
                out.append(hex[v ushr 4])
                out.append(hex[v and 0x0F])
            }
            return out.toString()
        }
    }
}

package com.rocaman.rocabuzon.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class UpdateInfo(
    val latestVersionName: String,
    val latestVersionCode: Int,
    val changelog: String,
    val directDownloadUrl: String,
    val rocastoreInstalledPackage: String?,
    val showInstallStoreTip: Boolean
)

object UpdateChecker {
    private const val CATALOG_URL = "https://rocastore.vercel.app/api/apps.json"
    private const val ROCASTORE_WEB_URL = "https://rocastore.vercel.app/"
    private const val DIRECT_APK_FALLBACK =
        "https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon.apk"
    private const val PREFS_NAME = "rocabuzon_update_prefs"
    private const val KEY_STORE_TIP_COUNT = "store_tip_shown_count"
    private val ROCASTORE_PACKAGES = listOf("com.rocaman.rocaplay", "com.rocaman.basuritas")

    fun installedVersionCode(context: Context): Int {
        return runCatching {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                info.longVersionCode.toInt()
            } else {
                @Suppress("DEPRECATION")
                info.versionCode
            }
        }.getOrDefault(0)
    }

    fun findRocaStorePackage(context: Context): String? {
        val pm = context.packageManager
        for (pkg in ROCASTORE_PACKAGES) {
            val launch = runCatching { pm.getLaunchIntentForPackage(pkg) }.getOrNull()
            if (launch != null) return pkg
            val exists = runCatching { pm.getPackageInfo(pkg, 0) }.isSuccess
            if (exists) return pkg
        }
        return null
    }

    fun markStoreTipShown(context: Context) {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val count = prefs.getInt(KEY_STORE_TIP_COUNT, 0)
        prefs.edit().putInt(KEY_STORE_TIP_COUNT, count + 1).apply()
    }

    suspend fun checkForUpdate(context: Context): UpdateInfo? = withContext(Dispatchers.IO) {
        runCatching {
            val conn = (URL(CATALOG_URL).openConnection() as HttpURLConnection).apply {
                connectTimeout = 4500
                readTimeout = 4500
                requestMethod = "GET"
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                conn.disconnect()
                return@withContext null
            }
            val body = conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
            conn.disconnect()

            val root = JSONObject(body)
            val apps = root.optJSONArray("apps") ?: return@withContext null
            var entry: JSONObject? = null
            for (i in 0 until apps.length()) {
                val obj = apps.optJSONObject(i) ?: continue
                if (obj.optString("id") == context.packageName) {
                    entry = obj
                    break
                }
            }
            val appObj = entry ?: return@withContext null
            val remoteCode = appObj.optInt("versionCode", 0)
            val localCode = installedVersionCode(context)
            if (remoteCode <= localCode) return@withContext null

            val remoteName = appObj.optString("versionName", "$remoteCode")
            val changelog = appObj.optString("changelog", "Mejoras y correcciones.")
            val relUrl = appObj.optString("downloadUrl", "")
            val fullUrl = when {
                relUrl.startsWith("http://") || relUrl.startsWith("https://") -> relUrl
                relUrl.startsWith("/") -> "https://rocastore.vercel.app$relUrl"
                else -> DIRECT_APK_FALLBACK
            }
            val storePkg = findRocaStorePackage(context)
            val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            val shownCount = prefs.getInt(KEY_STORE_TIP_COUNT, 0)
            val showTip = storePkg == null && shownCount < 2

            UpdateInfo(
                latestVersionName = remoteName,
                latestVersionCode = remoteCode,
                changelog = changelog,
                directDownloadUrl = fullUrl,
                rocastoreInstalledPackage = storePkg,
                showInstallStoreTip = showTip
            )
        }.getOrNull()
    }

    fun openRocaStoreOrWeb(context: Context, packageName: String?) {
        if (packageName != null) {
            val launch = runCatching { context.packageManager.getLaunchIntentForPackage(packageName) }.getOrNull()
            if (launch != null) {
                launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                runCatching {
                    context.startActivity(launch)
                    return
                }
            }
        }
        openUrl(context, ROCASTORE_WEB_URL)
    }

    fun openUrl(context: Context, url: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        runCatching { context.startActivity(intent) }
    }
}

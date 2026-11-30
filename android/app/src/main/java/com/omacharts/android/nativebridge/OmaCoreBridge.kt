package com.omacharts.android.nativebridge

import android.content.Context
import com.omacharts.android.data.AlertTriggerLogDto
import com.omacharts.android.data.AlertsStateDto
import com.omacharts.android.data.ChartBundleDto
import com.omacharts.android.data.DrawingDto
import com.omacharts.android.data.IndicatorConfigDto
import com.omacharts.android.data.MarketInfoDto
import com.omacharts.android.data.OmaJson
import com.omacharts.android.data.PriceAlertDto
import com.omacharts.android.data.SyncResultDto
import com.omacharts.android.data.TickerSnapshotDto
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import java.io.File

/**
 * Direct JNI bridge into `libomacharts_mobile.so` (Rust `omacharts-core` + `omacharts-mobile-ffi`).
 * Shares the exact same SQLite schema, 9 keyless providers, 18 indicators, 15 drawing types,
 * price alerts, and HMAC-SHA256 LAN/Tailscale sync protocol as OmaCharts Desktop.
 */
object OmaCoreBridge {
    @Volatile
    var nativeLoaded: Boolean = false
        private set

    init {
        nativeLoaded = try {
            System.loadLibrary("omacharts_mobile")
            true
        } catch (_: UnsatisfiedLinkError) {
            false
        }
    }

    fun dbPath(context: Context): String {
        val dir = File(context.filesDir, "omacharts")
        if (!dir.exists()) dir.mkdirs()
        return File(dir, "omacharts.db").absolutePath
    }

    @JvmStatic
    private external fun fetchWidgetTickers(dbPath: String): String

    @JvmStatic
    private external fun fetchChartBundle(
        dbPath: String,
        marketKey: String,
        timeframe: String,
        priceType: String,
        beforeTs: Long,
    ): String

    @JvmStatic
    private external fun saveIndicatorConfig(dbPath: String, configJson: String): String

    @JvmStatic
    private external fun upsertDrawing(dbPath: String, drawingJson: String): String

    @JvmStatic
    private external fun clearDrawings(dbPath: String, marketKey: String): String

    @JvmStatic
    private external fun deleteDrawing(dbPath: String, drawingId: String): String

    @JvmStatic
    private external fun upsertAlert(dbPath: String, alertJson: String): String

    @JvmStatic
    private external fun deleteAlert(dbPath: String, alertId: String): String

    @JvmStatic
    private external fun loadAlertsState(dbPath: String): String

    @JvmStatic
    private external fun clearAlertLogs(dbPath: String): String

    @JvmStatic
    private external fun pollBackgroundAlerts(dbPath: String): String

    @JvmStatic
    private external fun pairAndSync(dbPath: String, qrUri: String): String

    @JvmStatic
    private external fun setWidgetTokens(dbPath: String, keysCsv: String): String

    @JvmStatic
    private external fun getWidgetTokens(dbPath: String): String

    @JvmStatic
    private external fun searchMarkets(query: String): String

    @JvmStatic
    private external fun ensureLogos(dbPath: String, keysCsv: String): String

    fun logoDir(context: Context): File {
        val dir = File(File(context.filesDir, "omacharts"), "logos")
        if (!dir.exists()) dir.mkdirs()
        return dir
    }

    suspend fun prefetchLogos(context: Context, keys: List<String>): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded || keys.isEmpty()) return@withContext false
        runCatching {
            ensureLogos(dbPath(context), keys.joinToString(","))
            true
        }.getOrDefault(false)
    }

    suspend fun loadWidgetTickers(context: Context): List<TickerSnapshotDto> = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext emptyList()
        runCatching {
            val raw = fetchWidgetTickers(dbPath(context))
            OmaJson.decodeFromString<List<TickerSnapshotDto>>(raw)
        }.getOrDefault(emptyList())
    }

    suspend fun loadChartBundle(
        context: Context,
        marketKey: String,
        timeframe: String,
        priceType: String = "mark",
        beforeTs: Long = 0L,
    ): ChartBundleDto = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext ChartBundleDto(marketKey = marketKey, timeframe = timeframe)
        runCatching {
            val raw = fetchChartBundle(dbPath(context), marketKey, timeframe, priceType, beforeTs)
            OmaJson.decodeFromString<ChartBundleDto>(raw)
        }.getOrDefault(ChartBundleDto(marketKey = marketKey, timeframe = timeframe))
    }

    suspend fun saveIndicators(context: Context, config: IndicatorConfigDto): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            val json = OmaJson.encodeToString(config)
            saveIndicatorConfig(dbPath(context), json)
            true
        }.getOrDefault(false)
    }

    suspend fun saveDrawing(context: Context, drawing: DrawingDto): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            val json = OmaJson.encodeToString(drawing)
            upsertDrawing(dbPath(context), json)
            true
        }.getOrDefault(false)
    }

    suspend fun clearAllDrawings(context: Context, marketKey: String): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            clearDrawings(dbPath(context), marketKey)
            true
        }.getOrDefault(false)
    }

    suspend fun removeDrawing(context: Context, drawingId: String): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            deleteDrawing(dbPath(context), drawingId)
            true
        }.getOrDefault(false)
    }

    suspend fun saveAlert(context: Context, alert: PriceAlertDto): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            val json = OmaJson.encodeToString(alert)
            upsertAlert(dbPath(context), json)
            true
        }.getOrDefault(false)
    }

    suspend fun removeAlert(context: Context, alertId: String): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            deleteAlert(dbPath(context), alertId)
            true
        }.getOrDefault(false)
    }

    suspend fun fetchAlertsState(context: Context): AlertsStateDto = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext AlertsStateDto()
        runCatching {
            val raw = loadAlertsState(dbPath(context))
            OmaJson.decodeFromString<AlertsStateDto>(raw)
        }.getOrDefault(AlertsStateDto())
    }

    suspend fun clearAllAlertLogs(context: Context): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            clearAlertLogs(dbPath(context))
            true
        }.getOrDefault(false)
    }

    suspend fun runBackgroundAlertPoll(context: Context): List<AlertTriggerLogDto> = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext emptyList()
        runCatching {
            val raw = pollBackgroundAlerts(dbPath(context))
            OmaJson.decodeFromString<List<AlertTriggerLogDto>>(raw)
        }.getOrDefault(emptyList())
    }

    suspend fun runPairAndSync(context: Context, qrUri: String): SyncResultDto = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext SyncResultDto(ok = false, error = "Native Rust core not loaded")
        runCatching {
            val raw = pairAndSync(dbPath(context), qrUri.trim())
            OmaJson.decodeFromString<SyncResultDto>(raw)
        }.getOrElse { SyncResultDto(ok = false, error = it.message ?: "Sync failed") }
    }

    suspend fun saveWidgetTokens(context: Context, keys: List<String>): Boolean = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext false
        runCatching {
            setWidgetTokens(dbPath(context), keys.joinToString(","))
            true
        }.getOrDefault(false)
    }

    suspend fun loadWidgetTokenKeys(context: Context): List<String> = withContext(Dispatchers.IO) {
        if (!nativeLoaded) {
            return@withContext listOf(
                "strike:BTC-USD",
                "strike:ADA-USD",
                "strike:NIGHT-USD",
                "strike:SOL-USD",
            )
        }
        runCatching {
            val raw = getWidgetTokens(dbPath(context))
            OmaJson.decodeFromString<List<String>>(raw)
        }.getOrDefault(emptyList())
    }

    suspend fun searchAllMarkets(query: String): List<MarketInfoDto> = withContext(Dispatchers.IO) {
        if (!nativeLoaded) return@withContext emptyList()
        runCatching {
            val raw = searchMarkets(query)
            OmaJson.decodeFromString<List<MarketInfoDto>>(raw)
        }.getOrDefault(emptyList())
    }
}

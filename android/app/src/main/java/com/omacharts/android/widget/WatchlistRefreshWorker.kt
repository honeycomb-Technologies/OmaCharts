package com.omacharts.android.widget

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.state.updateAppWidgetState
import androidx.glance.appwidget.updateAll
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.omacharts.android.data.OmaJson
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.ui.AlertNotificationHelper
import kotlinx.serialization.encodeToString
import java.util.concurrent.TimeUnit

class WatchlistRefreshWorker(
    private val appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val tickers = OmaCoreBridge.loadWidgetTickers(appContext)
        // Never overwrite cached live prices with empty payload during transient offline blips
        if (tickers.isNotEmpty()) {
            val nowSec = System.currentTimeMillis() / 1000L
            val payloadJson = OmaJson.encodeToString(tickers)

            val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            prefs.edit()
                .putString(KEY_TICKERS_JSON, payloadJson)
                .putLong(KEY_UPDATED_AT, nowSec)
                .apply()

            val manager = GlanceAppWidgetManager(appContext)
            val ids = manager.getGlanceIds(OmaWatchlistWidget::class.java)
            ids.forEach { glanceId ->
                updateAppWidgetState(appContext, glanceId) { state ->
                    state[OmaWatchlistWidget.TICKERS_JSON_KEY] = payloadJson
                    state[OmaWatchlistWidget.UPDATED_AT_KEY] = nowSec
                }
            }
        }
        // Always push a fresh widget frame (uses live prices if fetched, or cached SharedPreferences
        // snapshot if offline — prevents blank/loading screen after Z Fold Cover <-> Unfold switches).
        runCatching { OmaWatchlistWidget().updateAll(appContext) }
        // Also evaluate armed Price & Drawing alarms in the background and fire native Android notifications
        val firedAlarms = OmaCoreBridge.runBackgroundAlertPoll(appContext)
        if (firedAlarms.isNotEmpty()) {
            AlertNotificationHelper.showTriggeredAlarms(appContext, firedAlarms)
        }
        // Keep the 3-minute self-refresh alarm armed as long as a widget is placed
        scheduleNextAlarm(appContext)
        return Result.success()
    }

    companion object {
        const val PREFS_NAME = "omacharts_widget_cache"
        const val KEY_TICKERS_JSON = "tickers_json"
        const val KEY_UPDATED_AT = "updated_at_sec"
        const val ACTION_AUTO_REFRESH = "com.omacharts.android.ACTION_WIDGET_AUTO_REFRESH"
        private const val PERIODIC_WORK_NAME = "omacharts_watchlist_periodic"
        private const val IMMEDIATE_WORK_NAME = "omacharts_watchlist_now"
        private const val ALARM_REQUEST_CODE = 4201
        private const val ALARM_INTERVAL_MS = 3L * 60L * 1000L
        private const val IMMEDIATE_THROTTLE_MS = 30_000L

        @Volatile
        private var lastImmediateElapsedMs: Long = 0L

        fun saveCachedTickers(context: Context, tickers: List<com.omacharts.android.data.TickerSnapshotDto>) {
            if (tickers.isEmpty()) return
            val nowSec = System.currentTimeMillis() / 1000L
            val payloadJson = OmaJson.encodeToString(tickers)
            context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit()
                .putString(KEY_TICKERS_JSON, payloadJson)
                .putLong(KEY_UPDATED_AT, nowSec)
                .apply()
        }

        fun readCachedTickers(context: Context): List<com.omacharts.android.data.TickerSnapshotDto> {
            val raw = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .getString(KEY_TICKERS_JSON, null)
                ?: return emptyList()
            return runCatching {
                OmaJson.decodeFromString<List<com.omacharts.android.data.TickerSnapshotDto>>(raw)
            }.getOrDefault(emptyList())
        }

        private fun alarmPendingIntent(context: Context): PendingIntent {
            val intent = Intent(context, WatchlistAlarmReceiver::class.java).apply {
                action = ACTION_AUTO_REFRESH
            }
            return PendingIntent.getBroadcast(
                context,
                ALARM_REQUEST_CODE,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

        fun scheduleNextAlarm(context: Context) {
            val am = context.getSystemService(Context.ALARM_SERVICE) as? AlarmManager ?: return
            val triggerAt = SystemClock.elapsedRealtime() + ALARM_INTERVAL_MS
            runCatching {
                am.setAndAllowWhileIdle(
                    AlarmManager.ELAPSED_REALTIME,
                    triggerAt,
                    alarmPendingIntent(context),
                )
            }
        }

        fun scheduleAutoRefresh(context: Context) {
            schedulePeriodic(context)
            scheduleNextAlarm(context)
        }

        fun cancelAutoRefresh(context: Context) {
            val am = context.getSystemService(Context.ALARM_SERVICE) as? AlarmManager
            am?.cancel(alarmPendingIntent(context))
            WorkManager.getInstance(context).cancelUniqueWork(PERIODIC_WORK_NAME)
        }

        fun schedulePeriodic(context: Context) {
            val req = PeriodicWorkRequestBuilder<WatchlistRefreshWorker>(15, TimeUnit.MINUTES)
                .setConstraints(
                    Constraints.Builder()
                        .setRequiredNetworkType(NetworkType.CONNECTED)
                        .build(),
                )
                .build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(
                PERIODIC_WORK_NAME,
                ExistingPeriodicWorkPolicy.UPDATE,
                req,
            )
        }

        fun triggerImmediate(context: Context, force: Boolean = false) {
            val now = SystemClock.elapsedRealtime()
            if (!force && lastImmediateElapsedMs > 0L && (now - lastImmediateElapsedMs) < IMMEDIATE_THROTTLE_MS) {
                return
            }
            lastImmediateElapsedMs = now
            val req = OneTimeWorkRequestBuilder<WatchlistRefreshWorker>().build()
            WorkManager.getInstance(context).enqueueUniqueWork(
                IMMEDIATE_WORK_NAME,
                ExistingWorkPolicy.REPLACE,
                req,
            )
        }
    }
}

/**
 * Keeps the Home Screen Watchlist Widget fresh automatically:
 * - Every 3 minutes via self-rescheduling Doze-safe alarm
 * - Immediately after reboot or app upgrade
 * - Immediately on screen unlock (wired via OmaChartsApplication)
 */
class WatchlistAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        WatchlistRefreshWorker.scheduleAutoRefresh(context)
        WatchlistRefreshWorker.triggerImmediate(context)
    }
}

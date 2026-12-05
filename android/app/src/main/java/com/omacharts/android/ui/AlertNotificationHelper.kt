package com.omacharts.android.ui

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.RingtoneManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.omacharts.android.MainActivity
import com.omacharts.android.R
import com.omacharts.android.data.AlertTriggerLogDto

object AlertNotificationHelper {
    private const val CHANNEL_ID = "omacharts_chart_alarms"
    private const val CHANNEL_NAME = "Chart Alarms"

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                val ch = NotificationChannel(
                    CHANNEL_ID,
                    CHANNEL_NAME,
                    NotificationManager.IMPORTANCE_HIGH,
                ).apply {
                    description = "Real-time alarms for price levels, drawing lines, and indicators"
                    enableVibration(true)
                }
                nm.createNotificationChannel(ch)
            }
        }
    }

    fun hasNotificationPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return true
        return ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
    }

    fun showTriggeredAlarms(context: Context, logs: List<AlertTriggerLogDto>) {
        if (logs.isEmpty()) return
        ensureChannel(context)

        // Play subtle system notification chime on-device
        runCatching {
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
            RingtoneManager.getRingtone(context, uri)?.play()
        }

        if (!hasNotificationPermission(context)) return
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return

        logs.forEachIndexed { idx, log ->
            val intent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(MainActivity.EXTRA_MARKET_KEY, log.marketKey)
                putExtra(MainActivity.EXTRA_OPEN_TAB, MainActivity.TAB_CHART)
            }
            val pi = PendingIntent.getActivity(
                context,
                (log.id.hashCode() and 0x7FFFFFFF),
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val notification = buildAlarmNotification(context, log, pi)
            nm.notify(9100 + ((log.id.hashCode() and 0x3FF) + idx), notification)
        }
    }

    internal fun buildAlarmNotification(
        context: Context,
        log: AlertTriggerLogDto,
        contentIntent: PendingIntent,
    ): android.app.Notification {
        val sym = log.marketKey.substringAfter(":")
        val title = "$sym (${log.timeframe}) · ${log.alertName.ifBlank { "Alarm" }}"
        return NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_omacharts)
            .setColor(0xFFC084FC.toInt())
            .setContentTitle(title)
            .setContentText(log.message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(log.message))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(contentIntent)
            .build()
    }
}

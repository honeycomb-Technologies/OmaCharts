package com.omacharts.android

import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.core.content.ContextCompat
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.widget.WatchlistRefreshWorker

class OmaChartsApplication : Application() {
    private val unlockReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent?) {
            if (intent?.action == Intent.ACTION_USER_PRESENT) {
                WatchlistRefreshWorker.triggerImmediate(context)
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        // Preload libomacharts_mobile.so off the Main thread immediately at process start
        OmaCoreBridge.warmUpAsync()
        WatchlistRefreshWorker.scheduleAutoRefresh(this)
        runCatching {
            ContextCompat.registerReceiver(
                this,
                unlockReceiver,
                IntentFilter(Intent.ACTION_USER_PRESENT),
                ContextCompat.RECEIVER_EXPORTED,
            )
        }
    }
}

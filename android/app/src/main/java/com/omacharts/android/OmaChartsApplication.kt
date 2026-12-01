package com.omacharts.android

import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.widget.OmaWatchlistWidget
import com.omacharts.android.widget.WatchlistRefreshWorker

class OmaChartsApplication : Application() {
    private var lastDisplaySignature: Triple<Int, Int, Int>? = null
    private val mainHandler = Handler(Looper.getMainLooper())
    private val postFoldWidgetRefresh = Runnable {
        OmaWatchlistWidget.pushAll(this, forceFreshLayout = true)
    }

    private val unlockReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent?) {
            if (intent?.action == Intent.ACTION_USER_PRESENT) {
                OmaWatchlistWidget.pushAll(context, forceFreshLayout = true)
                WatchlistRefreshWorker.triggerImmediate(context)
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        val cfg = resources.configuration
        lastDisplaySignature = Triple(cfg.smallestScreenWidthDp, cfg.screenLayout, cfg.densityDpi)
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

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val sig = Triple(newConfig.smallestScreenWidthDp, newConfig.screenLayout, newConfig.densityDpi)
        if (sig != lastDisplaySignature) {
            lastDisplaySignature = sig
            // Wait 250ms for One UI Home's fold/unfold transition to finish measuring the host,
            // then force a clean fresh ListView inflation with the new display's exact metrics.
            mainHandler.removeCallbacks(postFoldWidgetRefresh)
            mainHandler.postDelayed(postFoldWidgetRefresh, 250L)
        }
    }
}

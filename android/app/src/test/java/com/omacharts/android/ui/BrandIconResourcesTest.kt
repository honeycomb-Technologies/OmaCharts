package com.omacharts.android.ui

import android.app.PendingIntent
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.AdaptiveIconDrawable
import android.graphics.drawable.VectorDrawable
import androidx.core.content.ContextCompat
import androidx.test.core.app.ApplicationProvider
import com.omacharts.android.MainActivity
import com.omacharts.android.R
import com.omacharts.android.data.AlertTriggerLogDto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class BrandIconResourcesTest {

    @Test
    fun launcherIconsInflateAsAdaptiveWithBackgroundForegroundAndMonochrome() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val launcher = ContextCompat.getDrawable(ctx, R.mipmap.ic_launcher)
        val roundLauncher = ContextCompat.getDrawable(ctx, R.mipmap.ic_launcher_round)

        assertTrue("ic_launcher must be an AdaptiveIconDrawable", launcher is AdaptiveIconDrawable)
        assertTrue("ic_launcher_round must be an AdaptiveIconDrawable", roundLauncher is AdaptiveIconDrawable)

        val adaptive = launcher as AdaptiveIconDrawable
        assertNotNull("Adaptive icon background must be present", adaptive.background)
        assertNotNull("Adaptive icon foreground must be present", adaptive.foreground)
        assertNotNull("Adaptive icon Android 13+ monochrome layer must be present", adaptive.monochrome)
    }

    @Test
    fun statusBarNotificationEmblemIsTransparentSilhouetteNotOpaqueSquare() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val frameworkDrawable = ContextCompat.getDrawable(ctx, R.drawable.ic_stat_omacharts)
        assertTrue("ic_stat_omacharts must inflate as a VectorDrawable", frameworkDrawable is VectorDrawable)

        val size = 48
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        frameworkDrawable!!.setBounds(0, 0, size, size)
        frameworkDrawable.draw(canvas)

        // Corners and background gaps MUST have alpha == 0 so Android never renders a solid white square
        assertEquals("Top-left corner must be transparent", 0, (bmp.getPixel(0, 0) ushr 24) and 0xFF)
        assertEquals("Bottom-right corner must be transparent", 0, (bmp.getPixel(size - 1, size - 1) ushr 24) and 0xFF)

        var opaqueCount = 0
        var transparentCount = 0
        for (y in 0 until size) {
            for (x in 0 until size) {
                val a = (bmp.getPixel(x, y) ushr 24) and 0xFF
                if (a >= 200) opaqueCount++ else if (a == 0) transparentCount++
            }
        }
        val total = size * size
        assertTrue("Emblem must have visible symbol strokes (opaque=$opaqueCount)", opaqueCount > total * 0.12)
        assertTrue("Emblem must preserve transparent negative space (transparent=$transparentCount)", transparentCount > total * 0.45)
    }

    @Test
    fun alarmNotificationUsesDedicatedStatusEmblemAndLavenderAccent() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val log = AlertTriggerLogDto(
            id = "alm-1",
            alertId = "a-1",
            alertName = "Breakout",
            marketKey = "hyperliquid:BTC-USD",
            timeframe = "1h",
            triggeredAt = 1_700_000_000L,
            triggerPrice = 95_000.0,
            message = "BTC crossed above 95,000",
        )
        val pi = PendingIntent.getActivity(
            ctx,
            1,
            Intent(ctx, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notif = AlertNotificationHelper.buildAlarmNotification(ctx, log, pi)
        assertEquals(R.drawable.ic_stat_omacharts, notif.smallIcon.resId)
        assertEquals(0xFFC084FC.toInt(), notif.color)
    }
}

package com.omacharts.android.ui

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.util.Size
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.FlashOff
import androidx.compose.material.icons.outlined.FlashOn
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import com.omacharts.android.data.formatClockTime
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.widget.WatchlistRefreshWorker
import kotlinx.coroutines.launch
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

internal const val SYNC_PREFS_NAME = "omacharts_sync"
internal const val KEY_PAIRED_URI = "last_pair_uri"
internal const val KEY_PAIRED_DEVICE = "paired_device"
internal const val KEY_LAST_SYNC_SEC = "last_sync_sec"

internal fun extractPeerLabel(uri: String): String {
    return runCatching {
        val parsed = Uri.parse(uri)
        val name = parsed.getQueryParameter("name")?.takeIf { it.isNotBlank() }
        val host = parsed.getQueryParameter("host")?.takeIf { it.isNotBlank() }
        when {
            name != null && host != null -> "$name ($host)"
            name != null -> name
            host != null -> host
            else -> "OmaCharts Desktop"
        }
    }.getOrDefault("OmaCharts Desktop")
}

@Composable
fun SyncScreen(
    palette: OmaPalette,
    incomingPairUri: String?,
    onBack: () -> Unit,
    onSynced: () -> Unit = {},
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val prefs = remember { context.getSharedPreferences(SYNC_PREFS_NAME, Context.MODE_PRIVATE) }

    var pairedUri by remember { mutableStateOf(prefs.getString(KEY_PAIRED_URI, "") ?: "") }
    var pairedDevice by remember { mutableStateOf(prefs.getString(KEY_PAIRED_DEVICE, "") ?: "") }
    var lastSyncSec by remember { mutableLongStateOf(prefs.getLong(KEY_LAST_SYNC_SEC, 0L)) }

    var scanning by remember { mutableStateOf(pairedUri.isBlank() && incomingPairUri.isNullOrBlank()) }
    var syncing by remember { mutableStateOf(false) }
    var torchOn by remember { mutableStateOf(false) }
    var boundCamera by remember { mutableStateOf<Camera?>(null) }

    var statusOk by remember { mutableStateOf(true) }
    var statusText by remember {
        mutableStateOf(
            if (lastSyncSec > 0L && pairedDevice.isNotBlank()) {
                "Paired with $pairedDevice · Last synced ${formatClockTime(lastSyncSec)}"
            } else {
                "Open Sync in OmaCharts Desktop and scan the QR code"
            },
        )
    }

    var hasCameraPerm by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var permRequestedOnce by remember { mutableStateOf(false) }

    val cameraPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasCameraPerm = granted
        permRequestedOnce = true
        if (!granted) {
            statusOk = false
            statusText = "Camera permission is required to scan the Desktop Sync QR code"
        }
    }

    LaunchedEffect(scanning, hasCameraPerm) {
        if (scanning && !hasCameraPerm && !permRequestedOnce) {
            cameraPermLauncher.launch(Manifest.permission.CAMERA)
        }
    }

    fun executeSync(uri: String) {
        val clean = uri.trim()
        if (!clean.startsWith("omacharts://pair")) {
            statusOk = false
            statusText = "Unrecognized QR code — scan the OmaCharts Desktop Sync QR"
            return
        }
        scope.launch {
            syncing = true
            scanning = false
            torchOn = false
            statusOk = true
            statusText = "Syncing drawings, indicators, alerts & watchlist…"
            val res = OmaCoreBridge.runPairAndSync(context, clean)
            syncing = false
            if (res.ok) {
                val peer = extractPeerLabel(clean)
                val ts = if (res.serverTime > 0L) res.serverTime else System.currentTimeMillis() / 1000L
                pairedUri = clean
                pairedDevice = peer
                lastSyncSec = ts
                prefs.edit()
                    .putString(KEY_PAIRED_URI, clean)
                    .putString(KEY_PAIRED_DEVICE, peer)
                    .putLong(KEY_LAST_SYNC_SEC, ts)
                    .apply()
                statusOk = true
                statusText = "Synced with $peer at ${formatClockTime(ts)}"
                WatchlistRefreshWorker.triggerImmediate(context)
                onSynced()
            } else {
                statusOk = false
                statusText = res.error ?: "Unable to reach Desktop peer on LAN / Tailscale"
            }
        }
    }

    LaunchedEffect(incomingPairUri) {
        if (!incomingPairUri.isNullOrBlank()) {
            executeSync(incomingPairUri)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg),
    ) {
        // Clean flat header with Back + optional Torch toggle
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(horizontal = 10.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onBack),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = "Back",
                    tint = palette.text,
                    modifier = Modifier.size(24.dp),
                )
            }
            Spacer(Modifier.width(6.dp))
            Text(
                text = "Desktop Sync",
                color = palette.text,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.weight(1f),
            )
            if (scanning && hasCameraPerm && boundCamera?.cameraInfo?.hasFlashUnit() == true) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable {
                            val next = !torchOn
                            torchOn = next
                            boundCamera?.cameraControl?.enableTorch(next)
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (torchOn) Icons.Outlined.FlashOn else Icons.Outlined.FlashOff,
                        contentDescription = "Flashlight",
                        tint = if (torchOn) palette.accent else palette.textMuted,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }
        }
        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 560.dp)
                    .padding(horizontal = 20.dp, vertical = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
            when {
                syncing -> {
                    Spacer(Modifier.height(36.dp))
                    CircularProgressIndicator(color = palette.accent, strokeWidth = 2.5.dp)
                    Text(
                        text = statusText,
                        color = palette.text,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                        textAlign = TextAlign.Center,
                    )
                }

                scanning -> {
                    Text(
                        text = "Point your camera at the QR code in OmaCharts Desktop",
                        color = palette.textMuted,
                        fontSize = 13.sp,
                        textAlign = TextAlign.Center,
                    )

                    if (hasCameraPerm) {
                        QrCameraViewfinder(
                            palette = palette,
                            lifecycleOwner = lifecycleOwner,
                            onCameraBound = { cam ->
                                boundCamera = cam
                                cam.cameraControl.enableTorch(torchOn)
                            },
                            onQrDetected = { rawQr ->
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                executeSync(rawQr)
                            },
                            modifier = Modifier
                                .fillMaxWidth()
                                .widthIn(max = 360.dp)
                                .aspectRatio(1f),
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .widthIn(max = 340.dp)
                                .aspectRatio(1f)
                                .clip(RoundedCornerShape(14.dp))
                                .background(palette.surface)
                                .border(1.dp, palette.border, RoundedCornerShape(14.dp))
                                .padding(24.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.QrCodeScanner,
                                    contentDescription = null,
                                    tint = palette.accent,
                                    modifier = Modifier.size(40.dp),
                                )
                                Text(
                                    text = "Camera access is needed to scan the Desktop QR code.",
                                    color = palette.textMuted,
                                    fontSize = 13.sp,
                                    textAlign = TextAlign.Center,
                                )
                                Button(
                                    onClick = {
                                        if (permRequestedOnce) {
                                            val intent = Intent(
                                                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                                Uri.fromParts("package", context.packageName, null),
                                            )
                                            context.startActivity(intent)
                                        } else {
                                            cameraPermLauncher.launch(Manifest.permission.CAMERA)
                                        }
                                    },
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = palette.accent,
                                        contentColor = palette.onAccent,
                                    ),
                                    shape = RoundedCornerShape(10.dp),
                                ) {
                                    Text(
                                        text = if (permRequestedOnce) "Open App Settings" else "Allow Camera",
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 13.sp,
                                    )
                                }
                            }
                        }
                    }

                    if (pairedUri.isNotBlank()) {
                        OutlinedButton(
                            onClick = {
                                scanning = false
                                torchOn = false
                            },
                            border = BorderStroke(1.dp, palette.border),
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .widthIn(max = 360.dp)
                                .height(44.dp),
                        ) {
                            Text("Cancel", color = palette.textMuted, fontSize = 14.sp)
                        }
                    }
                }

                else -> {
                    // Paired state: clean 1-tap re-sync or scan new QR (zero raw URI input!)
                    Spacer(Modifier.height(12.dp))
                    Icon(
                        imageVector = Icons.Outlined.QrCodeScanner,
                        contentDescription = null,
                        tint = palette.accent,
                        modifier = Modifier.size(44.dp),
                    )
                    Text(
                        text = pairedDevice.ifBlank { "OmaCharts Desktop" },
                        color = palette.text,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "Syncs drawings, indicators, price alerts, and watchlist over LAN or Tailscale using HMAC-SHA256.",
                        color = palette.textMuted,
                        fontSize = 13.sp,
                        lineHeight = 19.sp,
                        textAlign = TextAlign.Center,
                    )
                    Spacer(Modifier.height(4.dp))
                    Button(
                        onClick = { executeSync(pairedUri) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = palette.accent,
                            contentColor = palette.onAccent,
                        ),
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .widthIn(max = 360.dp)
                            .height(46.dp),
                    ) {
                        Icon(Icons.Outlined.Sync, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Sync Now", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp)
                    }
                    OutlinedButton(
                        onClick = { scanning = true },
                        border = BorderStroke(1.dp, palette.border),
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .widthIn(max = 360.dp)
                            .height(46.dp),
                    ) {
                        Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, tint = palette.text, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Scan QR Code", color = palette.text, fontWeight = FontWeight.Medium, fontSize = 14.5.sp)
                    }
                }
            }
            }
        }

        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        // Status footer
        val isUnpairedIdle = statusOk && pairedUri.isBlank() && lastSyncSec == 0L
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = when {
                    !statusOk -> Icons.Outlined.ErrorOutline
                    isUnpairedIdle -> Icons.Outlined.Info
                    else -> Icons.Outlined.CheckCircle
                },
                contentDescription = null,
                tint = when {
                    !statusOk -> palette.down
                    isUnpairedIdle -> palette.textMuted
                    else -> palette.up
                },
                modifier = Modifier.size(18.dp),
            )
            Spacer(Modifier.width(10.dp))
            Text(
                text = statusText,
                color = palette.text,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

@Composable
private fun QrCameraViewfinder(
    palette: OmaPalette,
    lifecycleOwner: androidx.lifecycle.LifecycleOwner,
    onCameraBound: (Camera) -> Unit,
    onQrDetected: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val handled = remember { AtomicBoolean(false) }
    val executor = remember { Executors.newSingleThreadExecutor() }

    DisposableEffect(Unit) {
        onDispose {
            runCatching {
                ProcessCameraProvider.getInstance(context).get().unbindAll()
            }
            executor.shutdown()
        }
    }

    Box(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(Color.Black)
            .border(1.dp, palette.border, RoundedCornerShape(14.dp)),
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                val previewView = PreviewView(ctx).apply {
                    implementationMode = PreviewView.ImplementationMode.COMPATIBLE
                    scaleType = PreviewView.ScaleType.FILL_CENTER
                }
                val providerFuture = ProcessCameraProvider.getInstance(ctx)
                providerFuture.addListener(
                    {
                        val provider = runCatching { providerFuture.get() }.getOrNull() ?: return@addListener
                        val preview = Preview.Builder().build().also {
                            it.surfaceProvider = previewView.surfaceProvider
                        }
                        @Suppress("DEPRECATION")
                        val analysis = ImageAnalysis.Builder()
                            .setTargetResolution(Size(960, 720))
                            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                            .build()
                        val analyzer = ZxingQrAnalyzer { decoded ->
                            if (decoded.startsWith("omacharts://pair") && handled.compareAndSet(false, true)) {
                                ContextCompat.getMainExecutor(ctx).execute {
                                    onQrDetected(decoded)
                                }
                            }
                        }
                        analysis.setAnalyzer(executor, analyzer)
                        runCatching {
                            provider.unbindAll()
                            val cam = provider.bindToLifecycle(
                                lifecycleOwner,
                                CameraSelector.DEFAULT_BACK_CAMERA,
                                preview,
                                analysis,
                            )
                            onCameraBound(cam)
                        }
                    },
                    ContextCompat.getMainExecutor(ctx),
                )
                previewView
            },
        )

        // Subtle Lavender Plum corner reticle overlay
        Canvas(modifier = Modifier.fillMaxSize()) {
            val pad = size.minDimension * 0.16f
            val corner = size.minDimension * 0.11f
            val stroke = 3.2.dp.toPx()
            val col = palette.accent
            val l = pad
            val t = pad
            val r = size.width - pad
            val b = size.height - pad

            // Top-left
            drawLine(col, Offset(l, t + corner), Offset(l, t), stroke, StrokeCap.Round)
            drawLine(col, Offset(l, t), Offset(l + corner, t), stroke, StrokeCap.Round)
            // Top-right
            drawLine(col, Offset(r - corner, t), Offset(r, t), stroke, StrokeCap.Round)
            drawLine(col, Offset(r, t), Offset(r, t + corner), stroke, StrokeCap.Round)
            // Bottom-left
            drawLine(col, Offset(l, b - corner), Offset(l, b), stroke, StrokeCap.Round)
            drawLine(col, Offset(l, b), Offset(l + corner, b), stroke, StrokeCap.Round)
            // Bottom-right
            drawLine(col, Offset(r - corner, b), Offset(r, b), stroke, StrokeCap.Round)
            drawLine(col, Offset(r, b), Offset(r, b - corner), stroke, StrokeCap.Round)
        }
    }
}

private class ZxingQrAnalyzer(
    private val onDecoded: (String) -> Unit,
) : ImageAnalysis.Analyzer {

    private val reader = MultiFormatReader().apply {
        setHints(
            mapOf(
                DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
                DecodeHintType.TRY_HARDER to true,
            ),
        )
    }

    override fun analyze(image: ImageProxy) {
        try {
            val plane = image.planes.firstOrNull() ?: return
            val w = image.width
            val h = image.height
            val rowStride = plane.rowStride
            val buffer = plane.buffer
            val bytes = ByteArray(w * h)
            if (rowStride == w) {
                buffer.get(bytes, 0, bytes.size)
            } else {
                val rowBuf = ByteArray(rowStride)
                for (y in 0 until h) {
                    val toRead = minOf(rowStride, buffer.remaining())
                    buffer.get(rowBuf, 0, toRead)
                    System.arraycopy(rowBuf, 0, bytes, y * w, w)
                }
            }

            val source = PlanarYUVLuminanceSource(bytes, w, h, 0, 0, w, h, false)
            val result = tryDecode(source) ?: tryDecode(source.invert())
            if (result != null && result.text.isNotBlank()) {
                onDecoded(result.text.trim())
            }
        } catch (_: Throwable) {
            // Frame had no readable QR code
        } finally {
            image.close()
        }
    }

    private fun tryDecode(source: com.google.zxing.LuminanceSource): com.google.zxing.Result? {
        return try {
            reader.decodeWithState(BinaryBitmap(HybridBinarizer(source)))
        } catch (_: Throwable) {
            try {
                reader.decodeWithState(BinaryBitmap(GlobalHistogramBinarizer(source)))
            } catch (_: Throwable) {
                null
            }
        } finally {
            reader.reset()
        }
    }
}

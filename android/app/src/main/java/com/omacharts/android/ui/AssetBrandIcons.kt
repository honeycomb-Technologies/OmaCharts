package com.omacharts.android.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.Typeface
import android.util.LruCache
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.R
import com.omacharts.android.data.parseHexColor
import com.omacharts.android.nativebridge.OmaCoreBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.util.Collections

private val imageBitmapMemCache = LruCache<String, ImageBitmap>(128)
private val widgetBitmapMemCache = LruCache<String, Bitmap>(64)
private val widgetMonogramMemCache = LruCache<String, Bitmap>(64)
private val attemptedPrefetchSlugs: MutableSet<String> = Collections.synchronizedSet(HashSet())

/** Computes the local logo cache directory directly without triggering [OmaCoreBridge] class init. */
private fun localLogoDir(context: Context): File =
    File(File(context.filesDir, "omacharts"), "logos")

private fun decodeBoundedBitmap(path: String, maxSizePx: Int): Bitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null

    var sample = 1
    while (bounds.outWidth / (sample * 2) >= maxSizePx && bounds.outHeight / (sample * 2) >= maxSizePx) {
        sample *= 2
    }
    val opts = BitmapFactory.Options().apply { inSampleSize = sample }
    val decoded = runCatching { BitmapFactory.decodeFile(path, opts) }.getOrNull() ?: return null
    if (decoded.width <= maxSizePx && decoded.height <= maxSizePx) return decoded
    val scale = maxSizePx.toFloat() / maxOf(decoded.width, decoded.height).toFloat()
    val w = (decoded.width * scale).toInt().coerceAtLeast(1)
    val h = (decoded.height * scale).toInt().coerceAtLeast(1)
    val scaled = Bitmap.createScaledBitmap(decoded, w, h, true)
    if (scaled !== decoded) decoded.recycle()
    return scaled
}

/** Exact mirror of `omacharts_core::logos::logo_slug` for 1:1 on-disk cache lookup. */
fun assetLogoSlug(symbolOrKey: String): String {
    val raw = symbolOrKey
        .substringAfter(":")
        .trim()
        .uppercase()
    if (raw == "GC=F" || raw == "XAU" || raw.startsWith("XAU-") || raw == "GOLD") return "gold"
    if (raw == "SI=F" || raw == "XAG" || raw.startsWith("XAG-") || raw == "SILVER") return "silver"
    if (raw == "^GSPC" || raw == "SP500") return "spy"
    if (raw == "^IXIC" || raw == "NAS100") return "qqq"

    val base = raw
        .substringBefore("-")
        .substringBefore("/")
        .substringBefore("_")
        .removeSuffix("USDT")
        .removeSuffix("USDC")
        .removeSuffix("PERP")
        .removePrefix("^")

    var clean = base.filter { it.isLetterOrDigit() }.lowercase()
    if (clean == "xbt" || clean == "wbtc") clean = "btc"
    else if (clean == "weth") clean = "eth"
    return clean.ifEmpty { "asset" }
}

/** Decodes the cached official brand logo into an [ImageBitmap] (call on [Dispatchers.IO]). */
private fun decodeCachedOfficialImageBitmap(context: Context, slug: String): ImageBitmap? {
    imageBitmapMemCache.get(slug)?.let { return it }
    val file = File(localLogoDir(context), "$slug.png")
    if (!file.isFile || file.length() < 64L) return null
    val bmp = decodeBoundedBitmap(file.absolutePath, 160) ?: return null
    val img = bmp.asImageBitmap()
    imageBitmapMemCache.put(slug, img)
    return img
}

private fun toCircularBitmap(source: Bitmap, targetSizePx: Int): Bitmap {
    val size = targetSizePx.coerceAtLeast(16)
    val square = if (source.width == size && source.height == size) {
        source
    } else {
        Bitmap.createScaledBitmap(source, size, size, true)
    }
    val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(out)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        shader = BitmapShader(square, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    }
    val r = size * 0.5f
    canvas.drawCircle(r, r, r, paint)
    if (square !== source) square.recycle()
    return out
}

/**
 * Loads a Binder-IPC-safe downscaled, circular-clipped (48×48px, ~9 KB max) brand logo
 * for the native Android RemoteViews Home Screen Watchlist Widget.
 */
fun loadWidgetSafeLogoBitmap(context: Context, symbolOrKey: String, maxSizePx: Int = 48): Bitmap? {
    val slug = assetLogoSlug(symbolOrKey)
    val cacheKey = "$slug@$maxSizePx"
    widgetBitmapMemCache.get(cacheKey)?.let { return it }
    val file = File(localLogoDir(context), "$slug.png")
    if (!file.isFile || file.length() < 64L) return null
    val raw = decodeBoundedBitmap(file.absolutePath, maxSizePx) ?: return null
    val circular = toCircularBitmap(raw, maxSizePx)
    if (circular !== raw) raw.recycle()
    widgetBitmapMemCache.put(cacheKey, circular)
    return circular
}

/** Creates a tiny (~9 KB) cached circular monogram badge for widget tokens without a logo/vector. */
fun createWidgetMonogramBitmap(
    letters: String,
    badgeColorArgb: Int,
    sizePx: Int = 48,
): Bitmap {
    val clean = letters.take(2).uppercase().ifBlank { "?" }
    val key = "$clean:$badgeColorArgb@$sizePx"
    widgetMonogramMemCache.get(key)?.let { return it }
    val size = sizePx.coerceAtLeast(16)
    val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(out)
    val r = size * 0.5f
    val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = badgeColorArgb }
    canvas.drawCircle(r, r, r, bgPaint)
    val txtPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = android.graphics.Color.WHITE
        textAlign = Paint.Align.CENTER
        textSize = size * 0.36f
        typeface = Typeface.DEFAULT_BOLD
    }
    val fm = txtPaint.fontMetrics
    val baseline = r - (fm.ascent + fm.descent) * 0.5f
    canvas.drawText(clean, r, baseline, txtPaint)
    widgetMonogramMemCache.put(key, out)
    return out
}

@DrawableRes
fun resolveAssetDrawable(symbolOrKey: String): Int? {
    val clean = symbolOrKey.substringAfter(":").uppercase().trim()
    val slug = assetLogoSlug(symbolOrKey)
    return when {
        slug == "btc" -> R.drawable.ic_asset_btc
        slug == "ada" -> R.drawable.ic_asset_ada
        slug == "night" || clean.contains("MIDNIGHT") -> R.drawable.ic_asset_night
        slug == "sol" -> R.drawable.ic_asset_sol
        slug == "eth" -> R.drawable.ic_asset_eth
        slug == "xrp" -> R.drawable.ic_asset_xrp
        slug == "sui" -> R.drawable.ic_asset_sui
        slug == "hype" -> R.drawable.ic_asset_hype
        slug == "doge" -> R.drawable.ic_asset_doge
        slug == "link" -> R.drawable.ic_asset_link
        slug == "avax" -> R.drawable.ic_asset_avax
        slug == "ltc" -> R.drawable.ic_asset_ltc
        slug == "bnb" -> R.drawable.ic_asset_bnb
        slug == "dot" -> R.drawable.ic_asset_dot
        slug == "snek" -> R.drawable.ic_asset_snek
        slug == "nvda" -> R.drawable.ic_asset_nvda
        slug == "tsla" -> R.drawable.ic_asset_tsla
        slug == "aapl" -> R.drawable.ic_asset_aapl
        slug == "spy" || slug == "qqq" || slug == "iwm" || slug == "dia" -> R.drawable.ic_asset_spy
        slug == "gold" -> R.drawable.ic_asset_gold
        slug == "silver" -> R.drawable.ic_asset_silver
        clean.endsWith("=X") || slug in setOf("eur", "gbp", "jpy", "chf", "aud", "cad") -> R.drawable.ic_asset_forex
        else -> null
    }
}

/**
 * Renders the cached official brand logo with zero Main-thread disk I/O or JNI blocking:
 * checks RAM cache synchronously, decodes from disk on [Dispatchers.IO], and falls back
 * immediately to vector/monogram icons while fetching missing logos in the background.
 */
@Composable
fun AssetLogo(
    symbolOrKey: String,
    badgeColorHex: String = "#A855F7",
    size: Dp = 32.dp,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val slug = remember(symbolOrKey) { assetLogoSlug(symbolOrKey) }
    var officialImg by remember(slug) { mutableStateOf(imageBitmapMemCache.get(slug)) }

    LaunchedEffect(slug, symbolOrKey) {
        if (officialImg != null) return@LaunchedEffect
        val fromDisk = withContext(Dispatchers.IO) { decodeCachedOfficialImageBitmap(context, slug) }
        if (fromDisk != null) {
            officialImg = fromDisk
            return@LaunchedEffect
        }
        if (attemptedPrefetchSlugs.add(slug)) {
            OmaCoreBridge.prefetchLogos(context, listOf(symbolOrKey))
            val downloaded = withContext(Dispatchers.IO) { decodeCachedOfficialImageBitmap(context, slug) }
            if (downloaded != null) {
                officialImg = downloaded
            }
        }
    }

    val img = officialImg
    if (img != null) {
        Image(
            bitmap = img,
            contentDescription = symbolOrKey,
            contentScale = ContentScale.Crop,
            modifier = modifier
                .size(size)
                .clip(CircleShape),
        )
    } else {
        val resId = resolveAssetDrawable(symbolOrKey)
        if (resId != null) {
            Image(
                painter = painterResource(id = resId),
                contentDescription = symbolOrKey,
                modifier = modifier.size(size),
            )
        } else {
            val letters = symbolOrKey
                .substringAfter(":")
                .substringBefore("-")
                .substringBefore("/")
                .take(2)
                .uppercase()
            Box(
                modifier = modifier
                    .size(size)
                    .clip(CircleShape)
                    .background(Color(parseHexColor(badgeColorHex, 0xFF7E22CE))),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = letters,
                    color = Color.White,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = (size.value * 0.34f).sp,
                )
            }
        }
    }
}

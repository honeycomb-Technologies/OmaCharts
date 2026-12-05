package com.omacharts.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omacharts.android.data.MarketInfoDto
import com.omacharts.android.data.TickerSnapshotDto
import com.omacharts.android.data.formatPrice
import com.omacharts.android.data.formatSignedDelta
import com.omacharts.android.data.formatSignedPct
import com.omacharts.android.nativebridge.OmaCoreBridge
import com.omacharts.android.widget.OmaWatchlistWidget
import com.omacharts.android.widget.WatchlistRefreshWorker
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun WatchlistScreen(
    palette: OmaPalette,
    onOpenChart: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // Hydrate instantly from the shared widget cache so Watchlist renders on frame 0 with zero blank wait
    var tickers by remember {
        mutableStateOf(WatchlistRefreshWorker.readCachedTickers(context))
    }
    var widgetKeys by remember {
        mutableStateOf(tickers.map { it.marketKey })
    }
    var searchQuery by remember { mutableStateOf("") }
    var searchResults by remember { mutableStateOf<List<MarketInfoDto>>(emptyList()) }
    var refreshing by remember { mutableStateOf(false) }

    fun reload(updateWidgetAfter: Boolean = false) {
        scope.launch {
            refreshing = true
            val keys = OmaCoreBridge.loadWidgetTokenKeys(context)
            widgetKeys = keys
            val fresh = OmaCoreBridge.loadWidgetTickers(context)
            if (fresh.isNotEmpty()) {
                tickers = fresh
                WatchlistRefreshWorker.saveCachedTickers(context, fresh)
                OmaWatchlistWidget.pushAll(context, fresh)
            } else if (updateWidgetAfter) {
                OmaWatchlistWidget.pushAll(context)
            }
            if (updateWidgetAfter) {
                WatchlistRefreshWorker.triggerImmediate(context, force = true)
            }
            refreshing = false
        }
    }

    LaunchedEffect(Unit) { reload(updateWidgetAfter = false) }

    LaunchedEffect(searchQuery) {
        val trimmed = searchQuery.trim()
        if (trimmed.length >= 2) {
            delay(260L)
            searchResults = OmaCoreBridge.searchAllMarkets(trimmed)
        } else {
            searchResults = emptyList()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bg),
    ) {
        // Sleek flat TradingView top bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(start = 16.dp, end = 6.dp, top = 10.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Watchlist",
                color = palette.text,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = { reload(updateWidgetAfter = true) }) {
                Icon(
                    imageVector = Icons.Outlined.Refresh,
                    contentDescription = "Refresh",
                    tint = if (refreshing) palette.accent else palette.textMuted,
                    modifier = Modifier.size(25.dp),
                )
            }
        }

        // Clean borderless inline search field (seamless surface continuation — zero bg seam!)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.surface)
                .padding(start = 14.dp, end = 14.dp, top = 2.dp, bottom = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .widthIn(max = 720.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(palette.surfaceAlt)
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Search,
                    contentDescription = null,
                    tint = palette.textMuted,
                    modifier = Modifier.size(20.dp),
                )
                Spacer(Modifier.width(10.dp))
                Box(modifier = Modifier.weight(1f)) {
                    if (searchQuery.isEmpty()) {
                        Text(
                            text = "Search symbol (BTC, NIGHT, NVDA, SPY…)",
                            color = palette.textMuted,
                            fontSize = 14.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = searchQuery,
                        onValueChange = { searchQuery = it },
                        singleLine = true,
                        textStyle = TextStyle(color = palette.text, fontSize = 15.sp),
                        cursorBrush = SolidColor(palette.accent),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (searchQuery.isNotEmpty()) {
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { searchQuery = "" },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Close,
                            contentDescription = "Clear",
                            tint = palette.textMuted,
                            modifier = Modifier.size(19.dp),
                        )
                    }
                }
            }
        }

        HorizontalDivider(color = palette.border, thickness = 0.5.dp)

        if (searchQuery.trim().length == 1) {
            Box(
                modifier = Modifier.fillMaxSize().padding(32.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                Text(
                    text = "Type at least 2 characters to search global markets",
                    color = palette.textMuted,
                    fontSize = 13.5.sp,
                )
            }
        } else if (searchQuery.trim().length >= 2) {
            Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .widthIn(max = 720.dp)
                        .padding(horizontal = 16.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "SYMBOLS (${searchResults.size})",
                        color = palette.textMuted,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = 0.6.sp,
                    )
                }
            }
            HorizontalDivider(color = palette.border, thickness = 0.5.dp)

            if (searchResults.isEmpty()) {
                Box(
                    modifier = Modifier.fillMaxSize().padding(32.dp),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    Text(
                        text = "No markets matching \"${searchQuery.trim()}\"",
                        color = palette.textMuted,
                        fontSize = 14.sp,
                    )
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    items(searchResults, key = { it.marketKey }) { m ->
                        val pinned = widgetKeys.contains(m.marketKey)
                        Column(modifier = Modifier.fillMaxWidth().widthIn(max = 720.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onOpenChart(m.marketKey) }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                AssetLogo(
                                    symbolOrKey = m.marketKey,
                                    badgeColorHex = m.badgeColor,
                                    size = 38.dp,
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = m.symbol,
                                        color = palette.text,
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 15.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${m.displayName.substringBefore("(").trim()} · ${m.provider.uppercase()}",
                                        color = palette.textMuted,
                                        fontSize = 12.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                IconButton(
                                    onClick = {
                                        scope.launch {
                                            val next = if (pinned) widgetKeys.filterNot { it == m.marketKey } else widgetKeys + m.marketKey
                                            widgetKeys = next
                                            OmaCoreBridge.saveWidgetTokens(context, next)
                                            val fresh = OmaCoreBridge.loadWidgetTickers(context)
                                            if (fresh.isNotEmpty()) {
                                                tickers = fresh
                                                WatchlistRefreshWorker.saveCachedTickers(context, fresh)
                                            }
                                            WatchlistRefreshWorker.triggerImmediate(context, force = true)
                                        }
                                    },
                                ) {
                                    Icon(
                                        imageVector = if (pinned) Icons.Filled.Star else Icons.Outlined.StarOutline,
                                        contentDescription = "Pin to watchlist",
                                        tint = if (pinned) palette.accent else palette.textMuted,
                                        modifier = Modifier.size(23.dp),
                                    )
                                }
                            }
                            HorizontalDivider(
                                color = palette.border.copy(alpha = 0.5f),
                                thickness = 0.5.dp,
                                modifier = Modifier.padding(start = 66.dp),
                            )
                        }
                    }
                }
            }
        } else {
            Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .widthIn(max = 720.dp)
                        .padding(start = 16.dp, end = 54.dp, top = 9.dp, bottom = 9.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "MARKET",
                        color = palette.textMuted,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = 0.7.sp,
                    )
                    Text(
                        text = "LAST / 24H",
                        color = palette.textMuted,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = 0.7.sp,
                    )
                }
            }
            HorizontalDivider(color = palette.border, thickness = 0.5.dp)

            if (tickers.isEmpty()) {
                Box(
                    modifier = Modifier.fillMaxSize().padding(32.dp),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    Text(
                        text = if (refreshing) "Loading live markets…" else "Search above to pin markets to your watchlist",
                        color = palette.textMuted,
                        fontSize = 14.sp,
                    )
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    items(tickers, key = { it.marketKey }) { item ->
                        val up = item.changePct24h >= 0.0
                        val deltaCol = if (up) palette.up else palette.down
                        Column(modifier = Modifier.fillMaxWidth().widthIn(max = 720.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onOpenChart(item.marketKey) }
                                    .padding(start = 16.dp, end = 4.dp, top = 12.dp, bottom = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                AssetLogo(
                                    symbolOrKey = item.marketKey,
                                    badgeColorHex = item.badgeColor,
                                    size = 38.dp,
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = item.symbol,
                                        color = palette.text,
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 15.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = item.displayName.substringBefore("(").trim().ifBlank { item.provider.uppercase() },
                                        color = palette.textMuted,
                                        fontSize = 12.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Column(horizontalAlignment = Alignment.End) {
                                    Text(
                                        text = formatPrice(item.lastPrice, item.priceDecimals),
                                        color = palette.text,
                                        style = TNUM_STYLE,
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 15.5.sp,
                                        maxLines = 1,
                                    )
                                    Spacer(Modifier.height(3.dp))
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Text(
                                            text = formatSignedDelta(item.change24h, item.priceDecimals),
                                            color = palette.textMuted,
                                            style = TNUM_STYLE,
                                            fontSize = 12.sp,
                                            maxLines = 1,
                                        )
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(6.dp))
                                                .background(deltaCol.copy(alpha = 0.16f))
                                                .padding(horizontal = 7.dp, vertical = 2.dp),
                                        ) {
                                            Text(
                                                text = formatSignedPct(item.changePct24h),
                                                color = deltaCol,
                                                style = TNUM_STYLE,
                                                fontWeight = FontWeight.SemiBold,
                                                fontSize = 12.sp,
                                                maxLines = 1,
                                            )
                                        }
                                    }
                                }
                                IconButton(
                                    onClick = {
                                        scope.launch {
                                            val next = widgetKeys.filterNot { it == item.marketKey }
                                            widgetKeys = next
                                            OmaCoreBridge.saveWidgetTokens(context, next)
                                            val fresh = OmaCoreBridge.loadWidgetTickers(context)
                                            tickers = fresh
                                            WatchlistRefreshWorker.saveCachedTickers(context, fresh)
                                            WatchlistRefreshWorker.triggerImmediate(context, force = true)
                                        }
                                    },
                                ) {
                                    Icon(
                                        imageVector = Icons.Filled.Star,
                                        contentDescription = "Unpin",
                                        tint = palette.accent,
                                        modifier = Modifier.size(21.dp),
                                    )
                                }
                            }
                            HorizontalDivider(
                                color = palette.border.copy(alpha = 0.5f),
                                thickness = 0.5.dp,
                                modifier = Modifier.padding(start = 66.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

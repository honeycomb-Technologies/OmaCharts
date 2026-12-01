# OmaCharts

Free, native GPU-accelerated charting terminal for **Omarchy / Arch Linux** (powered by **Rust + [Rune](https://github.com/anomalyco/rune)**) with a companion **Android Jetpack Compose app + Live Home Screen Watchlist Widget** — maintained by **[Honeycomb Technologies](https://honeycomb.tech)**.

Zero subscriptions. Zero Electron. Zero WebViews. Zero shared proxy bottlenecks — every user streams market data directly from their own device across **9 free keyless providers**, persists drawings, alarms, and workspaces locally in **SQLite (WAL)**, and syncs directly between Desktop and Android over **LAN or Tailscale** via QR code.

---

## Features

- **Native GPU Rendering (Rune + Vulkan/Wayland)**: Crisp 60/120fps candlesticks (**Standard**, **Heikin Ashi**, **Hollow**, and **Line** chart styles), authentic brand asset logos, vector indicators, antialiased fills, Hyprland corner rounding (`decoration:rounding`), and customizable themes: **Lavender Plum** (default), **Omarchy Sync** (live `colors.toml` dark & light auto-reload), **Classic Dark**, **Classic Light**, plus custom `#RRGGBB` overrides.
- **9 Free Keyless Multi-Market Data Streams** (client-direct per user):
  - **Strike Finance** (Cardano Perpetuals — `ADA`, `BTC`, `NIGHT`, `SOL`, etc. with 1s live NDJSON WebSocket + `MARK | LAST | IDX` switcher)
  - **OKX** (global perpetual volume fusion for smooth VRVP + direct markets)
  - **Hyperliquid**, **Kraken**, **Coinbase**, **KuCoin**, **dYdX v4**
  - **GeckoTerminal DEXs** (Cardano Minswap/SundaeSwap, Solana, Base, Arbitrum, Ethereum pools)
  - **Yahoo Finance v8** (Global Stocks, ETFs, Indices, Forex, Gold/Silver/Oil Commodities)
- **TradingView-Grade Alarms on Price, Drawing Lines & Indicators**:
  - Arm alarms directly on **Price levels**, **any Drawing Line or Shape** (sloped Trendlines with live time interpolation, Rays, Extended Lines, H-Lines, Parallel Channels Upper/Lower/Midline, Fibonacci Ratios, Rectangles, Long/Short R:R Target/Stop/Entry), and **Indicators** (`Price × EMA`, `EMA Fast/Slow Cross`, `VRVP POC/VAH/VAL`, `VMC Cipher B Signals & Divergences`, `VMC Oscillators`, `Stoch %K/%D Cross`, `RSI Threshold`, `Supertrend Flip`).
  - Native desktop notifications (`notify-send`) + synthesized PipeWire chimes (`pw-play`/`paplay`), native Android notifications + background alarm evaluation, optional **Discord / Slack / JSON webhooks**, and persistent trigger history synced via SQLite.
- **TradingView-Parity Indicators (18 Built-In)**:
  - **EMAs & SMAs**: Default **50 EMA (Red)** & **200 EMA (White)** + unlimited custom periods with right-axis tags.
  - **VRVP**: Default **24 rows** with TradingView's **Number of Rows** & **Ticks Per Row** modes, world-anchored tick-quantized bins (no shimmering/shifting while panning), 2-row **Value Area (`VAH`/`VAL`)**, vivid **Red POC line**, and **FRVP** fixed-range drawing tool.
  - **VMC Cipher B + Divergences**, plus **Bollinger Bands**, **Session VWAP**, **Supertrend**, **Ichimoku Cloud**, **Parabolic SAR**, **Keltner Channels**, **RSI**, **MACD**, **Stoch RSI**, **Squeeze Momentum**, **ATR**, **ADX**, and **CVD**.
- **Chronological Starred & Custom Timeframes**: Collapsible `MINUTES` / `HOURS` / `DAYS` picker with star/unstar pinning to the top bar, unlimited custom intervals (`2m`, `7m`, `23m`, `48m`, `3h`, `2d`) automatically interleaved chronologically, and infinite historical scroll-back.
- **Full 15-Tool Drawing Suite + Condensed Floating Edit Bar & HSV Color Wheel**:
  - Trendline, Ray, Extended, H-Line, H-Ray, V-Line, Parallel Channel, Fibonacci Retracement (`0.618–0.65` Golden Pocket), Rectangle, Long/Short R:R Position with leverage PnL, FRVP, Measure, Brush, and Text Annotation.
  - Condensed TradingView floating edit bar with an interactive **popout HSV Color Wheel + Brightness Slider**, compact stroke width & line style popovers, and a **one-tap Bell button** to set an alarm directly on any line or drawing.
- **Direct QR-Only Desktop ↔ Android Sync & Barless Home Screen Watchlist Widget**:
  - Scan the Desktop HMAC-SHA256 QR pairing code directly inside OmaCharts Android (`Menu → Desktop Sync` with built-in CameraX + ZXing scanner) to sync drawings, alarms, indicators, and widget tokens over LAN or Tailscale.
  - Clean, barless, foldable-safe native `RemoteViews` Android Home Screen Watchlist Widget (synchronous redraw on fold/unfold & unlock, live background refresh every 3 minutes) with one-tap deep-linking straight to mobile charts.

---

## Quick Start (Arch Linux / Omarchy)

### Build & Run Locally
```bash
./bin/test          # Run Rust core & live HTTP/HMAC sync tests
./bin/build         # Compile release binary -> target/release/omacharts
./target/release/omacharts
```

### Install Locally as an Arch Package (Adds to `Super + Space` Launcher)
```bash
./bin/install       # Builds via makepkg -fsi using packaging/aur/PKGBUILD.local
```

### AUR Distribution
- Source package: [`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD) (`omacharts`)
- Prebuilt binary package: [`packaging/aur/PKGBUILD-bin`](packaging/aur/PKGBUILD-bin) (`omacharts-bin`)

### Build Android APK + Home Screen Widget
```bash
./bin/build-android # Cross-compiles Rust FFI (.so) for arm64-v8a & x86_64 and builds debug APK
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Global symbol search across all 9 providers |
| `Alt+T` / `Alt+H` / `Alt+R` | Trendline / Horizontal Line / Ray |
| `Alt+F` / `Alt+B` / `Alt+V` | Fib Retracement / Rectangle / FRVP |
| `Alt+L` / `Alt+S` | Long R:R / Short R:R Position tool |
| `H` | Toggle Heikin Ashi candles |
| `M` | Cycle OHLC Magnet (`Weak` / `Strong` / `Off`) |
| `L` | Toggle Logarithmic price scale |
| `A` / Double-click chart | Auto-fit viewport |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo drawing |
| `Delete` / `Esc` | Delete selected drawing / Cancel active tool |

---

## Architecture

```
OmaCharts/
├── crates/
│   ├── omacharts-core/        # Shared Rust engine: 9 providers, VRVP, VMC Cipher B, SQLite WAL, HMAC sync
│   ├── omacharts-desktop/     # Native Rune GPU desktop app (Vulkan/Wayland + Omarchy live theme)
│   └── omacharts-mobile-ffi/  # Rust JNI cdylib (libomacharts_mobile.so) for Android arm64-v8a & x86_64
├── android/                   # Kotlin + Jetpack Compose + Native RemoteViews Watchlist Widget + WorkManager
├── packaging/aur/             # PKGBUILD, PKGBUILD-bin, PKGBUILD.local, .desktop, SVG icon
└── bin/                       # build, test, install, build-android
```

## License

MIT — see [`LICENSE`](LICENSE).

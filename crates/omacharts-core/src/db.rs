use crate::alerts::{
    AlertCrossingCondition, AlertFrequency, AlertSoundKind, AlertStatus, AlertTarget,
    AlertTriggerLog,
};
use crate::drawings::Drawing;
use crate::indicators::IndicatorConfig;
use crate::types::{Candle, CandleStyle, DEFAULT_PINNED_TIMEFRAMES, StrikePriceType};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutMode {
    #[default]
    Single,
    SplitH,
    SplitV,
    Quad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    #[default]
    Omarchy,
    ClassicDark,
    ClassicLight,
    LavenderPlum,
}

impl ThemePreset {
    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::Omarchy => "Omarchy Sync",
            ThemePreset::ClassicDark => "Classic Dark",
            ThemePreset::ClassicLight => "Classic Light",
            ThemePreset::LavenderPlum => "Lavender Plum",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ThemeConfig {
    #[serde(default)]
    pub preset: ThemePreset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_bg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_bull: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_bear: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_vrvp_up: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_vrvp_down: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_poc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileState {
    pub id: String,
    pub market_key: String,
    pub timeframe: String,
    pub strike_price_type: StrikePriceType,
    pub log_scale: bool,
    #[serde(default)]
    pub candle_style: CandleStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub layout: LayoutMode,
    pub active_tile_id: String,
    pub tiles: Vec<TileState>,
    pub indicators: IndicatorConfig,
    pub pinned_timeframes: Vec<String>,
    pub custom_timeframes: Vec<String>,
    pub show_watchlist: bool,
    #[serde(default)]
    pub theme: ThemeConfig,
    pub updated_at: i64,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self {
            layout: LayoutMode::Single,
            active_tile_id: "tile-1".into(),
            tiles: vec![
                TileState {
                    id: "tile-1".into(),
                    market_key: "strike:ADA-USD".into(),
                    timeframe: "15m".into(),
                    strike_price_type: StrikePriceType::Mark,
                    log_scale: false,
                    candle_style: CandleStyle::Candles,
                },
                TileState {
                    id: "tile-2".into(),
                    market_key: "strike:BTC-USD".into(),
                    timeframe: "15m".into(),
                    strike_price_type: StrikePriceType::Mark,
                    log_scale: false,
                    candle_style: CandleStyle::Candles,
                },
                TileState {
                    id: "tile-3".into(),
                    market_key: "strike:NIGHT-USD".into(),
                    timeframe: "3m".into(),
                    strike_price_type: StrikePriceType::Mark,
                    log_scale: false,
                    candle_style: CandleStyle::Candles,
                },
                TileState {
                    id: "tile-4".into(),
                    market_key: "strike:SOL-USD".into(),
                    timeframe: "15m".into(),
                    strike_price_type: StrikePriceType::Mark,
                    log_scale: false,
                    candle_style: CandleStyle::Candles,
                },
            ],
            indicators: IndicatorConfig::default(),
            pinned_timeframes: DEFAULT_PINNED_TIMEFRAMES
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            custom_timeframes: Vec::new(),
            show_watchlist: true,
            theme: ThemeConfig::default(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchlistEntry {
    pub list_name: String,
    pub market_key: String,
    pub position: i32,
    pub updated_at: i64,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlertCondition {
    Above,
    Below,
    Cross,
}

fn default_alert_tf() -> String {
    "15m".to_string()
}

fn default_alert_cooldown() -> i64 {
    60
}

fn default_alert_color() -> String {
    "#F59E0B".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceAlert {
    pub id: String,
    pub market_key: String,
    pub condition: AlertCondition,
    pub target_price: f64,
    pub note: String,
    pub enabled: bool,
    pub triggered_at: Option<i64>,
    pub updated_at: i64,
    #[serde(default)]
    pub deleted: bool,
    // Extended TradingView line + indicator alarm fields (all serde-defaulted for full DB compatibility)
    #[serde(default = "default_alert_tf")]
    pub timeframe: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<AlertTarget>,
    #[serde(default)]
    pub frequency: AlertFrequency,
    #[serde(default = "default_alert_cooldown")]
    pub cooldown_sec: i64,
    #[serde(default)]
    pub status: AlertStatus,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub sound: AlertSoundKind,
    #[serde(default = "default_true")]
    pub desktop_notify: bool,
    #[serde(default)]
    pub webhook_url: String,
    #[serde(default = "default_alert_color")]
    pub color: String,
    #[serde(default)]
    pub trigger_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_trigger_price: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_trigger_bar_time: Option<i64>,
}

impl PriceAlert {
    pub fn new_with_target(
        id: String,
        market_key: String,
        timeframe: String,
        target: AlertTarget,
        frequency: AlertFrequency,
    ) -> Self {
        let (condition, target_price) = match &target {
            AlertTarget::Price { price, condition } => (condition.to_legacy(), *price),
            AlertTarget::Drawing { condition, .. }
            | AlertTarget::EmaPrice { condition, .. }
            | AlertTarget::EmaCross { condition, .. }
            | AlertTarget::Vrvp { condition, .. }
            | AlertTarget::VmcOsc { condition, .. }
            | AlertTarget::VmcStochCross { condition }
            | AlertTarget::RsiThreshold { condition, .. } => (condition.to_legacy(), 0.0),
            AlertTarget::VmcSignal { .. } | AlertTarget::SupertrendFlip { .. } => {
                (AlertCondition::Cross, 0.0)
            }
        };
        let now = chrono::Utc::now().timestamp();
        Self {
            id,
            market_key,
            condition,
            target_price,
            note: String::new(),
            enabled: true,
            triggered_at: None,
            updated_at: now,
            deleted: false,
            timeframe,
            target: Some(target),
            frequency,
            cooldown_sec: 60,
            status: AlertStatus::Active,
            name: String::new(),
            sound: AlertSoundKind::Chime,
            desktop_notify: true,
            webhook_url: String::new(),
            color: "#F59E0B".to_string(),
            trigger_count: 0,
            last_trigger_price: None,
            last_trigger_bar_time: None,
        }
    }

    pub fn effective_target(&self) -> AlertTarget {
        if let Some(t) = &self.target {
            t.clone()
        } else {
            AlertTarget::Price {
                price: self.target_price,
                condition: AlertCrossingCondition::from_legacy(self.condition),
            }
        }
    }

    pub fn effective_status(&self) -> AlertStatus {
        if !self.enabled && self.status == AlertStatus::Active {
            AlertStatus::Paused
        } else {
            self.status
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncDelta {
    pub server_time: i64,
    pub drawings: Vec<Drawing>,
    pub watchlist_entries: Vec<WatchlistEntry>,
    pub alerts: Vec<PriceAlert>,
    pub workspace: Option<WorkspaceState>,
}

pub fn default_db_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("omacharts").join("omacharts.db")
}

pub struct OmaDb {
    conn: Connection,
}

impl OmaDb {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), DbError> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -16000;
            ",
        )?;

        const SCHEMA_VERSION: i32 = 2;
        let user_ver: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap_or(0);
        if user_ver >= SCHEMA_VERSION {
            return Ok(());
        }

        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS drawings (
                id          TEXT PRIMARY KEY,
                market_key  TEXT NOT NULL,
                payload     TEXT NOT NULL,
                updated_at  INTEGER NOT NULL,
                deleted     INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_drawings_market ON drawings(market_key, deleted);
            CREATE INDEX IF NOT EXISTS idx_drawings_updated ON drawings(updated_at);

            CREATE TABLE IF NOT EXISTS kv_state (
                key         TEXT PRIMARY KEY,
                value       TEXT NOT NULL,
                updated_at  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS watchlist_items (
                list_name   TEXT NOT NULL,
                market_key  TEXT NOT NULL,
                position    INTEGER NOT NULL DEFAULT 0,
                updated_at  INTEGER NOT NULL,
                deleted     INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (list_name, market_key)
            );

            CREATE TABLE IF NOT EXISTS price_alerts (
                id           TEXT PRIMARY KEY,
                market_key   TEXT NOT NULL,
                payload      TEXT NOT NULL,
                updated_at   INTEGER NOT NULL,
                deleted      INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_alerts_market ON price_alerts(market_key, deleted);

            CREATE TABLE IF NOT EXISTS alert_logs (
                id           TEXT PRIMARY KEY,
                market_key   TEXT NOT NULL,
                payload      TEXT NOT NULL,
                triggered_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_alert_logs_time ON alert_logs(triggered_at DESC);

            CREATE TABLE IF NOT EXISTS candle_cache (
                market_key       TEXT NOT NULL,
                interval         TEXT NOT NULL,
                time             INTEGER NOT NULL,
                open             REAL NOT NULL,
                high             REAL NOT NULL,
                low              REAL NOT NULL,
                close            REAL NOT NULL,
                volume           REAL NOT NULL,
                quote_volume     REAL NOT NULL,
                taker_buy_volume REAL NOT NULL,
                trades           INTEGER NOT NULL,
                global_volume    REAL,
                PRIMARY KEY (market_key, interval, time)
            );
            ",
        )?;

        // Seed default core & Android widget watchlists on first run
        let count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM watchlist_items", [], |r| r.get(0))?;
        if count == 0 {
            let now = chrono::Utc::now().timestamp();
            let defaults = [
                ("core", "strike:ADA-USD", 0),
                ("core", "strike:BTC-USD", 1),
                ("core", "strike:NIGHT-USD", 2),
                ("core", "strike:SOL-USD", 3),
                ("core", "yahoo:NVDA", 4),
                ("core", "yahoo:SPY", 5),
                ("core", "yahoo:GC=F", 6),
                ("widget", "strike:BTC-USD", 0),
                ("widget", "strike:ADA-USD", 1),
                ("widget", "strike:NIGHT-USD", 2),
                ("widget", "strike:SOL-USD", 3),
            ];
            let tx = self.conn.unchecked_transaction()?;
            for (list, key, pos) in defaults {
                self.upsert_watchlist_entry(&WatchlistEntry {
                    list_name: list.into(),
                    market_key: key.into(),
                    position: pos,
                    updated_at: now,
                    deleted: false,
                })?;
            }
            tx.commit()?;
        }

        self.conn
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        Ok(())
    }

    // ==================== WORKSPACE & KV ====================

    pub fn load_workspace(&self) -> Result<WorkspaceState, DbError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM kv_state WHERE key = 'workspace'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(s) => {
                let mut ws: WorkspaceState = serde_json::from_str(&s)?;
                let mut migrated = false;
                if !ws.indicators.vrvp.rows_v2 {
                    ws.indicators.vrvp.rows_v2 = true;
                    if ws.indicators.vrvp.row_count <= 70 {
                        ws.indicators.vrvp.row_count = 240;
                    }
                    migrated = true;
                }
                if !ws.indicators.vrvp.rows_v3 {
                    ws.indicators.vrvp.rows_v3 = true;
                    if ws.indicators.vrvp.row_count <= 70 {
                        ws.indicators.vrvp.row_count = 240;
                    }
                    ws.indicators.show_countdown = true;
                    migrated = true;
                }
                if migrated {
                    let _ = self.save_workspace(&ws);
                }
                Ok(ws)
            }
            None => Ok(WorkspaceState::default()),
        }
    }

    pub fn save_workspace(&self, ws: &WorkspaceState) -> Result<(), DbError> {
        let json = serde_json::to_string(ws)?;
        self.conn.execute(
            "INSERT INTO kv_state (key, value, updated_at) VALUES ('workspace', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![json, ws.updated_at],
        )?;
        Ok(())
    }

    pub fn get_kv(&self, key: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM kv_state WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_kv(&self, key: &str, value: &str) -> Result<(), DbError> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT INTO kv_state (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now],
        )?;
        Ok(())
    }

    // ==================== DRAWINGS ====================

    pub fn upsert_drawing(&self, drawing: &Drawing) -> Result<(), DbError> {
        let json = serde_json::to_string(drawing)?;
        self.conn.execute(
            "INSERT INTO drawings (id, market_key, payload, updated_at, deleted)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                market_key = excluded.market_key,
                payload = excluded.payload,
                updated_at = excluded.updated_at,
                deleted = excluded.deleted
             WHERE excluded.updated_at >= drawings.updated_at",
            params![
                drawing.id,
                drawing.market_key,
                json,
                drawing.updated_at,
                if drawing.deleted { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn soft_delete_drawing(&self, id: &str) -> Result<(), DbError> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE drawings SET deleted = 1, updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    pub fn clear_drawings_for_market(&self, market_key: &str) -> Result<(), DbError> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE drawings SET deleted = 1, updated_at = ?2 WHERE market_key = ?1 AND deleted = 0",
            params![market_key, now],
        )?;
        Ok(())
    }

    pub fn load_drawings(&self, market_key: &str) -> Result<Vec<Drawing>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT payload FROM drawings WHERE market_key = ?1 AND deleted = 0 ORDER BY updated_at ASC",
        )?;
        let rows = stmt.query_map(params![market_key], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            let s = row?;
            if let Ok(d) = serde_json::from_str::<Drawing>(&s) {
                out.push(d);
            }
        }
        Ok(out)
    }

    // ==================== WATCHLISTS ====================

    pub fn upsert_watchlist_entry(&self, entry: &WatchlistEntry) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO watchlist_items (list_name, market_key, position, updated_at, deleted)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(list_name, market_key) DO UPDATE SET
                position = excluded.position,
                updated_at = excluded.updated_at,
                deleted = excluded.deleted
             WHERE excluded.updated_at >= watchlist_items.updated_at",
            params![
                entry.list_name,
                entry.market_key,
                entry.position,
                entry.updated_at,
                if entry.deleted { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn load_watchlist(&self, list_name: &str) -> Result<Vec<WatchlistEntry>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT list_name, market_key, position, updated_at, deleted
             FROM watchlist_items
             WHERE list_name = ?1 AND deleted = 0
             ORDER BY position ASC, market_key ASC",
        )?;
        let rows = stmt.query_map(params![list_name], |r| {
            Ok(WatchlistEntry {
                list_name: r.get(0)?,
                market_key: r.get(1)?,
                position: r.get(2)?,
                updated_at: r.get(3)?,
                deleted: r.get::<_, i64>(4)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn replace_watchlist(
        &self,
        list_name: &str,
        market_keys: &[String],
    ) -> Result<(), DbError> {
        let now = chrono::Utc::now().timestamp();
        let existing = self.load_watchlist(list_name)?;
        let tx = self.conn.unchecked_transaction()?;
        for mut item in existing {
            item.deleted = true;
            item.updated_at = now;
            self.upsert_watchlist_entry(&item)?;
        }
        for (idx, k) in market_keys.iter().enumerate() {
            let trimmed = k.trim();
            if trimmed.is_empty() {
                continue;
            }
            self.upsert_watchlist_entry(&WatchlistEntry {
                list_name: list_name.to_string(),
                market_key: trimmed.to_string(),
                position: idx as i32,
                updated_at: now,
                deleted: false,
            })?;
        }
        tx.commit()?;
        Ok(())
    }

    // ==================== ALERTS ====================

    pub fn upsert_alert(&self, alert: &PriceAlert) -> Result<(), DbError> {
        let json = serde_json::to_string(alert)?;
        self.conn.execute(
            "INSERT INTO price_alerts (id, market_key, payload, updated_at, deleted)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                market_key = excluded.market_key,
                payload = excluded.payload,
                updated_at = excluded.updated_at,
                deleted = excluded.deleted
             WHERE excluded.updated_at >= price_alerts.updated_at",
            params![
                alert.id,
                alert.market_key,
                json,
                alert.updated_at,
                if alert.deleted { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn load_active_alerts(&self) -> Result<Vec<PriceAlert>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT payload FROM price_alerts WHERE deleted = 0 ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(a) = serde_json::from_str::<PriceAlert>(&row?) {
                out.push(a);
            }
        }
        Ok(out)
    }

    pub fn load_active_alerts_for_market(&self, market_key: &str) -> Result<Vec<PriceAlert>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT payload FROM price_alerts WHERE market_key = ?1 AND deleted = 0 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![market_key], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(a) = serde_json::from_str::<PriceAlert>(&row?) {
                out.push(a);
            }
        }
        Ok(out)
    }

    pub fn soft_delete_alert(&self, id: &str) -> Result<(), DbError> {
        let now = chrono::Utc::now().timestamp();
        let existing: Option<String> = self
            .conn
            .query_row(
                "SELECT payload FROM price_alerts WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .ok();
        if let Some(raw) = existing
            && let Ok(mut a) = serde_json::from_str::<PriceAlert>(&raw)
        {
            a.deleted = true;
            a.enabled = false;
            a.updated_at = now;
            return self.upsert_alert(&a);
        }
        self.conn.execute(
            "UPDATE price_alerts SET deleted = 1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn insert_alert_log(&self, log: &AlertTriggerLog) -> Result<(), DbError> {
        let json = serde_json::to_string(log)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO alert_logs (id, market_key, payload, triggered_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![log.id, log.market_key, json, log.triggered_at],
        )?;
        Ok(())
    }

    pub fn load_alert_logs(&self, limit: usize) -> Result<Vec<AlertTriggerLog>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT payload FROM alert_logs ORDER BY triggered_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(l) = serde_json::from_str::<AlertTriggerLog>(&row?) {
                out.push(l);
            }
        }
        Ok(out)
    }

    pub fn clear_alert_logs(&self) -> Result<(), DbError> {
        self.conn.execute("DELETE FROM alert_logs", [])?;
        Ok(())
    }

    // ==================== LOCAL CANDLE CACHE ====================

    pub fn cache_candles(
        &mut self,
        market_key: &str,
        interval: &str,
        candles: &[Candle],
    ) -> Result<(), DbError> {
        if candles.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO candle_cache
                    (market_key, interval, time, open, high, low, close, volume, quote_volume, taker_buy_volume, trades, global_volume)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(market_key, interval, time) DO UPDATE SET
                    open = excluded.open,
                    high = excluded.high,
                    low = excluded.low,
                    close = excluded.close,
                    volume = excluded.volume,
                    quote_volume = excluded.quote_volume,
                    taker_buy_volume = excluded.taker_buy_volume,
                    trades = excluded.trades,
                    global_volume = COALESCE(excluded.global_volume, candle_cache.global_volume)",
            )?;
            for c in candles {
                stmt.execute(params![
                    market_key,
                    interval,
                    c.time,
                    c.open,
                    c.high,
                    c.low,
                    c.close,
                    c.volume,
                    c.quote_volume,
                    c.taker_buy_volume,
                    c.trades as i64,
                    c.global_volume
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Fast index-only check returning `(min_time, max_time, count)` for a cached market+interval.
    pub fn cached_candle_bounds(
        &self,
        market_key: &str,
        interval: &str,
    ) -> Result<Option<(i64, i64, usize)>, DbError> {
        let row: (Option<i64>, Option<i64>, i64) = self.conn.query_row(
            "SELECT MIN(time), MAX(time), COUNT(*) FROM candle_cache WHERE market_key = ?1 AND interval = ?2",
            params![market_key, interval],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        match row {
            (Some(min_t), Some(max_t), cnt) if cnt > 0 => Ok(Some((min_t, max_t, cnt as usize))),
            _ => Ok(None),
        }
    }

    pub fn load_cached_candles(
        &self,
        market_key: &str,
        interval: &str,
        limit: usize,
    ) -> Result<Vec<Candle>, DbError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT time, open, high, low, close, volume, quote_volume, taker_buy_volume, trades, global_volume
             FROM candle_cache
             WHERE market_key = ?1 AND interval = ?2
             ORDER BY time DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![market_key, interval, limit as i64], |r| {
            Ok(Candle {
                time: r.get(0)?,
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                volume: r.get(5)?,
                quote_volume: r.get(6)?,
                taker_buy_volume: r.get(7)?,
                trades: r.get::<_, i64>(8)?.max(0) as u64,
                global_volume: r.get(9)?,
            })
        })?;
        let mut out = Vec::with_capacity(limit.min(4096));
        for row in rows {
            out.push(row?);
        }
        out.reverse();
        Ok(out)
    }

    // ==================== DESKTOP <-> ANDROID DELTA SYNC ====================

    pub fn export_sync_delta(&self, since_ts: i64) -> Result<SyncDelta, DbError> {
        let mut d_stmt = self
            .conn
            .prepare("SELECT payload, deleted FROM drawings WHERE updated_at >= ?1")?;
        let d_rows = d_stmt.query_map(params![since_ts], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0))
        })?;
        let mut drawings = Vec::new();
        for row in d_rows {
            let (raw, deleted) = row?;
            if let Ok(mut d) = serde_json::from_str::<Drawing>(&raw) {
                d.deleted = deleted;
                drawings.push(d);
            }
        }

        let mut w_stmt = self.conn.prepare(
            "SELECT list_name, market_key, position, updated_at, deleted
             FROM watchlist_items WHERE updated_at >= ?1",
        )?;
        let w_rows = w_stmt.query_map(params![since_ts], |r| {
            Ok(WatchlistEntry {
                list_name: r.get(0)?,
                market_key: r.get(1)?,
                position: r.get(2)?,
                updated_at: r.get(3)?,
                deleted: r.get::<_, i64>(4)? != 0,
            })
        })?;
        let mut watchlist_entries = Vec::new();
        for row in w_rows {
            watchlist_entries.push(row?);
        }

        let mut a_stmt = self
            .conn
            .prepare("SELECT payload, deleted FROM price_alerts WHERE updated_at >= ?1")?;
        let a_rows = a_stmt.query_map(params![since_ts], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0))
        })?;
        let mut alerts = Vec::new();
        for row in a_rows {
            let (raw, deleted) = row?;
            if let Ok(mut a) = serde_json::from_str::<PriceAlert>(&raw) {
                a.deleted = deleted;
                alerts.push(a);
            }
        }

        let ws = self.load_workspace()?;
        let workspace = if ws.updated_at >= since_ts {
            Some(ws)
        } else {
            None
        };

        Ok(SyncDelta {
            server_time: chrono::Utc::now().timestamp(),
            drawings,
            watchlist_entries,
            alerts,
            workspace,
        })
    }

    pub fn apply_sync_delta(&self, delta: &SyncDelta) -> Result<(), DbError> {
        let tx = self.conn.unchecked_transaction()?;
        for d in &delta.drawings {
            self.upsert_drawing(d)?;
        }
        for w in &delta.watchlist_entries {
            self.upsert_watchlist_entry(w)?;
        }
        for a in &delta.alerts {
            self.upsert_alert(a)?;
        }
        if let Some(remote_ws) = &delta.workspace {
            let local_ws = self.load_workspace()?;
            if remote_ws.updated_at > local_ws.updated_at {
                self.save_workspace(remote_ws)?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

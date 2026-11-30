use crate::db::{OmaDb, SyncDelta};
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

type HmacSha256 = Hmac<Sha256>;

/// QR-encodable pairing payload shared between Omarchy Desktop and OmaCharts Android over LAN / Tailscale.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingPayload {
    pub app: String,
    pub host: String,
    pub port: u16,
    pub token: String,
    pub device_name: String,
}

impl PairingPayload {
    pub fn to_qr_uri(&self) -> String {
        format!(
            "omacharts://pair?host={}&port={}&token={}&name={}",
            urlencoding::encode(&self.host),
            self.port,
            urlencoding::encode(&self.token),
            urlencoding::encode(&self.device_name),
        )
    }

    pub fn from_qr_uri(uri: &str) -> Option<Self> {
        let rest = uri.strip_prefix("omacharts://pair?")?;
        let mut host = String::new();
        let mut port = 0u16;
        let mut token = String::new();
        let mut device_name = "Omarchy Desktop".to_string();
        for pair in rest.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let val = urlencoding::decode(v).ok()?.into_owned();
                match k {
                    "host" => host = val,
                    "port" => port = val.parse().ok()?,
                    "token" => token = val,
                    "name" => device_name = val,
                    _ => {}
                }
            }
        }
        if host.is_empty() || port == 0 || token.is_empty() {
            return None;
        }
        Some(Self {
            app: "omacharts".into(),
            host,
            port,
            token,
            device_name,
        })
    }
}

pub fn generate_pairing_token() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn sign_payload(token: &str, body: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(token.as_bytes()).expect("HMAC accepts any key size");
    mac.update(body);
    hex::encode(mac.finalize().into_bytes())
}

pub fn verify_signature(token: &str, body: &[u8], sig_hex: &str) -> bool {
    let Ok(sig_bytes) = hex::decode(sig_hex.trim()) else {
        return false;
    };
    let mut mac = HmacSha256::new_from_slice(token.as_bytes()).expect("HMAC accepts any key size");
    mac.update(body);
    mac.verify_slice(&sig_bytes).is_ok()
}

/// Ensures a persistent sync token exists in SQLite and returns it.
pub fn get_or_create_sync_token(db: &OmaDb) -> Result<String, crate::db::DbError> {
    if let Some(existing) = db.get_kv("sync_token")?
        && !existing.is_empty()
    {
        return Ok(existing);
    }
    let tok = generate_pairing_token();
    db.set_kv("sync_token", &tok)?;
    Ok(tok)
}

/// Starts a lightweight authenticated HTTP JSON delta-sync listener on LAN/Tailscale (`0.0.0.0:port`).
/// Supports:
///   - `GET  /v1/health` -> `{"ok":true,"app":"omacharts"}`
///   - `POST /v1/sync` (with header `X-Oma-Sig: <hmac-sha256-hex>`) -> merges client delta, returns server delta!
pub async fn spawn_sync_server(
    db_path: PathBuf,
    token: String,
    bind_addr: SocketAddr,
) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(bind_addr).await?;
    let local_addr = listener.local_addr()?;

    tokio::spawn(async move {
        loop {
            let Ok((stream, _peer)) = listener.accept().await else {
                continue;
            };
            let db_path = db_path.clone();
            let token = token.clone();
            tokio::spawn(async move {
                let _ = handle_conn(stream, db_path, &token).await;
            });
        }
    });

    Ok(local_addr)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncRequest {
    pub since_ts: i64,
    pub delta: SyncDelta,
}

async fn handle_conn(mut stream: TcpStream, db_path: PathBuf, token: &str) -> std::io::Result<()> {
    let mut buf = vec![0u8; 512 * 1024];
    let mut filled = 0usize;

    // Read headers + body (capped at 512KB per delta sync)
    let header_end = loop {
        if filled >= buf.len() {
            return write_http(&mut stream, 413, r#"{"error":"payload too large"}"#).await;
        }
        let n = stream.read(&mut buf[filled..]).await?;
        if n == 0 {
            return Ok(());
        }
        filled += n;
        if let Some(pos) = buf[..filled].windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let header_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_str.lines();
    let req_line = lines.next().unwrap_or_default();
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let mut content_len = 0usize;
    let mut sig = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            if kl == "content-length" {
                content_len = v.trim().parse().unwrap_or(0);
            } else if kl == "x-oma-sig" {
                sig = v.trim().to_string();
            }
        }
    }

    if method == "GET" && path == "/v1/health" {
        return write_http(&mut stream, 200, r#"{"ok":true,"app":"omacharts"}"#).await;
    }

    if method != "POST" || path != "/v1/sync" {
        return write_http(&mut stream, 404, r#"{"error":"not found"}"#).await;
    }

    if header_end + content_len > buf.len() {
        return write_http(&mut stream, 413, r#"{"error":"payload too large"}"#).await;
    }
    while filled < header_end + content_len {
        let n = stream.read(&mut buf[filled..]).await?;
        if n == 0 {
            break;
        }
        filled += n;
    }

    let body = &buf[header_end..header_end + content_len];
    if !verify_signature(token, body, &sig) {
        return write_http(&mut stream, 401, r#"{"error":"invalid signature"}"#).await;
    }

    let Ok(req) = serde_json::from_slice::<SyncRequest>(body) else {
        return write_http(&mut stream, 400, r#"{"error":"invalid json"}"#).await;
    };

    let resp_json = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let db = OmaDb::open(&db_path).map_err(|e| e.to_string())?;
        db.apply_sync_delta(&req.delta).map_err(|e| e.to_string())?;
        let out = db
            .export_sync_delta(req.since_ts)
            .map_err(|e| e.to_string())?;
        serde_json::to_string(&out).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| std::io::Error::other(e.to_string()))?;

    match resp_json {
        Ok(json) => write_http(&mut stream, 200, &json).await,
        Err(err) => {
            let payload = serde_json::json!({ "error": err }).to_string();
            write_http(&mut stream, 500, &payload).await
        }
    }
}

async fn write_http(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await
}

/// Client helper (used by Android app & Desktop peer sync) to perform a bidirectional SQLite delta sync.
pub async fn sync_with_peer(
    client: &reqwest::Client,
    pairing: &PairingPayload,
    db: &OmaDb,
    since_ts: i64,
) -> Result<i64, String> {
    let local_delta = db.export_sync_delta(since_ts).map_err(|e| e.to_string())?;
    let req = SyncRequest {
        since_ts,
        delta: local_delta,
    };
    let body = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
    let sig = sign_payload(&pairing.token, &body);
    let url = format!("http://{}:{}/v1/sync", pairing.host, pairing.port);
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-Oma-Sig", sig)
        .body(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Sync failed: HTTP {}", resp.status()));
    }
    let remote_delta: SyncDelta = resp.json().await.map_err(|e| e.to_string())?;
    db.apply_sync_delta(&remote_delta)
        .map_err(|e| e.to_string())?;
    Ok(remote_delta.server_time)
}

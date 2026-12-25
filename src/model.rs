use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_TCP_PORT: u16 = 42778;
pub const DEFAULT_UDP_PORT: u16 = 42777;
pub const PROTOCOL_VERSION: u32 = 1;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub const ICON_PRESETS: &[(&str, &str)] = &[
    ("pc", "PC"),
    ("laptop", "Portátil"),
    ("phone", "Móvil"),
    ("tablet", "Tablet"),
    ("server", "Servidor"),
    ("sister", "Persona"),
    ("family", "Familia"),
    ("home", "Casa"),
    ("work", "Trabajo"),
    ("gaming", "Gaming"),
    ("tv", "TV"),
    ("star", "Favorito"),
    ("heart", "Corazón"),
    ("box", "Buzón"),
    ("rocket", "Rápido"),
    ("cloud", "Nube"),
    ("music", "Música"),
    ("camera", "Cámara"),
    ("cat", "Gato"),
    ("dog", "Perro"),
    ("coffee", "Café"),
    ("zap", "Rayo"),
    ("shield", "Seguro"),
    ("folder", "Carpeta"),
];

pub fn icon_glyph(icon_key: &str) -> &'static str {
    match icon_key {
        "pc" => "🖥",
        "laptop" => "💻",
        "phone" => "📱",
        "tablet" => "📲",
        "server" => "🗄",
        "sister" => "👤",
        "family" => "👨‍👩‍👧",
        "home" => "🏠",
        "work" => "💼",
        "gaming" => "🎮",
        "tv" => "📺",
        "star" => "⭐",
        "heart" => "❤️",
        "box" => "📦",
        "rocket" => "🚀",
        "cloud" => "☁️",
        "music" => "🎵",
        "camera" => "📷",
        "cat" => "🐱",
        "dog" => "🐶",
        "coffee" => "☕",
        "zap" => "⚡",
        "shield" => "🛡️",
        "folder" => "📁",
        other if !other.is_empty() => "💻",
        _ => "💻",
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_relative_time(ts: u64) -> String {
    if ts == 0 {
        return "nunca".to_string();
    }
    let now = now_unix();
    let diff = now.saturating_sub(ts);
    if diff < 15 {
        "ahora mismo".to_string()
    } else if diff < 60 {
        format!("hace {} s", diff)
    } else if diff < 3600 {
        format!("hace {} min", diff / 60)
    } else if diff < 86400 {
        format!("hace {} h", diff / 3600)
    } else {
        format!("hace {} d", diff / 86400)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_id: String,
    pub device_name: String,
    pub icon: String,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub download_dir: PathBuf,
    pub auto_sync: bool,
    pub idle_background_mode: bool,
}

impl AppConfig {
    pub fn new_default(download_dir: PathBuf) -> Self {
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "Mi Equipo".to_string());
        Self {
            device_id: uuid::Uuid::new_v4().to_string(),
            device_name: host,
            icon: "pc".to_string(),
            tcp_port: DEFAULT_TCP_PORT,
            udp_port: DEFAULT_UDP_PORT,
            download_dir,
            auto_sync: true,
            idle_background_mode: true,
        }
    }
}

pub fn is_tailscale_ip(ip: &str) -> bool {
    let Ok(addr) = ip.trim().parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let octets = addr.octets();
    octets[0] == 100 && (64..=127).contains(&octets[1])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub tailscale_ip: Option<String>,
    pub port: u16,
    pub icon: String,
    pub device_id: Option<String>,
    pub notes: String,
    pub favorite: bool,
    pub last_seen: u64,
}

impl Contact {
    #[allow(dead_code)]
    pub fn address(&self) -> String {
        let primary = self.primary_ip();
        format!("{primary}:{}", self.port)
    }

    pub fn primary_ip(&self) -> &str {
        let lan = self.ip.trim();
        if !lan.is_empty() {
            return lan;
        }
        self.tailscale_ip
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("")
    }

    pub fn normalized_tailscale_ip(&self) -> Option<&str> {
        self.tailscale_ip
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn endpoints(&self) -> Vec<(String, u16)> {
        let mut out = Vec::new();
        let lan = self.ip.trim();
        if !lan.is_empty() {
            out.push((lan.to_string(), self.port));
        }
        if let Some(ts) = self.normalized_tailscale_ip() {
            if ts != lan {
                out.push((ts.to_string(), self.port));
            }
        }
        out
    }

    pub fn matches_ip(&self, ip: &str) -> bool {
        let target = ip.trim();
        if target.is_empty() {
            return false;
        }
        self.ip.trim() == target || self.normalized_tailscale_ip() == Some(target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemDirection {
    Outgoing,
    Incoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    File,
    Message,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemStatus {
    Pending,
    Transferring,
    Delivered,
    Received,
    Failed,
}

impl ItemStatus {
    pub fn label(&self) -> &'static str {
        match self {
            ItemStatus::Pending => "En cola",
            ItemStatus::Transferring => "Enviando...",
            ItemStatus::Delivered => "Entregado",
            ItemStatus::Received => "Recibido",
            ItemStatus::Failed => "Error",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: String,
    pub direction: ItemDirection,
    pub kind: ItemKind,
    pub title: String,
    pub message_text: Option<String>,
    pub file_path: Option<PathBuf>,
    pub file_name: Option<String>,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    /// ID del contacto local o device_id destino/origen (None = cualquiera que abra / broadcast)
    pub peer_id: Option<String>,
    pub peer_name: String,
    pub peer_ip: Option<String>,
    pub status: ItemStatus,
    pub created_at: u64,
    pub updated_at: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub device_name: String,
    pub icon: String,
    pub ip: String,
    #[serde(default)]
    pub tailscale_ip: Option<String>,
    pub tcp_port: u16,
    pub last_seen: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Pending,
    Delivered,
    Received,
    Outgoing,
}

impl StatusFilter {
    pub fn label(&self) -> &'static str {
        match self {
            StatusFilter::All => "Todos",
            StatusFilter::Pending => "En cola",
            StatusFilter::Delivered => "Entregados",
            StatusFilter::Received => "Recibidos",
            StatusFilter::Outgoing => "Enviados",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppSnapshot {
    pub config: AppConfig,
    pub contacts: Vec<Contact>,
    pub items: Vec<QueueItem>,
    pub discovered: HashMap<String, DiscoveredPeer>,
    pub local_ip: String,
    pub tailscale_ip: Option<String>,
    pub last_event: Option<String>,
    pub sync_in_progress: bool,
}

/// Mensajes del protocolo P2P sobre TCP (línea JSON seguida opcionalmente de bytes binarios).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WireRequest {
    Hello {
        version: u32,
        device_id: String,
        device_name: String,
        icon: String,
        tcp_port: u16,
        #[serde(default)]
        tailscale_ip: Option<String>,
    },
    ListPending {
        for_device_id: String,
        for_ip: String,
        #[serde(default)]
        for_ips: Vec<String>,
    },
    Download {
        item_id: String,
    },
    Ack {
        item_id: String,
        receiver_device_id: String,
        receiver_name: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WireResponse {
    HelloAck {
        version: u32,
        device_id: String,
        device_name: String,
        icon: String,
        tcp_port: u16,
        #[serde(default)]
        tailscale_ip: Option<String>,
    },
    PendingList {
        items: Vec<PendingOffer>,
    },
    DownloadHeader {
        item: PendingOffer,
    },
    AckOk {
        item_id: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingOffer {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub message_text: Option<String>,
    pub file_name: Option<String>,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub sender_device_id: String,
    pub sender_name: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryBeacon {
    pub version: u32,
    pub app: String,
    pub device_id: String,
    pub device_name: String,
    pub icon: String,
    pub tcp_port: u16,
    #[serde(default)]
    pub tailscale_ip: Option<String>,
}

#[derive(Debug, Clone)]
pub enum NetCommand {
    SyncNow,
    SyncContact { ip: String, port: u16 },
    WakeUp,
    ReloadConfig(AppConfig),
}

#[derive(Debug, Clone)]
pub enum NetEvent {
    SnapshotUpdated(#[allow(dead_code)] String),
}

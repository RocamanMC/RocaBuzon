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
    /// Subred / VLAN lógica (ej. "casa", "oficina"). Vacío = red abierta por defecto.
    #[serde(default)]
    pub vlan_name: String,
    /// PIN o contraseña compartida para cifrar la autenticación y contenido (E2EE).
    #[serde(default)]
    pub network_pin: String,
    /// Horas para auto-limpiar el historial completado (0 = nunca, 1, 6, 24, 168).
    #[serde(default = "default_history_retention_hours")]
    pub history_retention_hours: u64,
    /// Frecuencia de sincronización (2 = Tiempo real, 5 = Equilibrado, 15 = Ahorro).
    #[serde(default = "default_refresh_interval_secs")]
    pub refresh_interval_secs: u64,
    /// Modo de recepción: "auto" o "contacts_only".
    #[serde(default = "default_receive_mode")]
    pub receive_mode: String,
    /// Notificaciones nativas del sistema al recibir o entregar.
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    /// Minimizar a bandeja / segundo plano al cerrar (Windows).
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    /// Arrancar automáticamente con Windows (clave HKCU Run).
    #[serde(default)]
    pub start_with_windows: bool,
    /// Tema visual: "verde_roca", "ambar" o "rocarust".
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "turquesa".to_string()
}

fn default_history_retention_hours() -> u64 {
    24
}

fn default_refresh_interval_secs() -> u64 {
    2
}

fn default_receive_mode() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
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
            vlan_name: String::new(),
            network_pin: String::new(),
            history_retention_hours: default_history_retention_hours(),
            refresh_interval_secs: default_refresh_interval_secs(),
            receive_mode: default_receive_mode(),
            notifications_enabled: true,
            minimize_to_tray: true,
            start_with_windows: false,
            theme: default_theme(),
        }
    }

    pub fn normalized_vlan(&self) -> String {
        let v = self.vlan_name.trim().to_lowercase();
        if v.is_empty() {
            "default".to_string()
        } else {
            v
        }
    }

    pub fn has_security(&self) -> bool {
        !self.network_pin.trim().is_empty() || self.normalized_vlan() != "default"
    }

    pub fn auth_hash(&self) -> Option<String> {
        if !self.has_security() {
            return None;
        }
        let payload = format!(
            "rocabuzon-v1|{}|{}",
            self.normalized_vlan(),
            self.network_pin.trim()
        );
        Some(crate::store::sha256_bytes(payload.as_bytes()))
    }

    pub fn matches_auth_hash(&self, remote: Option<&str>) -> bool {
        match (self.auth_hash(), remote) {
            (None, None) => true,
            (Some(local), Some(rem)) => local == rem,
            _ => false,
        }
    }

    /// Clave de 32 bytes derivada de VLAN + PIN para cifrado extremo a extremo (E2EE).
    pub fn e2ee_key(&self) -> Option<[u8; 32]> {
        if self.network_pin.trim().is_empty() {
            return None;
        }
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(
            format!(
                "rocabuzon-e2ee-v1|{}|{}",
                self.normalized_vlan(),
                self.network_pin.trim()
            )
            .as_bytes(),
        );
        let digest = h.finalize();
        let mut key = [0u8; 32];
        key.copy_from_slice(&digest);
        Some(key)
    }

    /// Cadena compacta de emparejamiento rápido (QR / pegar en móvil).
    pub fn qr_payload(&self, lan_ip: &str, vpn_ip: Option<&str>) -> String {
        serde_json::json!({
            "app": "RocaBuzon",
            "name": self.device_name,
            "ip": lan_ip,
            "ts": vpn_ip.unwrap_or(""),
            "port": self.tcp_port,
            "vlan": self.vlan_name,
            "pin": self.network_pin,
        })
        .to_string()
    }
}

/// Cifrado/descifrado simétrico en streaming (CTR con bloques SHA-256) compatible con Android.
pub fn xor_stream_cipher(data: &mut [u8], key: &[u8; 32], item_id: &str, offset: u64) {
    use sha2::{Digest, Sha256};
    let mut pos = 0usize;
    let mut cur_offset = offset;
    while pos < data.len() {
        let block_idx = cur_offset / 32;
        let block_off = (cur_offset % 32) as usize;
        let mut h = Sha256::new();
        h.update(key);
        h.update(item_id.as_bytes());
        h.update(block_idx.to_be_bytes());
        let stream = h.finalize();
        let avail = (32 - block_off).min(data.len() - pos);
        for i in 0..avail {
            data[pos + i] ^= stream[block_off + i];
        }
        pos += avail;
        cur_offset += avail as u64;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceGroup {
    pub id: String,
    pub name: String,
    pub icon: String,
    #[serde(default)]
    pub member_ids: Vec<String>,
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
    #[serde(default)]
    pub relative_path: Option<String>,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    /// ID del contacto local o device_id destino/origen (None = cualquiera que abra / broadcast o grupo)
    pub peer_id: Option<String>,
    pub peer_name: String,
    pub peer_ip: Option<String>,
    /// ID del grupo destino si fue enviado a un grupo
    #[serde(default)]
    pub group_id: Option<String>,
    /// IDs de los contactos destino cuando se envía a un grupo (permite entrega individual sin marcar a los demás)
    #[serde(default)]
    pub target_contact_ids: Vec<String>,
    /// device_ids / contact_ids que ya confirmaron ACK para este elemento
    #[serde(default)]
    pub delivered_to_ids: Vec<String>,
    /// Nombres de los equipos que ya lo recibieron
    #[serde(default)]
    pub delivered_to_names: Vec<String>,
    pub status: ItemStatus,
    pub created_at: u64,
    pub updated_at: u64,
    pub error: Option<String>,
}

impl QueueItem {
    pub fn delivery_badge(&self) -> String {
        if self.direction == ItemDirection::Outgoing && !self.target_contact_ids.is_empty() {
            let done = self.delivered_to_ids.len();
            let total = self.target_contact_ids.len();
            if done >= total {
                return format!("Entregado ({done}/{total})");
            }
            if done > 0 {
                return format!("Parcial ({done}/{total})");
            }
            return format!("En cola (0/{total})");
        }
        self.status.label().to_string()
    }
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
pub struct TransferProgress {
    pub item_id: String,
    pub title: String,
    pub transferred: u64,
    pub total: u64,
    pub outgoing: bool,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub download_url: Option<String>,
    pub asset_size: Option<u64>,
    pub downloading: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppSnapshot {
    pub config: AppConfig,
    pub contacts: Vec<Contact>,
    pub groups: Vec<DeviceGroup>,
    pub items: Vec<QueueItem>,
    pub discovered: HashMap<String, DiscoveredPeer>,
    pub local_ip: String,
    pub tailscale_ip: Option<String>,
    pub last_event: Option<String>,
    pub network_error: Option<String>,
    pub sync_in_progress: bool,
    pub active_transfers: HashMap<String, TransferProgress>,
    pub update_available: Option<UpdateInfo>,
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
        #[serde(default)]
        auth_hash: Option<String>,
    },
    ListPending {
        for_device_id: String,
        for_ip: String,
        #[serde(default)]
        for_ips: Vec<String>,
        #[serde(default)]
        auth_hash: Option<String>,
    },
    Download {
        item_id: String,
        #[serde(default)]
        auth_hash: Option<String>,
    },
    Ack {
        item_id: String,
        receiver_device_id: String,
        receiver_name: String,
        #[serde(default)]
        auth_hash: Option<String>,
    },
    /// Aviso PUSH instantáneo ("¡tengo algo nuevo en cola!") para que el destinatario descargue en <100 ms.
    Notify {
        version: u32,
        device_id: String,
        device_name: String,
        icon: String,
        tcp_port: u16,
        #[serde(default)]
        tailscale_ip: Option<String>,
        #[serde(default)]
        auth_hash: Option<String>,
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
        #[serde(default)]
        auth_hash: Option<String>,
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
    NotifyOk,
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
    #[serde(default)]
    pub relative_path: Option<String>,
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
    #[serde(default)]
    pub auth_hash: Option<String>,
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

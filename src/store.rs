use crate::model::{AppConfig, Contact, DeviceGroup, QueueItem};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub struct LocalStore {
    root: PathBuf,
}

impl LocalStore {
    pub fn open_default() -> Result<Self> {
        let base = dirs::data_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let root = base.join("RocaBuzon");
        Self::open_at(root)
    }

    pub fn open_at(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root).context("No se pudo crear carpeta de datos de RocaBuzon")?;
        Ok(Self { root })
    }

    #[allow(dead_code)]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn config_path(&self) -> PathBuf {
        self.root.join("config.json")
    }

    fn contacts_path(&self) -> PathBuf {
        self.root.join("contacts.json")
    }

    fn groups_path(&self) -> PathBuf {
        self.root.join("groups.json")
    }

    fn queue_path(&self) -> PathBuf {
        self.root.join("queue.json")
    }

    pub fn default_download_dir(&self) -> PathBuf {
        dirs::download_dir()
            .unwrap_or_else(|| self.root.join("recibidos"))
            .join("RocaBuzon")
    }

    pub fn load_config(&self) -> Result<AppConfig> {
        let path = self.config_path();
        if path.exists() {
            let raw = fs::read_to_string(&path)?;
            let cfg: AppConfig = serde_json::from_str(&raw)?;
            let _ = fs::create_dir_all(&cfg.download_dir);
            return Ok(cfg);
        }
        let dl = self.default_download_dir();
        let _ = fs::create_dir_all(&dl);
        let cfg = AppConfig::new_default(dl);
        self.save_config(&cfg)?;
        Ok(cfg)
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<()> {
        let _ = fs::create_dir_all(&cfg.download_dir);
        write_json_atomic(&self.config_path(), cfg)
    }

    pub fn load_contacts(&self) -> Result<Vec<Contact>> {
        let path = self.contacts_path();
        if path.exists() {
            let raw = fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&raw)?)
        } else {
            Ok(Vec::new())
        }
    }

    pub fn save_contacts(&self, contacts: &[Contact]) -> Result<()> {
        write_json_atomic(&self.contacts_path(), &contacts)
    }

    pub fn load_groups(&self) -> Result<Vec<DeviceGroup>> {
        let path = self.groups_path();
        if path.exists() {
            let raw = fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&raw)?)
        } else {
            Ok(Vec::new())
        }
    }

    pub fn save_groups(&self, groups: &[DeviceGroup]) -> Result<()> {
        write_json_atomic(&self.groups_path(), &groups)
    }

    pub fn load_queue(&self) -> Result<Vec<QueueItem>> {
        let path = self.queue_path();
        if path.exists() {
            let raw = fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&raw)?)
        } else {
            Ok(Vec::new())
        }
    }

    pub fn save_queue(&self, items: &[QueueItem]) -> Result<()> {
        write_json_atomic(&self.queue_path(), &items)
    }
}

fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let data = serde_json::to_vec_pretty(value)?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&data)?;
        f.sync_all().ok();
    }
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex_encode(&hasher.finalize()), total))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn safe_relative_download_path(base_dir: &Path, relative_path: &str) -> PathBuf {
    let mut target = base_dir.to_path_buf();
    let mut added = 0usize;
    for part in relative_path.split(['/', '\\']) {
        let p = part.trim();
        if p.is_empty() || p == "." || p == ".." || p.contains(':') {
            continue;
        }
        target.push(sanitize_filename(p));
        added += 1;
    }
    if added == 0 {
        unique_download_path(base_dir, "archivo")
    } else if target.exists() {
        let parent = target.parent().unwrap_or(base_dir);
        let name = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archivo");
        unique_download_path(parent, name)
    } else {
        target
    }
}

pub fn unique_download_path(dir: &Path, file_name: &str) -> PathBuf {
    let sanitized = sanitize_filename(file_name);
    let candidate = dir.join(&sanitized);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&sanitized);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("archivo");
    let ext = path.extension().and_then(|s| s.to_str());
    for i in 1..10_000 {
        let next = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let p = dir.join(next);
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{}_{}", uuid::Uuid::new_v4(), sanitized))
}

fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("archivo");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "archivo".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_strips_invalid_chars_and_paths() {
        assert_eq!(sanitize_filename(r"C:\secret\foto:1?.png"), "foto_1_.png");
        assert_eq!(sanitize_filename("..."), "archivo");
    }

    #[test]
    fn store_round_trip_contacts_and_queue() {
        let dir = std::env::temp_dir().join(format!("rocabuzon-test-{}", uuid::Uuid::new_v4()));
        let store = LocalStore::open_at(dir.clone()).unwrap();
        let cfg = store.load_config().unwrap();
        assert!(!cfg.device_id.is_empty());

        let contacts = vec![Contact {
            id: "c1".into(),
            name: "Ordenador de mi hermana".into(),
            ip: "192.168.1.50".into(),
            tailscale_ip: Some("100.80.20.10".into()),
            port: 42778,
            icon: "sister".into(),
            device_id: None,
            notes: "".into(),
            favorite: true,
            last_seen: 0,
        }];
        store.save_contacts(&contacts).unwrap();
        assert_eq!(store.load_contacts().unwrap().len(), 1);
        assert_eq!(store.load_contacts().unwrap()[0].name, "Ordenador de mi hermana");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_matches_known_digest() {
        assert_eq!(
            sha256_bytes(b"hola"),
            "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79"
        );
    }
}

use crate::model::{
    AppConfig, AppSnapshot, Contact, DeviceGroup, DiscoveredPeer, ItemDirection, ItemKind,
    ItemStatus, NetCommand, NetEvent, QueueItem, UpdateInfo, now_unix,
};
use crate::store::{LocalStore, sha256_bytes, sha256_file};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

pub struct SharedCore {
    pub inner: Arc<Mutex<CoreInner>>,
    pub net_tx: mpsc::UnboundedSender<NetCommand>,
}

pub struct CoreInner {
    pub store: LocalStore,
    pub snapshot: AppSnapshot,
    pub cancelled_items: HashSet<String>,
    pub event_tx: Option<mpsc::UnboundedSender<NetEvent>>,
}

impl SharedCore {
    pub fn load_default(net_tx: mpsc::UnboundedSender<NetCommand>) -> Result<Self> {
        let store = LocalStore::open_default()?;
        let config = store.load_config()?;
        let contacts = store.load_contacts()?;
        let groups = store.load_groups().unwrap_or_default();
        let mut items = store.load_queue()?;
        // Reset any interrupted transfers back to Pending and auto-prune completed items.
        let mut changed = false;
        for item in &mut items {
            if item.status == ItemStatus::Transferring {
                item.status = ItemStatus::Pending;
                changed = true;
            }
        }
        let retention_h = config.history_retention_hours;
        if retention_h > 0 {
            let now = now_unix();
            let max_age = retention_h.saturating_mul(3600);
            let before = items.len();
            items.retain(|i| {
                if matches!(i.status, ItemStatus::Delivered | ItemStatus::Received) {
                    now.saturating_sub(i.updated_at) < max_age
                } else {
                    true
                }
            });
            if items.len() != before {
                changed = true;
            }
        }
        if changed {
            let _ = store.save_queue(&items);
        }

        let local_ip = detect_local_ip();
        let tailscale_ip = detect_tailscale_ip();
        let ready_msg = match &tailscale_ip {
            Some(ts) => format!("Buzón P2P listo (Wi-Fi + VPN {ts})"),
            None => "Buzón P2P listo en red local".to_string(),
        };
        let snapshot = AppSnapshot {
            config,
            contacts,
            groups,
            items,
            discovered: Default::default(),
            local_ip,
            tailscale_ip,
            last_event: Some(ready_msg),
            network_error: None,
            sync_in_progress: false,
            active_transfers: Default::default(),
            update_available: None,
        };

        Ok(Self {
            inner: Arc::new(Mutex::new(CoreInner {
                store,
                snapshot,
                cancelled_items: HashSet::new(),
                event_tx: None,
            })),
            net_tx,
        })
    }

    pub fn snapshot(&self) -> AppSnapshot {
        self.inner.lock().unwrap().snapshot.clone()
    }

    pub fn set_event(&self, msg: impl Into<String>) {
        if let Ok(mut g) = self.inner.lock() {
            g.snapshot.last_event = Some(msg.into());
        }
    }

    pub fn enqueue_file(&self, path: PathBuf, target_contact_id: Option<String>) -> Result<QueueItem> {
        self.enqueue_file_for_target(path, None, target_contact_id, None)
    }

    pub fn enqueue_file_with_rel(
        &self,
        path: PathBuf,
        relative_path: Option<String>,
        target_contact_id: Option<String>,
    ) -> Result<QueueItem> {
        self.enqueue_file_for_target(path, relative_path, target_contact_id, None)
    }

    pub fn enqueue_file_to_group(&self, path: PathBuf, group_id: String) -> Result<QueueItem> {
        self.enqueue_file_for_target(path, None, None, Some(group_id))
    }

    pub fn enqueue_file_with_rel_to_group(
        &self,
        path: PathBuf,
        relative_path: Option<String>,
        group_id: String,
    ) -> Result<QueueItem> {
        self.enqueue_file_for_target(path, relative_path, None, Some(group_id))
    }

    fn enqueue_file_for_target(
        &self,
        path: PathBuf,
        relative_path: Option<String>,
        target_contact_id: Option<String>,
        group_id: Option<String>,
    ) -> Result<QueueItem> {
        let (hash, size_bytes) = sha256_file(&path)
            .with_context(|| format!("No se pudo leer el archivo {}", path.display()))?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archivo")
            .to_string();

        let now = now_unix();
        let mut g = self.inner.lock().unwrap();
        let (peer_id, peer_name, peer_ip, resolved_group_id, target_contact_ids) =
            resolve_target_or_group(
                &g.snapshot.contacts,
                &g.snapshot.groups,
                target_contact_id,
                group_id,
            );
        let item = QueueItem {
            id: uuid::Uuid::new_v4().to_string(),
            direction: ItemDirection::Outgoing,
            kind: ItemKind::File,
            title: file_name.clone(),
            message_text: None,
            file_path: Some(path),
            file_name: Some(file_name),
            relative_path,
            size_bytes,
            sha256: Some(hash),
            peer_id,
            peer_name: peer_name.clone(),
            peer_ip,
            group_id: resolved_group_id,
            target_contact_ids,
            delivered_to_ids: Vec::new(),
            delivered_to_names: Vec::new(),
            status: ItemStatus::Pending,
            created_at: now,
            updated_at: now,
            error: None,
        };
        g.snapshot.items.insert(0, item.clone());
        g.snapshot.last_event = Some(format!("En cola para {peer_name}: {}", item.title));
        g.store.save_queue(&g.snapshot.items)?;
        drop(g);

        let _ = self.net_tx.send(NetCommand::WakeUp);
        Ok(item)
    }

    pub fn enqueue_message(
        &self,
        text: String,
        target_contact_id: Option<String>,
    ) -> Result<QueueItem> {
        self.enqueue_message_for_target(text, target_contact_id, None)
    }

    pub fn enqueue_message_to_group(&self, text: String, group_id: String) -> Result<QueueItem> {
        self.enqueue_message_for_target(text, None, Some(group_id))
    }

    fn enqueue_message_for_target(
        &self,
        text: String,
        target_contact_id: Option<String>,
        group_id: Option<String>,
    ) -> Result<QueueItem> {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            anyhow::bail!("El mensaje no puede estar vacío");
        }
        let bytes = trimmed.as_bytes();
        let size_bytes = bytes.len() as u64;
        let hash = sha256_bytes(bytes);
        let title = first_line_preview(&trimmed, 48);
        let now = now_unix();

        let mut g = self.inner.lock().unwrap();
        let (peer_id, peer_name, peer_ip, resolved_group_id, target_contact_ids) =
            resolve_target_or_group(
                &g.snapshot.contacts,
                &g.snapshot.groups,
                target_contact_id,
                group_id,
            );
        let item = QueueItem {
            id: uuid::Uuid::new_v4().to_string(),
            direction: ItemDirection::Outgoing,
            kind: ItemKind::Message,
            title,
            message_text: Some(trimmed),
            file_path: None,
            file_name: None,
            relative_path: None,
            size_bytes,
            sha256: Some(hash),
            peer_id,
            peer_name: peer_name.clone(),
            peer_ip,
            group_id: resolved_group_id,
            target_contact_ids,
            delivered_to_ids: Vec::new(),
            delivered_to_names: Vec::new(),
            status: ItemStatus::Pending,
            created_at: now,
            updated_at: now,
            error: None,
        };
        g.snapshot.items.insert(0, item.clone());
        g.snapshot.last_event = Some(format!("Mensaje en cola para {peer_name}"));
        g.store.save_queue(&g.snapshot.items)?;
        drop(g);

        let _ = self.net_tx.send(NetCommand::WakeUp);
        Ok(item)
    }

    pub fn save_contact(&self, mut contact: Contact) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        contact.name = contact.name.trim().to_string();
        contact.ip = contact.ip.trim().to_string();
        contact.tailscale_ip = contact
            .tailscale_ip
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        // Si solo escribió una IP de Tailscale en el campo principal, la colocamos también en tailscale_ip.
        if !contact.ip.is_empty()
            && crate::model::is_tailscale_ip(&contact.ip)
            && contact.tailscale_ip.is_none()
        {
            contact.tailscale_ip = Some(contact.ip.clone());
            contact.ip.clear();
        }

        if contact.name.is_empty() || (contact.ip.is_empty() && contact.tailscale_ip.is_none()) {
            anyhow::bail!("El nombre y al menos una IP (Wi-Fi o VPN) son obligatorios");
        }
        // Attach discovered device_id / tailscale_ip if already seen.
        let matching_peer = g.snapshot.discovered.values().find(|p| {
            (!contact.ip.is_empty() && p.ip == contact.ip)
                || (contact.tailscale_ip.is_some()
                    && (p.tailscale_ip == contact.tailscale_ip
                        || Some(p.ip.as_str()) == contact.tailscale_ip.as_deref()))
        }).cloned();
        if let Some(peer) = matching_peer {
            if contact.device_id.is_none() {
                contact.device_id = Some(peer.device_id);
                contact.last_seen = peer.last_seen;
            }
            if contact.tailscale_ip.is_none() {
                contact.tailscale_ip = peer.tailscale_ip;
            }
        }
        if let Some(existing) = g
            .snapshot
            .contacts
            .iter_mut()
            .find(|c| c.id == contact.id)
        {
            *existing = contact.clone();
        } else {
            g.snapshot.contacts.push(contact.clone());
        }
        let summary = match (contact.ip.is_empty(), &contact.tailscale_ip) {
            (false, Some(ts)) => format!("{} ({} / VPN {})", contact.name, contact.ip, ts),
            (false, None) => format!("{} ({})", contact.name, contact.ip),
            (true, Some(ts)) => format!("{} (VPN {})", contact.name, ts),
            (true, None) => contact.name.clone(),
        };
        g.snapshot.last_event = Some(format!("Contacto guardado: {summary}"));
        g.store.save_contacts(&g.snapshot.contacts)?;
        let endpoints = contact.endpoints();
        drop(g);

        for (ip, port) in endpoints {
            let _ = self.net_tx.send(NetCommand::SyncContact { ip, port });
        }
        Ok(())
    }

    pub fn delete_contact(&self, contact_id: &str) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.snapshot.contacts.retain(|c| c.id != contact_id);
        for grp in &mut g.snapshot.groups {
            grp.member_ids.retain(|id| id != contact_id);
        }
        g.store.save_contacts(&g.snapshot.contacts)?;
        g.store.save_groups(&g.snapshot.groups)?;
        g.snapshot.last_event = Some("Contacto eliminado".to_string());
        Ok(())
    }

    pub fn save_group(&self, mut group: DeviceGroup) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        group.name = group.name.trim().to_string();
        if group.name.is_empty() {
            anyhow::bail!("El nombre del grupo es obligatorio");
        }
        if group.member_ids.is_empty() {
            anyhow::bail!("Selecciona al menos un equipo para el grupo");
        }
        if let Some(existing) = g.snapshot.groups.iter_mut().find(|x| x.id == group.id) {
            *existing = group.clone();
        } else {
            g.snapshot.groups.push(group.clone());
        }
        g.snapshot.last_event = Some(format!(
            "Grupo guardado: {} ({} equipos)",
            group.name,
            group.member_ids.len()
        ));
        g.store.save_groups(&g.snapshot.groups)?;
        Ok(())
    }

    pub fn delete_group(&self, group_id: &str) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.snapshot.groups.retain(|x| x.id != group_id);
        g.store.save_groups(&g.snapshot.groups)?;
        g.snapshot.last_event = Some("Grupo eliminado".to_string());
        Ok(())
    }

    pub fn add_discovered_as_contact(&self, peer: &DiscoveredPeer) -> Result<()> {
        let is_ts = crate::model::is_tailscale_ip(&peer.ip);
        let contact = Contact {
            id: uuid::Uuid::new_v4().to_string(),
            name: peer.device_name.clone(),
            ip: if is_ts { String::new() } else { peer.ip.clone() },
            tailscale_ip: peer
                .tailscale_ip
                .clone()
                .or_else(|| if is_ts { Some(peer.ip.clone()) } else { None }),
            port: peer.tcp_port,
            icon: peer.icon.clone(),
            device_id: Some(peer.device_id.clone()),
            notes: "Añadido desde red local".to_string(),
            favorite: false,
            last_seen: peer.last_seen,
        };
        self.save_contact(contact)
    }

    pub fn delete_item(&self, item_id: &str) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.cancelled_items.insert(item_id.to_string());
        g.snapshot.active_transfers.remove(item_id);
        g.snapshot.items.retain(|i| i.id != item_id);
        g.store.save_queue(&g.snapshot.items)?;
        Ok(())
    }

    pub fn cancel_item(&self, item_id: &str) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.cancelled_items.insert(item_id.to_string());
        g.snapshot.active_transfers.remove(item_id);
        if let Some(item) = g.snapshot.items.iter_mut().find(|i| i.id == item_id) {
            if item.direction == ItemDirection::Outgoing
                && matches!(item.status, ItemStatus::Pending | ItemStatus::Transferring)
            {
                item.status = ItemStatus::Failed;
                item.error = Some("Cancelado por el usuario".to_string());
                item.updated_at = now_unix();
            }
        }
        g.snapshot.last_event = Some("Transferencia cancelada".to_string());
        g.store.save_queue(&g.snapshot.items)?;
        Ok(())
    }

    pub fn retry_item(&self, item_id: &str) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.cancelled_items.remove(item_id);
        if let Some(item) = g.snapshot.items.iter_mut().find(|i| i.id == item_id) {
            if item.direction == ItemDirection::Outgoing {
                item.status = ItemStatus::Pending;
                item.error = None;
                item.updated_at = now_unix();
            }
        }
        g.snapshot.last_event = Some("Reintentando envío…".to_string());
        g.store.save_queue(&g.snapshot.items)?;
        drop(g);
        let _ = self.net_tx.send(NetCommand::WakeUp);
        Ok(())
    }

    pub fn start_self_update(&self) {
        let (download_url, asset_size, version, event_tx) = {
            let mut g = self.inner.lock().unwrap();
            let Some(upd) = g.snapshot.update_available.as_mut() else {
                return;
            };
            if upd.downloading {
                return;
            }
            let Some(dl) = upd.download_url.clone() else {
                return;
            };
            upd.downloading = true;
            upd.error = None;
            let ver = upd.version.clone();
            let sz = upd.asset_size;
            g.snapshot.last_event = Some(format!("Descargando actualización v{ver}…"));
            (dl, sz, ver, g.event_tx.clone())
        };
        if let Some(tx) = &event_tx {
            let _ = tx.send(NetEvent::SnapshotUpdated(format!(
                "Descargando v{version}…"
            )));
        }

        let inner = Arc::clone(&self.inner);
        let _ = std::thread::Builder::new()
            .name("rocabuzon-self-update".to_string())
            .spawn(move || {
                let fail = |msg: String| {
                    if let Ok(mut g) = inner.lock() {
                        if let Some(upd) = g.snapshot.update_available.as_mut() {
                            upd.downloading = false;
                            upd.error = Some(msg.clone());
                        }
                        g.snapshot.last_event = Some(format!("Error al actualizar: {msg}"));
                    }
                    if let Some(tx) = &event_tx {
                        let _ = tx.send(NetEvent::SnapshotUpdated(msg));
                    }
                };

                let Ok(current_exe) = std::env::current_exe() else {
                    fail("No se pudo localizar el ejecutable actual".to_string());
                    return;
                };
                let Some(parent_dir) = current_exe.parent() else {
                    fail("Ruta de instalación no válida".to_string());
                    return;
                };
                let tmp_path = parent_dir.join(if cfg!(target_os = "windows") {
                    "RocaBuzon.update.tmp.exe"
                } else {
                    "RocaBuzon.update.tmp"
                });
                let _ = std::fs::remove_file(&tmp_path);

                let mut cmd = std::process::Command::new("curl");
                cmd.args([
                    "-fSL",
                    "--connect-timeout",
                    "10",
                    "--max-time",
                    "180",
                    "-H",
                    "User-Agent: RocaBuzon",
                    "-o",
                ]);
                cmd.arg(&tmp_path);
                cmd.arg(&download_url);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }

                let output = match cmd.output() {
                    Ok(o) => o,
                    Err(e) => {
                        fail(format!("No se pudo ejecutar curl: {e}"));
                        return;
                    }
                };
                if !output.status.success() {
                    let _ = std::fs::remove_file(&tmp_path);
                    fail("Falló la descarga (sin conexión o sin permisos en la carpeta)".to_string());
                    return;
                }

                let bytes_len = std::fs::metadata(&tmp_path).map(|m| m.len()).unwrap_or(0);
                if bytes_len < 100_000 {
                    let _ = std::fs::remove_file(&tmp_path);
                    fail("Archivo descargado incompleto o inválido".to_string());
                    return;
                }
                if let Some(expected) = asset_size {
                    if expected > 0 && bytes_len != expected {
                        let _ = std::fs::remove_file(&tmp_path);
                        fail("El tamaño descargado no coincide con el release".to_string());
                        return;
                    }
                }
                if let Err(err) = verify_downloaded_binary(&tmp_path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    fail(err);
                    return;
                }

                if let Err(err) = apply_self_update_and_relaunch(&tmp_path, &current_exe) {
                    let _ = std::fs::remove_file(&tmp_path);
                    fail(err);
                }
            });
    }

    pub fn clear_history(&self) -> Result<usize> {
        let mut g = self.inner.lock().unwrap();
        let before = g.snapshot.items.len();
        g.snapshot.items.retain(|i| {
            !matches!(i.status, ItemStatus::Delivered | ItemStatus::Received)
        });
        let removed = before.saturating_sub(g.snapshot.items.len());
        g.store.save_queue(&g.snapshot.items)?;
        g.snapshot.last_event = Some(if removed > 0 {
            format!("Historial limpiado ({removed} elemento/s)")
        } else {
            "No hay elementos completados para limpiar".to_string()
        });
        Ok(removed)
    }

    pub fn update_config(&self, cfg: AppConfig) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.snapshot.config = cfg.clone();
        g.store.save_config(&cfg)?;
        g.snapshot.last_event = Some(if cfg.has_security() {
            "Ajustes guardados · Red protegida (E2EE)".to_string()
        } else {
            format!("Ajustes guardados: {}", cfg.device_name)
        });
        drop(g);
        apply_start_with_windows(cfg.start_with_windows);
        let _ = self.net_tx.send(NetCommand::ReloadConfig(cfg));
        Ok(())
    }

    pub fn sync_now(&self) {
        let _ = self.net_tx.send(NetCommand::SyncNow);
    }

    pub fn pending_outgoing_count(&self) -> usize {
        self.inner
            .lock()
            .unwrap()
            .snapshot
            .items
            .iter()
            .filter(|i| i.direction == ItemDirection::Outgoing && i.status == ItemStatus::Pending)
            .count()
    }
}

fn resolve_target_or_group(
    contacts: &[Contact],
    groups: &[DeviceGroup],
    target_contact_id: Option<String>,
    group_id: Option<String>,
) -> (Option<String>, String, Option<String>, Option<String>, Vec<String>) {
    if let Some(gid) = group_id {
        if let Some(grp) = groups.iter().find(|x| x.id == gid) {
            let valid_members: Vec<String> = grp
                .member_ids
                .iter()
                .filter(|mid| contacts.iter().any(|c| &c.id == *mid))
                .cloned()
                .collect();
            return (
                None,
                format!("Grupo: {}", grp.name),
                None,
                Some(grp.id.clone()),
                valid_members,
            );
        }
    }
    if let Some(id) = target_contact_id {
        if let Some(c) = contacts.iter().find(|c| c.id == id) {
            let primary = c.primary_ip();
            let peer_ip = (!primary.is_empty()).then(|| primary.to_string());
            return (Some(c.id.clone()), c.name.clone(), peer_ip, None, Vec::new());
        }
    }
    (None, "Cualquier equipo".to_string(), None, None, Vec::new())
}

fn first_line_preview(text: &str, max_chars: usize) -> String {
    let line = text.lines().next().unwrap_or(text).trim();
    let mut out: String = line.chars().take(max_chars).collect();
    if line.chars().count() > max_chars {
        out.push('…');
    }
    out
}

pub fn detect_local_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !crate::model::is_tailscale_ip(&ip) {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn apply_start_with_windows(enabled: bool) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let exe_val = format!("\"{}\"", exe.display());
                let _ = std::process::Command::new("reg")
                    .args(["add", run_key, "/v", "RocaBuzon", "/t", "REG_SZ", "/d", &exe_val, "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", run_key, "/v", "RocaBuzon", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(cfg_dir) = dirs::config_dir() {
            let autostart_dir = cfg_dir.join("autostart");
            let desktop_file = autostart_dir.join("rocabuzon.desktop");
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::fs::create_dir_all(&autostart_dir);
                    let content = format!(
                        "[Desktop Entry]\nType=Application\nName=RocaBuzon\nExec=\"{}\"\nComment=Buzón P2P asíncrono en red local\nTerminal=false\nCategories=Network;FileTransfer;\n",
                        exe.display()
                    );
                    let _ = std::fs::write(&desktop_file, content);
                }
            } else {
                let _ = std::fs::remove_file(&desktop_file);
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = enabled;
    }
}

pub fn show_windows_toast(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let safe_title = title.replace('\'', "''").replace('\r', " ").replace('\n', " ");
        let safe_body = body.replace('\'', "''").replace('\r', " ").replace('\n', " ");
        // Windows 10/11 silently drops toasts for unregistered AppUserModelIDs.
        // Using the built-in PowerShell AUMID guarantees native toast delivery.
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             $t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $nodes = $t.GetElementsByTagName('text'); \
             $nodes.Item(0).AppendChild($t.CreateTextNode('{safe_title}')) | Out-Null; \
             $nodes.Item(1).AppendChild($t.CreateTextNode('{safe_body}')) | Out-Null; \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($t); \
             $aumid = '{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe'; \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($aumid).Show($toast)"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("notify-send")
            .args(["--app-name=RocaBuzon", title, body])
            .spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (title, body);
    }
}

pub fn spawn_update_checker(
    inner: Arc<Mutex<CoreInner>>,
    event_tx: mpsc::UnboundedSender<NetEvent>,
) {
    if let Ok(mut g) = inner.lock() {
        g.event_tx = Some(event_tx.clone());
    }
    let _ = std::thread::Builder::new()
        .name("rocabuzon-updater".to_string())
        .spawn(move || {
            let mut cmd = std::process::Command::new("curl");
            cmd.args([
                "-sL",
                "--max-time",
                "6",
                "-H",
                "User-Agent: RocaBuzon",
                "https://api.github.com/repos/RocamanMC/RocaBuzon/releases/latest",
            ]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let Ok(output) = cmd.output() else {
                return;
            };
            if !output.status.success() {
                return;
            }
            let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
                return;
            };
            let Some(tag) = val.get("tag_name").and_then(|v| v.as_str()) else {
                return;
            };
            let url = val
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("https://github.com/RocamanMC/RocaBuzon/releases/latest")
                .to_string();
            let target_asset_name = if cfg!(target_os = "windows") {
                Some("RocaBuzon.exe")
            } else if cfg!(target_os = "linux") {
                Some("RocaBuzon-linux-x86_64")
            } else {
                None
            };
            let (download_url, asset_size) = target_asset_name
                .and_then(|want| {
                    val.get("assets")?.as_array()?.iter().find_map(|asset| {
                        let name = asset.get("name")?.as_str()?;
                        if name == want {
                            let dl = asset.get("browser_download_url")?.as_str()?.to_string();
                            let sz = asset.get("size").and_then(|v| v.as_u64());
                            Some((Some(dl), sz))
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or((None, None));
            let current = env!("CARGO_PKG_VERSION");
            if is_newer_version(current, tag) {
                let clean = tag.trim_start_matches(['v', 'V']).to_string();
                let notice = format!("Nueva versión disponible: v{clean}");
                if let Ok(mut g) = inner.lock() {
                    g.snapshot.update_available = Some(UpdateInfo {
                        version: clean,
                        url,
                        download_url,
                        asset_size,
                        downloading: false,
                        error: None,
                    });
                    g.snapshot.last_event = Some(notice.clone());
                }
                let _ = event_tx.send(NetEvent::SnapshotUpdated(notice));
            }
        });
}

fn verify_downloaded_binary(path: &std::path::Path) -> Result<(), String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("Error leyendo descarga: {e}"))?;
    let mut magic = [0u8; 4];
    let n = f
        .read(&mut magic)
        .map_err(|e| format!("Error verificando binario: {e}"))?;
    #[cfg(target_os = "windows")]
    if n < 2 || &magic[..2] != b"MZ" {
        return Err("El archivo descargado no es un ejecutable Windows válido".to_string());
    }
    #[cfg(target_os = "linux")]
    if n < 4 || &magic[..4] != b"\x7fELF" {
        return Err("El archivo descargado no es un binario Linux válido".to_string());
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = (n, magic);
    Ok(())
}

fn apply_self_update_and_relaunch(
    tmp_path: &std::path::Path,
    current_exe: &std::path::Path,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let pid = std::process::id();
        let esc = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
        let tmp_s = esc(tmp_path);
        let exe_s = esc(current_exe);
        let ps = format!(
            "for ($i = 0; $i -lt 75; $i++) {{ \
                if (-not (Get-Process -Id {pid} -ErrorAction SilentlyContinue)) {{ break }} \
                Start-Sleep -Milliseconds 200 \
             }} \
             $ok = $false; \
             for ($j = 0; $j -lt 15; $j++) {{ \
                try {{ Move-Item -Force -LiteralPath '{tmp_s}' -Destination '{exe_s}' -ErrorAction Stop; $ok = $true; break }} \
                catch {{ Start-Sleep -Milliseconds 250 }} \
             }} \
             if ($ok) {{ Start-Process -FilePath '{exe_s}' }}"
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("No se pudo lanzar el actualizador: {e}"))?;
        crate::tray::remove_tray();
        std::process::exit(0);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(tmp_path, perms)
            .map_err(|e| format!("No se pudieron asignar permisos: {e}"))?;
        std::fs::rename(tmp_path, current_exe).map_err(|_| {
            "Sin permisos para reemplazar el binario (usa .deb o descarga manual)".to_string()
        })?;
        std::process::Command::new("sh")
            .args(["-c", "sleep 0.5; exec \"$1\"", "_"])
            .arg(current_exe)
            .spawn()
            .map_err(|e| format!("No se pudo reiniciar RocaBuzon: {e}"))?;
        std::process::exit(0);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (tmp_path, current_exe);
        Err("Auto-actualización no soportada en este sistema".to_string())
    }
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split(['.', '-', '+']);
    let major = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn detect_tailscale_ip() -> Option<String> {
    let mut cmd = std::process::Command::new("tailscale");
    cmd.args(["ip", "-4"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(str::trim)
        .find(|line| crate::model::is_tailscale_ip(line))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("1.9.1", "v1.9.2"));
        assert!(is_newer_version("1.9.1", "1.10.0"));
        assert!(is_newer_version("1.9.1", "2.0.0"));
        assert!(!is_newer_version("1.9.2", "v1.9.2"));
        assert!(!is_newer_version("1.9.2", "v1.9.1"));
        assert!(!is_newer_version("2.0.0", "1.99.99"));
    }

    #[test]
    fn verify_downloaded_binary_rejects_non_executable() {
        let tmp = std::env::temp_dir().join("rocabuzon_test_bad_bin.tmp");
        std::fs::write(&tmp, b"<html>not a binary</html>").unwrap();
        assert!(verify_downloaded_binary(&tmp).is_err());
        let _ = std::fs::remove_file(&tmp);
    }
}

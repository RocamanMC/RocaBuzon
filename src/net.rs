use crate::model::{
    AppConfig, Contact, DiscoveredPeer, DiscoveryBeacon, ItemDirection, ItemKind, ItemStatus,
    NetCommand, NetEvent, PROTOCOL_VERSION, PendingOffer, QueueItem, TransferProgress, WireRequest,
    WireResponse, is_tailscale_ip, now_unix,
};
use crate::state::{CoreInner, detect_local_ip, detect_tailscale_ip};
use crate::store::{safe_relative_download_path, unique_download_path};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::mpsc;

pub fn spawn_p2p_engine(
    inner: Arc<Mutex<CoreInner>>,
    mut cmd_rx: mpsc::UnboundedReceiver<NetCommand>,
    event_tx: mpsc::UnboundedSender<NetEvent>,
) {
    std::thread::Builder::new()
        .name("rocabuzon-p2p".to_string())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("No se pudo iniciar el runtime ligero de Tokio");
            rt.block_on(async move {
                let initial_cfg = inner.lock().unwrap().snapshot.config.clone();
                let tcp_port = initial_cfg.tcp_port;
                let udp_port = initial_cfg.udp_port;

                // Servidor TCP de escucha (descargas + confirmaciones ACK) con reintento automático
                let server_inner = Arc::clone(&inner);
                let server_tx = event_tx.clone();
                tokio::spawn(async move {
                    loop {
                        if let Err(err) =
                            run_tcp_server(tcp_port, Arc::clone(&server_inner), server_tx.clone())
                                .await
                        {
                            let msg = format!(
                                "Error puerto TCP {tcp_port}: {err} — reintentando en 4s"
                            );
                            if let Ok(mut g) = server_inner.lock() {
                                g.snapshot.network_error = Some(msg.clone());
                                g.snapshot.last_event = Some(msg.clone());
                            }
                            let _ = server_tx.send(NetEvent::SnapshotUpdated(msg));
                        }
                        tokio::time::sleep(Duration::from_secs(4)).await;
                    }
                });

                // Descubrimiento UDP LAN con reintento automático
                let udp_inner = Arc::clone(&inner);
                let udp_tx = event_tx.clone();
                tokio::spawn(async move {
                    loop {
                        if let Err(err) =
                            run_udp_discovery(udp_port, Arc::clone(&udp_inner), udp_tx.clone())
                                .await
                        {
                            let msg = format!(
                                "Aviso descubrimiento UDP {udp_port}: {err} — reintentando"
                            );
                            if let Ok(mut g) = udp_inner.lock() {
                                if g.snapshot.network_error.is_none() {
                                    g.snapshot.network_error = Some(msg.clone());
                                }
                            }
                            let _ = udp_tx.send(NetEvent::SnapshotUpdated(msg));
                        }
                        tokio::time::sleep(Duration::from_secs(6)).await;
                    }
                });

                // Sincronización periódica con frecuencia configurable (modo de energía)
                let mut last_sync_by_addr: HashMap<String, u64> = HashMap::new();
                let mut last_ip_refresh: u64 = now_unix();
                let mut last_auto_sync_ts: u64 = 0;
                let mut tick = tokio::time::interval(Duration::from_secs(1));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

                loop {
                    tokio::select! {
                        Some(cmd) = cmd_rx.recv() => {
                            match cmd {
                                NetCommand::WakeUp => {
                                    refresh_local_addresses(&inner);
                                    last_ip_refresh = now_unix();
                                    let notify_inner = Arc::clone(&inner);
                                    tokio::spawn(async move {
                                        notify_all_peers(&notify_inner).await;
                                    });
                                    sync_all_peers(&inner, &event_tx, &mut last_sync_by_addr, false).await;
                                }
                                NetCommand::SyncNow => {
                                    refresh_local_addresses(&inner);
                                    last_ip_refresh = now_unix();
                                    sync_all_peers(&inner, &event_tx, &mut last_sync_by_addr, true).await;
                                }
                                NetCommand::SyncContact { ip, port } => {
                                    let _ = sync_with_peer(&inner, &event_tx, &ip, port).await;
                                }
                                NetCommand::ReloadConfig(_cfg) => {
                                    refresh_local_addresses(&inner);
                                    last_ip_refresh = now_unix();
                                    let _ = event_tx.send(NetEvent::SnapshotUpdated(
                                        "Configuración actualizada".to_string()
                                    ));
                                }
                            }
                        }
                        _ = tick.tick() => {
                            let now = now_unix();
                            if now.saturating_sub(last_ip_refresh) >= 60 {
                                refresh_local_addresses(&inner);
                                last_ip_refresh = now;
                            }
                            let (auto_sync, interval_secs) = {
                                let g = inner.lock().unwrap();
                                (
                                    g.snapshot.config.auto_sync,
                                    g.snapshot.config.refresh_interval_secs.max(1),
                                )
                            };
                            if auto_sync && now.saturating_sub(last_auto_sync_ts) >= interval_secs {
                                last_auto_sync_ts = now;
                                sync_all_peers(&inner, &event_tx, &mut last_sync_by_addr, false).await;
                            }
                        }
                    }
                }
            });
        })
        .expect("No se pudo crear el hilo de red de RocaBuzon");
}

async fn run_tcp_server(
    port: u16,
    inner: Arc<Mutex<CoreInner>>,
    event_tx: mpsc::UnboundedSender<NetEvent>,
) -> Result<()> {
    let bind_addr = format!("0.0.0.0:{port}");
    let listener = TcpListener::bind(&bind_addr)
        .await
        .with_context(|| format!("No se pudo abrir el puerto TCP {port}"))?;
    {
        let mut g = inner.lock().unwrap();
        if g.snapshot
            .network_error
            .as_deref()
            .is_some_and(|e| e.contains("TCP"))
        {
            g.snapshot.network_error = None;
            drop(g);
            let _ = event_tx.send(NetEvent::SnapshotUpdated(format!(
                "Servidor TCP {port} escuchando"
            )));
        }
    }
    loop {
        let (stream, remote_addr) = listener.accept().await?;
        let inner_c = Arc::clone(&inner);
        let tx_c = event_tx.clone();
        tokio::spawn(async move {
            if let Err(err) = handle_client(stream, remote_addr, inner_c, tx_c).await {
                eprintln!("[RocaBuzon] Conexión TCP {remote_addr} cerrada: {err:#}");
            }
        });
    }
}

async fn handle_client(
    stream: TcpStream,
    remote_addr: SocketAddr,
    inner: Arc<Mutex<CoreInner>>,
    event_tx: mpsc::UnboundedSender<NetEvent>,
) -> Result<()> {
    let remote_ip = remote_addr.ip().to_string();
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            break;
        }
        let req: WireRequest = match serde_json::from_str(line.trim()) {
            Ok(r) => r,
            Err(e) => {
                send_json(
                    &mut write_half,
                    &WireResponse::Error {
                        message: format!("Petición inválida: {e}"),
                    },
                )
                .await?;
                continue;
            }
        };

        match req {
            WireRequest::Notify {
                device_id,
                device_name,
                icon,
                tcp_port,
                tailscale_ip,
                auth_hash,
                ..
            } => {
                let auth_ok = {
                    let mut g = inner.lock().unwrap();
                    let ok = g.snapshot.config.matches_auth_hash(auth_hash.as_deref());
                    if ok && device_id != g.snapshot.config.device_id {
                        let now = now_unix();
                        let effective_ts = tailscale_ip
                            .clone()
                            .filter(|s| is_tailscale_ip(s))
                            .or_else(|| is_tailscale_ip(&remote_ip).then(|| remote_ip.clone()));
                        g.snapshot.discovered.insert(
                            device_id.clone(),
                            DiscoveredPeer {
                                device_id: device_id.clone(),
                                device_name: device_name.clone(),
                                icon: icon.clone(),
                                ip: remote_ip.clone(),
                                tailscale_ip: effective_ts.clone(),
                                tcp_port,
                                last_seen: now,
                            },
                        );
                        update_contact_presence(&mut g, &device_id, &remote_ip, effective_ts.as_deref(), now);
                    }
                    ok
                };
                if !auth_ok {
                    send_json(
                        &mut write_half,
                        &WireResponse::Error {
                            message: "PIN o subred (VLAN) incorrectos".to_string(),
                        },
                    )
                    .await?;
                    continue;
                }
                send_json(&mut write_half, &WireResponse::NotifyOk).await?;
                let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
                let inner_c = Arc::clone(&inner);
                let tx_c = event_tx.clone();
                let pull_ip = remote_ip.clone();
                tokio::spawn(async move {
                    let _ = sync_with_peer(&inner_c, &tx_c, &pull_ip, tcp_port).await;
                });
            }
            WireRequest::Hello {
                device_id,
                device_name,
                icon,
                tcp_port,
                tailscale_ip,
                auth_hash,
                ..
            } => {
                let (cfg, my_ts_ip, auth_ok) = {
                    let mut g = inner.lock().unwrap();
                    let ok = g.snapshot.config.matches_auth_hash(auth_hash.as_deref());
                    if ok && device_id != g.snapshot.config.device_id {
                        let now = now_unix();
                        let effective_ts = tailscale_ip
                            .clone()
                            .filter(|s| is_tailscale_ip(s))
                            .or_else(|| is_tailscale_ip(&remote_ip).then(|| remote_ip.clone()));
                        g.snapshot.discovered.insert(
                            device_id.clone(),
                            DiscoveredPeer {
                                device_id: device_id.clone(),
                                device_name: device_name.clone(),
                                icon: icon.clone(),
                                ip: remote_ip.clone(),
                                tailscale_ip: effective_ts.clone(),
                                tcp_port,
                                last_seen: now,
                            },
                        );
                        update_contact_presence(&mut g, &device_id, &remote_ip, effective_ts.as_deref(), now);
                    }
                    (g.snapshot.config.clone(), g.snapshot.tailscale_ip.clone(), ok)
                };
                if !auth_ok {
                    send_json(
                        &mut write_half,
                        &WireResponse::Error {
                            message: "PIN o subred (VLAN) incorrectos".to_string(),
                        },
                    )
                    .await?;
                    continue;
                }
                send_json(
                    &mut write_half,
                    &WireResponse::HelloAck {
                        version: PROTOCOL_VERSION,
                        device_id: cfg.device_id.clone(),
                        device_name: cfg.device_name.clone(),
                        icon: cfg.icon.clone(),
                        tcp_port: cfg.tcp_port,
                        tailscale_ip: my_ts_ip,
                        auth_hash: cfg.auth_hash(),
                    },
                )
                .await?;
            }
            WireRequest::ListPending {
                for_device_id,
                for_ip,
                for_ips,
                auth_hash,
            } => {
                let mut candidate_ips = for_ips;
                if !for_ip.is_empty() && !candidate_ips.iter().any(|i| i == &for_ip) {
                    candidate_ips.push(for_ip);
                }
                if !remote_ip.is_empty() && !candidate_ips.iter().any(|i| i == &remote_ip) {
                    candidate_ips.push(remote_ip.clone());
                }
                let result = {
                    let g = inner.lock().unwrap();
                    if !g.snapshot.config.matches_auth_hash(auth_hash.as_deref()) {
                        Err("PIN o subred (VLAN) incorrectos".to_string())
                    } else {
                        Ok(collect_pending_offers_multi(
                            &g.snapshot.items,
                            &g.snapshot.contacts,
                            &g.snapshot.config,
                            &for_device_id,
                            &candidate_ips,
                        ))
                    }
                };
                match result {
                    Ok(offers) => {
                        send_json(&mut write_half, &WireResponse::PendingList { items: offers })
                            .await?;
                    }
                    Err(message) => {
                        send_json(&mut write_half, &WireResponse::Error { message }).await?;
                    }
                }
            }
            WireRequest::Download { item_id, auth_hash } => {
                let found = {
                    let g = inner.lock().unwrap();
                    if !g.snapshot.config.matches_auth_hash(auth_hash.as_deref()) {
                        Err("PIN o subred (VLAN) incorrectos".to_string())
                    } else {
                        g.snapshot
                            .items
                            .iter()
                            .find(|i| i.id == item_id && i.direction == ItemDirection::Outgoing)
                            .cloned()
                            .map(|item| (item, g.snapshot.config.clone()))
                            .ok_or_else(|| "Elemento no encontrado".to_string())
                    }
                };
                let (item, cfg) = match found {
                    Ok(pair) => pair,
                    Err(message) => {
                        send_json(&mut write_half, &WireResponse::Error { message }).await?;
                        continue;
                    }
                };
                let offer = item_to_offer(&item, &cfg);
                send_json(&mut write_half, &WireResponse::DownloadHeader { item: offer }).await?;
                if item.kind == ItemKind::File {
                    if let Some(path) = item.file_path {
                        let mut file = tokio::fs::File::open(&path)
                            .await
                            .with_context(|| format!("No se pudo abrir {}", path.display()))?;
                        let e2ee_key = cfg.e2ee_key();
                        let total_bytes = item.size_bytes;
                        let item_id_prog = item.id.clone();
                        let item_title_prog = item.title.clone();
                        {
                            let mut g = inner.lock().unwrap();
                            g.snapshot.active_transfers.insert(
                                item_id_prog.clone(),
                                TransferProgress {
                                    item_id: item_id_prog.clone(),
                                    title: item_title_prog.clone(),
                                    transferred: 0,
                                    total: total_bytes,
                                    outgoing: true,
                                },
                            );
                        }
                        let mut offset: u64 = 0;
                        let mut last_notify_bytes: u64 = 0;
                        let mut buf = vec![0u8; 64 * 1024];
                        let mut cancelled = false;
                        loop {
                            if inner.lock().unwrap().cancelled_items.contains(&item_id_prog) {
                                cancelled = true;
                                break;
                            }
                            let read = file.read(&mut buf).await?;
                            if read == 0 {
                                break;
                            }
                            if let Some(key) = &e2ee_key {
                                crate::model::xor_stream_cipher(
                                    &mut buf[..read],
                                    key,
                                    &item.id,
                                    offset,
                                );
                            }
                            write_half.write_all(&buf[..read]).await?;
                            offset += read as u64;
                            if offset.saturating_sub(last_notify_bytes) >= 256 * 1024
                                || offset >= total_bytes
                            {
                                last_notify_bytes = offset;
                                if let Ok(mut g) = inner.lock() {
                                    if let Some(p) = g.snapshot.active_transfers.get_mut(&item_id_prog)
                                    {
                                        p.transferred = offset;
                                    }
                                }
                                let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
                            }
                        }
                        if !cancelled {
                            write_half.flush().await?;
                        }
                        if let Ok(mut g) = inner.lock() {
                            g.snapshot.active_transfers.remove(&item_id_prog);
                        }
                        let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
                    }
                }
            }
            WireRequest::Ack {
                item_id,
                receiver_device_id,
                receiver_name,
                auth_hash,
            } => {
                let msg = {
                    let mut g = inner.lock().unwrap();
                    if !g.snapshot.config.matches_auth_hash(auth_hash.as_deref()) {
                        Err("PIN o subred (VLAN) incorrectos".to_string())
                    } else {
                        let now = now_unix();
                        let receiver_contact_id = g
                            .snapshot
                            .contacts
                            .iter()
                            .find(|c| {
                                c.device_id.as_deref() == Some(receiver_device_id.as_str())
                                    || c.matches_ip(&remote_ip)
                            })
                            .map(|c| c.id.clone());
                        let delivery_key = receiver_contact_id
                            .clone()
                            .unwrap_or_else(|| receiver_device_id.clone());

                        let mut notice_out = None;
                        if let Some(item) = g.snapshot.items.iter_mut().find(|i| i.id == item_id) {
                            if !item.target_contact_ids.is_empty() {
                                if !item.delivered_to_ids.contains(&delivery_key) {
                                    item.delivered_to_ids.push(delivery_key);
                                }
                                if !item.delivered_to_names.contains(&receiver_name) {
                                    item.delivered_to_names.push(receiver_name.clone());
                                }
                                let done = item
                                    .target_contact_ids
                                    .iter()
                                    .filter(|cid| item.delivered_to_ids.contains(*cid))
                                    .count();
                                let total = item.target_contact_ids.len();
                                if done >= total {
                                    item.status = ItemStatus::Delivered;
                                } else {
                                    item.status = ItemStatus::Pending;
                                }
                                item.updated_at = now;
                                item.error = None;
                                notice_out = Some(format!(
                                    "Entregado a {receiver_name} ({done}/{total}): {}",
                                    item.title
                                ));
                            } else {
                                item.status = ItemStatus::Delivered;
                                item.updated_at = now;
                                item.error = None;
                                if !item.delivered_to_names.contains(&receiver_name) {
                                    item.delivered_to_names.push(receiver_name.clone());
                                }
                                notice_out = Some(format!(
                                    "Entregado a {receiver_name}: {}",
                                    item.title
                                ));
                            }
                        }
                        if let Some(notice) = notice_out {
                            let _ = g.store.save_queue(&g.snapshot.items);
                            update_contact_presence(&mut g, &receiver_device_id, &remote_ip, None, now);
                            g.snapshot.last_event = Some(notice.clone());
                            Ok(Some(notice))
                        } else {
                            Ok(None)
                        }
                    }
                };
                match msg {
                    Ok(notice_opt) => {
                        send_json(&mut write_half, &WireResponse::AckOk { item_id }).await?;
                        if let Some(notice) = notice_opt {
                            let _ = event_tx.send(NetEvent::SnapshotUpdated(notice));
                        }
                    }
                    Err(message) => {
                        send_json(&mut write_half, &WireResponse::Error { message }).await?;
                    }
                }
            }
        }
    }
    Ok(())
}

async fn run_udp_discovery(
    udp_port: u16,
    inner: Arc<Mutex<CoreInner>>,
    event_tx: mpsc::UnboundedSender<NetEvent>,
) -> Result<()> {
    let socket = UdpSocket::bind(format!("0.0.0.0:{udp_port}"))
        .await
        .with_context(|| format!("No se pudo enlazar UDP {udp_port}"))?;
    socket.set_broadcast(true)?;
    let socket = Arc::new(socket);

    // Anuncio periódico ligero: más frecuente si hay envíos en cola, muy espaciado en reposo.
    let send_sock = Arc::clone(&socket);
    let send_inner = Arc::clone(&inner);
    tokio::spawn(async move {
        let broadcast_addr = format!("255.255.255.255:{udp_port}");
        loop {
            let (cfg, has_pending, my_ts_ip) = {
                let g = send_inner.lock().unwrap();
                let pending = g.snapshot.items.iter().any(|i| {
                    i.direction == ItemDirection::Outgoing && i.status == ItemStatus::Pending
                });
                (g.snapshot.config.clone(), pending, g.snapshot.tailscale_ip.clone())
            };
            let beacon = DiscoveryBeacon {
                version: PROTOCOL_VERSION,
                app: "RocaBuzon".to_string(),
                device_id: cfg.device_id.clone(),
                device_name: cfg.device_name.clone(),
                icon: cfg.icon.clone(),
                tcp_port: cfg.tcp_port,
                tailscale_ip: my_ts_ip,
                auth_hash: cfg.auth_hash(),
            };
            if let Ok(payload) = serde_json::to_vec(&beacon) {
                let _ = send_sock.send_to(&payload, &broadcast_addr).await;
            }
            let delay = if has_pending { 6 } else { 25 };
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
    });

    // Escucha de beacons de otros equipos en la LAN
    let mut buf = [0u8; 2048];
    loop {
        let (len, from) = socket.recv_from(&mut buf).await?;
        let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(&buf[..len]) else {
            continue;
        };
        if beacon.app != "RocaBuzon" {
            continue;
        }
        let ip = from.ip().to_string();
        let should_sync = {
            let mut g = inner.lock().unwrap();
            if beacon.device_id == g.snapshot.config.device_id {
                continue;
            }
            // Aislamiento tipo VLAN / PIN: ignorar equipos con diferente subred o contraseña
            if !g.snapshot.config.matches_auth_hash(beacon.auth_hash.as_deref()) {
                continue;
            }
            let now = now_unix();
            let is_new = !g.snapshot.discovered.contains_key(&beacon.device_id);
            let effective_ts = beacon
                .tailscale_ip
                .clone()
                .filter(|s| is_tailscale_ip(s))
                .or_else(|| is_tailscale_ip(&ip).then(|| ip.clone()));
            g.snapshot.discovered.insert(
                beacon.device_id.clone(),
                DiscoveredPeer {
                    device_id: beacon.device_id.clone(),
                    device_name: beacon.device_name.clone(),
                    icon: beacon.icon.clone(),
                    ip: ip.clone(),
                    tailscale_ip: effective_ts.clone(),
                    tcp_port: beacon.tcp_port,
                    last_seen: now,
                },
            );
            update_contact_presence(&mut g, &beacon.device_id, &ip, effective_ts.as_deref(), now);
            (is_new, g.snapshot.config.auto_sync)
        };
        if should_sync.0 {
            let _ = event_tx.send(NetEvent::SnapshotUpdated(format!(
                "Equipo detectado: {} ({ip})",
                beacon.device_name
            )));
            if should_sync.1 {
                let inner_c = Arc::clone(&inner);
                let tx_c = event_tx.clone();
                let tcp_port = beacon.tcp_port;
                tokio::spawn(async move {
                    let _ = sync_with_peer(&inner_c, &tx_c, &ip, tcp_port).await;
                });
            }
        }
    }
}

async fn sync_all_peers(
    inner: &Arc<Mutex<CoreInner>>,
    event_tx: &mpsc::UnboundedSender<NetEvent>,
    last_sync_by_addr: &mut HashMap<String, u64>,
    force: bool,
) {
    let targets: Vec<(String, u16)> = {
        let mut g = inner.lock().unwrap();
        g.snapshot.sync_in_progress = true;
        let my_id = g.snapshot.config.device_id.clone();
        let mut seen = HashMap::<String, u16>::new();
        for c in &g.snapshot.contacts {
            if c.device_id.as_deref() == Some(my_id.as_str()) {
                continue;
            }
            for (ip, port) in c.endpoints() {
                seen.entry(ip).or_insert(port);
            }
        }
        for p in g.snapshot.discovered.values() {
            if p.device_id == my_id {
                continue;
            }
            if !p.ip.trim().is_empty() {
                seen.entry(p.ip.clone()).or_insert(p.tcp_port);
            }
            if let Some(ts) = p.tailscale_ip.as_deref().filter(|s| !s.trim().is_empty()) {
                seen.entry(ts.to_string()).or_insert(p.tcp_port);
            }
        }
        seen.into_iter().collect()
    };

    let now = now_unix();
    let mut got_any = 0usize;
    for (ip, port) in targets {
        let key = format!("{ip}:{port}");
        if !force {
            if let Some(&last) = last_sync_by_addr.get(&key) {
                if now.saturating_sub(last) < 1 {
                    continue;
                }
            }
        }
        last_sync_by_addr.insert(key, now);
        if let Ok(count) = sync_with_peer(inner, event_tx, &ip, port).await {
            got_any += count;
        }
    }

    {
        let mut g = inner.lock().unwrap();
        g.snapshot.sync_in_progress = false;
        if force && got_any == 0 {
            g.snapshot.last_event = Some("Sincronización completada (sin pendientes nuevos)".to_string());
        }
    }
    let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
}

async fn notify_all_peers(inner: &Arc<Mutex<CoreInner>>) {
    let (cfg, my_ts_ip, my_auth, targets) = {
        let g = inner.lock().unwrap();
        let my_id = g.snapshot.config.device_id.clone();
        let mut seen = HashMap::<String, u16>::new();
        for c in &g.snapshot.contacts {
            if c.device_id.as_deref() == Some(my_id.as_str()) {
                continue;
            }
            for (ip, port) in c.endpoints() {
                seen.insert(ip, port);
            }
        }
        for p in g.snapshot.discovered.values() {
            if p.device_id == my_id {
                continue;
            }
            if !p.ip.trim().is_empty() {
                seen.entry(p.ip.clone()).or_insert(p.tcp_port);
            }
            if let Some(ts) = &p.tailscale_ip {
                if !ts.trim().is_empty() {
                    seen.entry(ts.clone()).or_insert(p.tcp_port);
                }
            }
        }
        (
            g.snapshot.config.clone(),
            g.snapshot.tailscale_ip.clone(),
            g.snapshot.config.auth_hash(),
            seen.into_iter().collect::<Vec<_>>(),
        )
    };

    for (ip, port) in targets {
        let req = WireRequest::Notify {
            version: PROTOCOL_VERSION,
            device_id: cfg.device_id.clone(),
            device_name: cfg.device_name.clone(),
            icon: cfg.icon.clone(),
            tcp_port: cfg.tcp_port,
            tailscale_ip: my_ts_ip.clone(),
            auth_hash: my_auth.clone(),
        };
        tokio::spawn(async move {
            let addr = format!("{ip}:{port}");
            let timeout_ms = if is_tailscale_ip(&ip) { 450 } else { 900 };
            if let Ok(Ok(stream)) =
                tokio::time::timeout(Duration::from_millis(timeout_ms), TcpStream::connect(&addr))
                    .await
            {
                let (_, mut write_half) = stream.into_split();
                let _ = send_json(&mut write_half, &req).await;
            }
        });
    }
}

async fn sync_with_peer(
    inner: &Arc<Mutex<CoreInner>>,
    event_tx: &mpsc::UnboundedSender<NetEvent>,
    ip: &str,
    port: u16,
) -> Result<usize> {
    let addr = format!("{ip}:{port}");
    let connect_timeout = if is_tailscale_ip(ip) {
        Duration::from_millis(450)
    } else {
        Duration::from_secs(2)
    };
    let connect = tokio::time::timeout(connect_timeout, TcpStream::connect(&addr)).await;
    let stream = match connect {
        Ok(Ok(s)) => s,
        _ => return Ok(0),
    };

    let (cfg, local_ip, my_ts_ip, my_auth) = {
        let g = inner.lock().unwrap();
        (
            g.snapshot.config.clone(),
            g.snapshot.local_ip.clone(),
            g.snapshot.tailscale_ip.clone(),
            g.snapshot.config.auth_hash(),
        )
    };

    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    // 1. Hello
    send_json(
        &mut write_half,
        &WireRequest::Hello {
            version: PROTOCOL_VERSION,
            device_id: cfg.device_id.clone(),
            device_name: cfg.device_name.clone(),
            icon: cfg.icon.clone(),
            tcp_port: cfg.tcp_port,
            tailscale_ip: my_ts_ip.clone(),
            auth_hash: my_auth.clone(),
        },
    )
    .await?;
    match read_json::<WireResponse, _>(&mut reader).await? {
        WireResponse::HelloAck {
            device_id,
            device_name,
            icon,
            tcp_port,
            tailscale_ip: remote_ts_ip,
            auth_hash: remote_auth,
            ..
        } => {
            if !cfg.matches_auth_hash(remote_auth.as_deref()) {
                return Ok(0);
            }
            if device_id == cfg.device_id {
                return Ok(0);
            }
            let mut g = inner.lock().unwrap();
            let now = now_unix();
            let effective_ts = remote_ts_ip
                .clone()
                .filter(|s| is_tailscale_ip(s))
                .or_else(|| is_tailscale_ip(ip).then(|| ip.to_string()));
            g.snapshot.discovered.insert(
                device_id.clone(),
                DiscoveredPeer {
                    device_id: device_id.clone(),
                    device_name,
                    icon,
                    ip: ip.to_string(),
                    tailscale_ip: effective_ts.clone(),
                    tcp_port,
                    last_seen: now,
                },
            );
            update_contact_presence(&mut g, &device_id, ip, effective_ts.as_deref(), now);
        }
        WireResponse::Error { .. } => return Ok(0),
        _ => return Ok(0),
    }

    // 2. ListPending (incluye tanto IP Wi-Fi como IP VPN para que el emisor nos reconozca por cualquiera)
    let mut my_ips = Vec::new();
    if !local_ip.trim().is_empty() {
        my_ips.push(local_ip.clone());
    }
    if let Some(ts) = &my_ts_ip {
        if !ts.trim().is_empty() && !my_ips.iter().any(|x| x == ts) {
            my_ips.push(ts.clone());
        }
    }
    send_json(
        &mut write_half,
        &WireRequest::ListPending {
            for_device_id: cfg.device_id.clone(),
            for_ip: local_ip,
            for_ips: my_ips,
            auth_hash: my_auth.clone(),
        },
    )
    .await?;
    let offers = match read_json::<WireResponse, _>(&mut reader).await? {
        WireResponse::PendingList { items } => items,
        WireResponse::Error { message } => anyhow::bail!(message),
        _ => Vec::new(),
    };

    let mut received_count = 0usize;
    for offer in offers {
        // Evitar duplicados si ya lo tenemos recibido
        let already_have = {
            let g = inner.lock().unwrap();
            g.snapshot
                .items
                .iter()
                .any(|i| i.id == offer.id && i.direction == ItemDirection::Incoming)
        };
        if already_have {
            send_json(
                &mut write_half,
                &WireRequest::Ack {
                    item_id: offer.id.clone(),
                    receiver_device_id: cfg.device_id.clone(),
                    receiver_name: cfg.device_name.clone(),
                    auth_hash: my_auth.clone(),
                },
            )
            .await?;
            let _ = read_json::<WireResponse, _>(&mut reader).await;
            continue;
        }

        // 3. Download
        send_json(
            &mut write_half,
            &WireRequest::Download {
                item_id: offer.id.clone(),
                auth_hash: my_auth.clone(),
            },
        )
        .await?;
        let header = match read_json::<WireResponse, _>(&mut reader).await? {
            WireResponse::DownloadHeader { item } => item,
            WireResponse::Error { message } => {
                eprintln!("[RocaBuzon] Error descargando {}: {message}", offer.title);
                continue;
            }
            _ => continue,
        };

        let mut saved_path: Option<PathBuf> = None;
        if header.kind == ItemKind::File {
            let dest = if let Some(rel) = header.relative_path.as_deref().filter(|s| !s.trim().is_empty()) {
                safe_relative_download_path(&cfg.download_dir, rel)
            } else {
                let file_name = header.file_name.as_deref().unwrap_or("archivo");
                unique_download_path(&cfg.download_dir, file_name)
            };
            let tmp = dest.with_extension("rbpart");
            if let Some(parent) = dest.parent() {
                let _ = tokio::fs::create_dir_all(parent).await;
            } else {
                let _ = tokio::fs::create_dir_all(&cfg.download_dir).await;
            }
            let mut file = tokio::fs::File::create(&tmp).await?;
            let e2ee_key = cfg.e2ee_key();
            let total_bytes = header.size_bytes;
            let dl_id = header.id.clone();
            {
                let mut g = inner.lock().unwrap();
                g.snapshot.active_transfers.insert(
                    dl_id.clone(),
                    TransferProgress {
                        item_id: dl_id.clone(),
                        title: header.title.clone(),
                        transferred: 0,
                        total: total_bytes,
                        outgoing: false,
                    },
                );
            }
            let mut offset: u64 = 0;
            let mut last_notify_bytes: u64 = 0;
            let mut remaining = header.size_bytes;
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 64 * 1024];

            while remaining > 0 {
                if inner.lock().unwrap().cancelled_items.contains(&dl_id) {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    if let Ok(mut g) = inner.lock() {
                        g.snapshot.active_transfers.remove(&dl_id);
                    }
                    let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
                    anyhow::bail!("Descarga cancelada: {}", header.title);
                }
                let to_read = (remaining as usize).min(buf.len());
                let n = reader.read(&mut buf[..to_read]).await?;
                if n == 0 {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    if let Ok(mut g) = inner.lock() {
                        g.snapshot.active_transfers.remove(&dl_id);
                    }
                    anyhow::bail!("Conexión cortada durante la descarga de {}", header.title);
                }
                if let Some(key) = &e2ee_key {
                    crate::model::xor_stream_cipher(&mut buf[..n], key, &header.id, offset);
                }
                hasher.update(&buf[..n]);
                file.write_all(&buf[..n]).await?;
                offset += n as u64;
                remaining -= n as u64;
                if offset.saturating_sub(last_notify_bytes) >= 256 * 1024 || remaining == 0 {
                    last_notify_bytes = offset;
                    if let Ok(mut g) = inner.lock() {
                        if let Some(p) = g.snapshot.active_transfers.get_mut(&dl_id) {
                            p.transferred = offset;
                        }
                    }
                    let _ = event_tx.send(NetEvent::SnapshotUpdated(String::new()));
                }
            }
            file.flush().await?;
            drop(file);
            if let Ok(mut g) = inner.lock() {
                g.snapshot.active_transfers.remove(&dl_id);
            }

            let got_hash = hex_encode(&hasher.finalize());
            if let Some(expected) = &header.sha256 {
                if !expected.is_empty() && &got_hash != expected {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    anyhow::bail!("SHA-256 no coincide para {}", header.title);
                }
            }
            tokio::fs::rename(&tmp, &dest).await?;
            saved_path = Some(dest);
        }

        // Registrar en buzón local como recibido
        let display_sender = {
            let mut g = inner.lock().unwrap();
            let friendly = g
                .snapshot
                .contacts
                .iter()
                .find(|c| {
                    c.device_id.as_deref() == Some(header.sender_device_id.as_str())
                        || c.matches_ip(ip)
                })
                .map(|c| c.name.clone())
                .unwrap_or_else(|| header.sender_name.clone());
            let now = now_unix();
            g.snapshot.items.insert(
                0,
                QueueItem {
                    id: header.id.clone(),
                    direction: ItemDirection::Incoming,
                    kind: header.kind,
                    title: header.title.clone(),
                    message_text: header.message_text.clone(),
                    file_path: saved_path,
                    file_name: header.file_name.clone(),
                    relative_path: header.relative_path.clone(),
                    size_bytes: header.size_bytes,
                    sha256: header.sha256.clone(),
                    peer_id: Some(header.sender_device_id.clone()),
                    peer_name: friendly.clone(),
                    peer_ip: Some(ip.to_string()),
                    group_id: None,
                    target_contact_ids: Vec::new(),
                    delivered_to_ids: Vec::new(),
                    delivered_to_names: Vec::new(),
                    status: ItemStatus::Received,
                    created_at: header.created_at,
                    updated_at: now,
                    error: None,
                },
            );
            let _ = g.store.save_queue(&g.snapshot.items);
            let notice = format!("Recibido de {friendly}: {}", header.title);
            g.snapshot.last_event = Some(notice.clone());
            notice
        };

        // 4. ACK al emisor
        send_json(
            &mut write_half,
            &WireRequest::Ack {
                item_id: header.id,
                receiver_device_id: cfg.device_id.clone(),
                receiver_name: cfg.device_name.clone(),
                auth_hash: my_auth.clone(),
            },
        )
        .await?;
        let _ = read_json::<WireResponse, _>(&mut reader).await;

        received_count += 1;
        if cfg.notifications_enabled {
            crate::state::show_windows_toast("RocaBuzon", &display_sender);
        }
        let _ = event_tx.send(NetEvent::SnapshotUpdated(display_sender));
    }

    Ok(received_count)
}

#[allow(dead_code)]
pub fn collect_pending_offers(
    items: &[QueueItem],
    contacts: &[Contact],
    cfg: &AppConfig,
    for_device_id: &str,
    for_ip: &str,
) -> Vec<PendingOffer> {
    collect_pending_offers_multi(items, contacts, cfg, for_device_id, &[for_ip.to_string()])
}

pub fn collect_pending_offers_multi(
    items: &[QueueItem],
    contacts: &[Contact],
    cfg: &AppConfig,
    for_device_id: &str,
    for_ips: &[String],
) -> Vec<PendingOffer> {
    let matches_any_ip = |target_ip: &str| for_ips.iter().any(|ip| ip == target_ip);

    items
        .iter()
        .filter(|i| i.direction == ItemDirection::Outgoing && i.status == ItemStatus::Pending)
        .filter(|i| {
            // Envío a grupo: cada miembro lo recibe independientemente sin marcar como entregado a los demás
            if !i.target_contact_ids.is_empty() {
                let matched_member = i.target_contact_ids.iter().find(|cid| {
                    if *cid == for_device_id {
                        return true;
                    }
                    contacts.iter().find(|c| &c.id == *cid).is_some_and(|c| {
                        c.device_id.as_deref() == Some(for_device_id)
                            || for_ips.iter().any(|ip| c.matches_ip(ip))
                    })
                });
                return match matched_member {
                    Some(cid) => {
                        !i.delivered_to_ids.contains(cid)
                            && !i.delivered_to_ids.iter().any(|d| d == for_device_id)
                    }
                    None => false,
                };
            }

            match &i.peer_id {
                None => true,
                Some(target_id) => {
                    if target_id == for_device_id {
                        return true;
                    }
                    if let Some(pip) = i.peer_ip.as_deref() {
                        if matches_any_ip(pip) {
                            return true;
                        }
                    }
                    if let Some(c) = contacts.iter().find(|c| &c.id == target_id) {
                        return c.device_id.as_deref() == Some(for_device_id)
                            || for_ips.iter().any(|ip| c.matches_ip(ip));
                    }
                    false
                }
            }
        })
        .map(|i| item_to_offer(i, cfg))
        .collect()
}

fn item_to_offer(item: &QueueItem, cfg: &AppConfig) -> PendingOffer {
    PendingOffer {
        id: item.id.clone(),
        kind: item.kind,
        title: item.title.clone(),
        message_text: item.message_text.clone(),
        file_name: item.file_name.clone(),
        relative_path: item.relative_path.clone(),
        size_bytes: item.size_bytes,
        sha256: item.sha256.clone(),
        sender_device_id: cfg.device_id.clone(),
        sender_name: cfg.device_name.clone(),
        created_at: item.created_at,
    }
}

fn refresh_local_addresses(inner: &Arc<Mutex<CoreInner>>) {
    let lan_ip = detect_local_ip();
    let ts_ip = detect_tailscale_ip();
    if let Ok(mut g) = inner.lock() {
        g.snapshot.local_ip = lan_ip;
        g.snapshot.tailscale_ip = ts_ip;
    }
}

fn update_contact_presence(
    g: &mut CoreInner,
    device_id: &str,
    ip: &str,
    announced_tailscale_ip: Option<&str>,
    now: u64,
) {
    let mut changed = false;
    let incoming_is_ts = is_tailscale_ip(ip);

    for c in &mut g.snapshot.contacts {
        if c.device_id.as_deref() == Some(device_id) || c.matches_ip(ip) {
            c.last_seen = now;
            if c.device_id.is_none() {
                c.device_id = Some(device_id.to_string());
                changed = true;
            }
            if incoming_is_ts {
                if c.tailscale_ip.as_deref() != Some(ip) {
                    c.tailscale_ip = Some(ip.to_string());
                    changed = true;
                }
            } else if c.device_id.as_deref() == Some(device_id) && c.ip != ip && !ip.is_empty() {
                c.ip = ip.to_string();
                changed = true;
            }
            if let Some(ts) = announced_tailscale_ip.filter(|s| is_tailscale_ip(s)) {
                if c.tailscale_ip.as_deref() != Some(ts) {
                    c.tailscale_ip = Some(ts.to_string());
                    changed = true;
                }
            }
        }
    }
    if changed {
        let _ = g.store.save_contacts(&g.snapshot.contacts);
    }
}

async fn send_json<T: serde::Serialize, W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    msg: &T,
) -> Result<()> {
    let mut data = serde_json::to_vec(msg)?;
    data.push(b'\n');
    writer.write_all(&data).await?;
    writer.flush().await?;
    Ok(())
}

async fn read_json<T: serde::de::DeserializeOwned, R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
) -> Result<T> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).await?;
    if n == 0 {
        anyhow::bail!("Conexión cerrada por el peer");
    }
    Ok(serde_json::from_str(line.trim())?)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_item(id: &str, peer_id: Option<&str>, peer_ip: Option<&str>, status: ItemStatus) -> QueueItem {
        QueueItem {
            id: id.into(),
            direction: ItemDirection::Outgoing,
            kind: ItemKind::Message,
            title: id.into(),
            message_text: Some("hola".into()),
            file_path: None,
            file_name: None,
            relative_path: None,
            size_bytes: 4,
            sha256: None,
            peer_id: peer_id.map(str::to_string),
            peer_name: "Test".into(),
            peer_ip: peer_ip.map(str::to_string),
            group_id: None,
            target_contact_ids: Vec::new(),
            delivered_to_ids: Vec::new(),
            delivered_to_names: Vec::new(),
            status,
            created_at: 1,
            updated_at: 1,
            error: None,
        }
    }

    #[test]
    fn pending_offers_filter_by_contact_and_ip() {
        let cfg = AppConfig::new_default(PathBuf::from("."));
        let contacts = vec![Contact {
            id: "sister".into(),
            name: "Hermana".into(),
            ip: "192.168.1.42".into(),
            tailscale_ip: Some("100.88.10.5".into()),
            port: 42778,
            icon: "sister".into(),
            device_id: Some("dev-sister".into()),
            notes: "".into(),
            favorite: false,
            last_seen: 0,
        }];
        let items = vec![
            make_item("broadcast", None, None, ItemStatus::Pending),
            make_item("for-sister-ip", Some("sister"), Some("192.168.1.42"), ItemStatus::Pending),
            make_item("for-other", Some("other"), Some("192.168.1.99"), ItemStatus::Pending),
            make_item("already-done", None, None, ItemStatus::Delivered),
        ];

        let sister_offers = collect_pending_offers(&items, &contacts, &cfg, "dev-sister", "192.168.1.42");
        let ids: Vec<_> = sister_offers.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, vec!["broadcast", "for-sister-ip"]);

        // Connecting from Tailscale IP without matching device_id still matches the contact
        let sister_ts_offers = collect_pending_offers(&items, &contacts, &cfg, "other-id", "100.88.10.5");
        let ts_ids: Vec<_> = sister_ts_offers.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ts_ids, vec!["broadcast", "for-sister-ip"]);

        let other_offers = collect_pending_offers(&items, &contacts, &cfg, "dev-other", "192.168.1.99");
        let other_ids: Vec<_> = other_offers.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(other_ids, vec!["broadcast", "for-other"]);

        let stranger_offers = collect_pending_offers(&items, &contacts, &cfg, "dev-stranger", "192.168.1.200");
        let stranger_ids: Vec<_> = stranger_offers.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(stranger_ids, vec!["broadcast"]);
    }

    #[test]
    fn tailscale_ip_range_detection() {
        assert!(is_tailscale_ip("100.64.0.1"));
        assert!(is_tailscale_ip("100.100.100.100"));
        assert!(is_tailscale_ip("100.127.255.254"));
        assert!(!is_tailscale_ip("100.63.255.255"));
        assert!(!is_tailscale_ip("100.128.0.1"));
        assert!(!is_tailscale_ip("192.168.1.42"));
        assert!(!is_tailscale_ip("not-an-ip"));
    }

    #[test]
    fn contact_keeps_lan_and_tailscale_ips_separate() {
        let mut c = Contact {
            id: "sister".into(),
            name: "Hermana".into(),
            ip: "192.168.1.42".into(),
            tailscale_ip: None,
            port: 42778,
            icon: "sister".into(),
            device_id: Some("dev-sister".into()),
            notes: String::new(),
            favorite: false,
            last_seen: 0,
        };
        assert_eq!(c.endpoints(), vec![("192.168.1.42".to_string(), 42778)]);
        c.tailscale_ip = Some("100.90.1.7".into());
        assert_eq!(
            c.endpoints(),
            vec![
                ("192.168.1.42".to_string(), 42778),
                ("100.90.1.7".to_string(), 42778)
            ]
        );
        assert!(c.matches_ip("192.168.1.42"));
        assert!(c.matches_ip("100.90.1.7"));
        assert!(!c.matches_ip("10.0.0.5"));
    }

    #[test]
    fn vlan_pin_auth_hash_isolates_networks() {
        let mut open = AppConfig::new_default(PathBuf::from("."));
        assert!(open.auth_hash().is_none());
        assert!(open.matches_auth_hash(None));

        open.vlan_name = "Casa".into();
        open.network_pin = "1234".into();
        let h1 = open.auth_hash().expect("should have hash");
        assert!(!open.matches_auth_hash(None));

        let mut same = AppConfig::new_default(PathBuf::from("."));
        same.vlan_name = "  casa ".into();
        same.network_pin = "1234".into();
        assert!(same.matches_auth_hash(Some(&h1)));

        let mut wrong_pin = same.clone();
        wrong_pin.network_pin = "9999".into();
        assert!(!wrong_pin.matches_auth_hash(Some(&h1)));

        let mut wrong_vlan = same;
        wrong_vlan.vlan_name = "oficina".into();
        assert!(!wrong_vlan.matches_auth_hash(Some(&h1)));
    }

    #[test]
    fn group_item_delivers_independently_per_member() {
        let cfg = AppConfig::new_default(PathBuf::from("."));
        let contacts = vec![
            Contact {
                id: "c1".into(),
                name: "Ana".into(),
                ip: "192.168.1.10".into(),
                tailscale_ip: None,
                port: 42778,
                icon: "sister".into(),
                device_id: Some("d1".into()),
                notes: "".into(),
                favorite: false,
                last_seen: 0,
            },
            Contact {
                id: "c2".into(),
                name: "Luis".into(),
                ip: "192.168.1.11".into(),
                tailscale_ip: None,
                port: 42778,
                icon: "pc".into(),
                device_id: Some("d2".into()),
                notes: "".into(),
                favorite: false,
                last_seen: 0,
            },
        ];

        let mut item = make_item("grp-file", None, None, ItemStatus::Pending);
        item.group_id = Some("g1".into());
        item.target_contact_ids = vec!["c1".into(), "c2".into()];
        let items = vec![item.clone()];

        // Both Ana and Luis see the item initially
        assert_eq!(collect_pending_offers(&items, &contacts, &cfg, "d1", "192.168.1.10").len(), 1);
        assert_eq!(collect_pending_offers(&items, &contacts, &cfg, "d2", "192.168.1.11").len(), 1);

        // Ana downloads & ACKs -> only Luis still sees it!
        item.delivered_to_ids.push("c1".into());
        item.delivered_to_names.push("Ana".into());
        assert_eq!(item.delivery_badge(), "Parcial (1/2)");
        let items_after_ana = vec![item.clone()];
        assert_eq!(collect_pending_offers(&items_after_ana, &contacts, &cfg, "d1", "192.168.1.10").len(), 0);
        assert_eq!(collect_pending_offers(&items_after_ana, &contacts, &cfg, "d2", "192.168.1.11").len(), 1);

        // Luis downloads & ACKs -> complete!
        item.delivered_to_ids.push("c2".into());
        assert_eq!(item.delivery_badge(), "Entregado (2/2)");
    }
}

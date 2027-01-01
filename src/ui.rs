use crate::icons::icon_svg;
use crate::model::{
    AppSnapshot, Contact, DeviceGroup, ICON_PRESETS, ItemDirection, ItemKind, ItemStatus, NetEvent,
    QueueItem, StatusFilter, format_bytes, format_relative_time, now_unix,
};
use crate::state::SharedCore;
use crate::theme::{THEME_IDS, ThemePalette, theme_palette};
use gpui::{
    App, ClipboardItem, Context, ExternalPaths, FocusHandle, Focusable, Image, ImageFormat,
    InteractiveElement, IntoElement, KeyDownEvent, ObjectFit, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, px, rgb,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

// Legacy palette constants (superseded by src/theme.rs)
#[allow(dead_code)]
#[allow(dead_code)]
const BG_MAIN: u32 = 0x0b0f14;
#[allow(dead_code)]
const BG_SIDEBAR: u32 = 0x0f151d;
#[allow(dead_code)]
const BG_CARD: u32 = 0x121a24;
#[allow(dead_code)]
const BG_CARD_HOVER: u32 = 0x192331;
#[allow(dead_code)]
const BG_INPUT: u32 = 0x0d131b;
#[allow(dead_code)]
const BG_MODAL: u32 = 0x121a24;
#[allow(dead_code)]
const BORDER: u32 = 0x1d2735;
#[allow(dead_code)]
const BORDER_FOCUS: u32 = 0x3b82f6;
#[allow(dead_code)]
const TEXT_PRIMARY: u32 = 0xe8edf5;
#[allow(dead_code)]
const TEXT_SECONDARY: u32 = 0x93a3b8;
#[allow(dead_code)]
const TEXT_MUTED: u32 = 0x5d6d82;
#[allow(dead_code)]
const ACCENT_BLUE: u32 = 0x3b82f6;
#[allow(dead_code)]
const ACCENT_BLUE_HOVER: u32 = 0x2563eb;
#[allow(dead_code)]
const ACCENT_EMERALD: u32 = 0x10b981;
#[allow(dead_code)]
const ACCENT_AMBER: u32 = 0xf59e0b;
#[allow(dead_code)]
const ACCENT_ROSE: u32 = 0xe55b73;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveField {
    Search,
    ContactName,
    ContactIp,
    ContactTailscaleIp,
    ContactPort,
    ContactNotes,
    GroupName,
    MessageText,
    SettingsName,
    SettingsVlan,
    SettingsPin,
    SettingsTcpPort,
    SettingsUdpPort,
    ChatInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainViewMode {
    Inbox,
    Chat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingPayload {
    Files(Vec<PathBuf>),
    FolderFiles {
        folder_name: String,
        files: Vec<(PathBuf, String)>,
    },
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ModalKind {
    None,
    ContactForm { editing_id: Option<String> },
    GroupForm { editing_id: Option<String> },
    MessageForm,
    RecipientPicker,
    SettingsForm,
    ConfirmClose,
    PhotoViewer {
        title: String,
        path: PathBuf,
        size_bytes: u64,
    },
}

pub struct RocaBuzonApp {
    core: Arc<SharedCore>,
    snapshot: AppSnapshot,
    logo_image: Arc<Image>,
    selected_contact_id: Option<String>,
    main_mode: MainViewMode,
    chat_draft: String,
    status_filter: StatusFilter,
    search_query: String,

    modal: ModalKind,
    active_field: Option<ActiveField>,
    focus_handle: FocusHandle,

    // Contact form state
    form_name: String,
    form_ip: String,
    form_tailscale_ip: String,
    form_port: String,
    form_icon: String,
    form_notes: String,
    form_error: Option<String>,

    // Message form state
    msg_target_id: Option<String>,
    msg_text: String,

    // Staged content ("choose content first -> then recipient")
    pending_payload: Option<PendingPayload>,

    // Settings form state
    cfg_name: String,
    cfg_icon: String,
    cfg_download_dir: PathBuf,
    cfg_auto_sync: bool,
    cfg_vlan_name: String,
    cfg_network_pin: String,
    cfg_tcp_port: String,
    cfg_udp_port: String,
    cfg_history_retention_hours: u64,
    cfg_refresh_interval_secs: u64,
    cfg_receive_mode: String,
    cfg_notifications_enabled: bool,
    cfg_minimize_to_tray: bool,
    cfg_start_with_windows: bool,
    cfg_theme: String,

    // Group form state
    grp_name: String,
    grp_icon: String,
    grp_member_ids: Vec<String>,

    // Close confirmation bypass flag
    force_close: bool,

    // In-app photo viewer cache
    preview_image: Option<Arc<Image>>,
    staged_thumb_cache: Option<(PathBuf, Arc<Image>)>,
    card_thumbs: std::collections::HashMap<PathBuf, Arc<Image>>,

    // Lightweight UI animation & caret state
    cursor_blink_on: bool,
    empty_anim_phase: f32,
    empty_anim_start: std::time::Instant,
}

impl Focusable for RocaBuzonApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RocaBuzonApp {
    pub fn new(
        core: Arc<SharedCore>,
        event_rx: mpsc::UnboundedReceiver<NetEvent>,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapshot = core.snapshot();
        let cfg = snapshot.config.clone();
        let focus_handle = cx.focus_handle();

        // Poll lightweight network events without blocking GPUI.
        let core_poll = Arc::clone(&core);
        let mut rx = event_rx;
        cx.spawn(async move |this, cx| {
            let mut last_blink = std::time::Instant::now();
            let mut fast_mode = true;
            loop {
                let wait = if fast_mode {
                    Duration::from_millis(16) // ~60 FPS only while empty state radar is visible
                } else {
                    Duration::from_millis(180)
                };
                cx.background_executor().timer(wait).await;

                let mut dirty = false;
                while let Ok(_evt) = rx.try_recv() {
                    dirty = true;
                }
                let snap_opt = if dirty {
                    Some(core_poll.snapshot())
                } else {
                    None
                };
                let blink_due = last_blink.elapsed() >= Duration::from_millis(530);
                if blink_due {
                    last_blink = std::time::Instant::now();
                }

                let mut next_fast = false;
                let ok = this.update(cx, |view, cx| {
                    let mut need_notify = false;
                    if let Some(snap) = snap_opt {
                        view.snapshot = snap;
                        need_notify = true;
                    }
                    if view.active_field.is_some() && blink_due {
                        view.cursor_blink_on = !view.cursor_blink_on;
                        need_notify = true;
                    }
                    let show_radar =
                        view.main_mode == MainViewMode::Inbox && view.snapshot.items.is_empty();
                    next_fast = show_radar;
                    if show_radar {
                        view.empty_anim_phase = view.empty_anim_start.elapsed().as_secs_f32();
                        need_notify = true;
                    }
                    if need_notify {
                        cx.notify();
                    }
                });
                if ok.is_err() {
                    break;
                }
                fast_mode = next_fast;
            }
        })
        .detach();

        let logo_image = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../assets/rocabuzon_mailbox.png").to_vec(),
        ));

        Self {
            core,
            snapshot,
            logo_image,
            selected_contact_id: None,
            main_mode: MainViewMode::Inbox,
            chat_draft: String::new(),
            status_filter: StatusFilter::All,
            search_query: String::new(),
            modal: ModalKind::None,
            active_field: None,
            focus_handle,
            form_name: String::new(),
            form_ip: String::new(),
            form_tailscale_ip: String::new(),
            form_port: cfg.tcp_port.to_string(),
            form_icon: "sister".to_string(),
            form_notes: String::new(),
            form_error: None,
            msg_target_id: None,
            msg_text: String::new(),
            pending_payload: None,
            cfg_name: cfg.device_name,
            cfg_icon: cfg.icon,
            cfg_download_dir: cfg.download_dir,
            cfg_auto_sync: cfg.auto_sync,
            cfg_vlan_name: cfg.vlan_name,
            cfg_network_pin: cfg.network_pin,
            cfg_tcp_port: cfg.tcp_port.to_string(),
            cfg_udp_port: cfg.udp_port.to_string(),
            cfg_history_retention_hours: cfg.history_retention_hours,
            cfg_refresh_interval_secs: cfg.refresh_interval_secs,
            cfg_receive_mode: cfg.receive_mode,
            cfg_notifications_enabled: cfg.notifications_enabled,
            cfg_minimize_to_tray: cfg.minimize_to_tray,
            cfg_start_with_windows: cfg.start_with_windows,
            cfg_theme: theme_palette(&cfg.theme).id.to_string(),
            grp_name: String::new(),
            grp_icon: "family".to_string(),
            grp_member_ids: Vec::new(),
            force_close: false,
            preview_image: None,
            staged_thumb_cache: None,
            card_thumbs: std::collections::HashMap::new(),
            cursor_blink_on: true,
            empty_anim_phase: 0.0,
            empty_anim_start: std::time::Instant::now(),
        }
    }

    pub fn handle_close_request(&mut self, cx: &mut Context<Self>) -> bool {
        if self.force_close {
            crate::tray::remove_tray();
            return true;
        }
        #[cfg(target_os = "windows")]
        if self.core.snapshot().config.minimize_to_tray && crate::tray::hide_main_window() {
            return false;
        }
        let pending = self.core.pending_outgoing_count();
        if pending > 0 {
            self.modal = ModalKind::ConfirmClose;
            self.active_field = None;
            cx.notify();
            return false;
        }
        crate::tray::remove_tray();
        true
    }

    fn palette(&self) -> ThemePalette {
        theme_palette(&self.cfg_theme)
    }

    fn switch_row(
        &self,
        id: &'static str,
        title: &'static str,
        subtitle: &'static str,
        checked: bool,
        th: ThemePalette,
        on_toggle: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w_full()
            .py_2()
            .px_2p5()
            .rounded_md()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(th.bg_card_hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                on_toggle(this, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(th.text_primary))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(th.text_muted))
                            .child(subtitle),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w(px(44.0))
                    .h(px(24.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(rgb(if checked { th.accent } else { th.switch_off }))
                    .child(
                        div()
                            .absolute()
                            .top(px(3.0))
                            .left(px(if checked { 23.0 } else { 3.0 }))
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.snapshot = self.core.snapshot();
        cx.notify();
    }

    fn send_chat_draft(&mut self, cx: &mut Context<Self>) {
        let text = self.chat_draft.trim().to_string();
        if text.is_empty() {
            return;
        }
        let target = self.selected_contact_id.clone();
        if self.core.enqueue_message(text, target).is_ok() {
            self.chat_draft.clear();
            self.refresh(cx);
        }
    }

    fn open_photo_viewer(&mut self, title: String, path: PathBuf, size_bytes: u64, cx: &mut Context<Self>) {
        let Some(fmt) = image_format_for_path(&path) else {
            open_in_file_manager(&path);
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.preview_image = Some(Arc::new(Image::from_bytes(fmt, bytes)));
                self.modal = ModalKind::PhotoViewer {
                    title,
                    path,
                    size_bytes,
                };
                self.active_field = None;
                cx.notify();
            }
            Err(e) => {
                self.core
                    .set_event(format!("No se pudo abrir la foto: {e}"));
                self.refresh(cx);
            }
        }
    }

    fn is_contact_online(&self, contact: &Contact) -> bool {
        let now = now_unix();
        if let Some(id) = &contact.device_id {
            if let Some(p) = self.snapshot.discovered.get(id) {
                if now.saturating_sub(p.last_seen) <= 65 {
                    return true;
                }
            }
        }
        self.snapshot
            .discovered
            .values()
            .any(|p| {
                (contact.matches_ip(&p.ip)
                    || p.tailscale_ip
                        .as_deref()
                        .is_some_and(|ts| contact.matches_ip(ts)))
                    && now.saturating_sub(p.last_seen) <= 65
            })
    }

    fn open_add_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalKind::ContactForm { editing_id: None };
        self.form_name.clear();
        self.form_ip.clear();
        self.form_tailscale_ip.clear();
        self.form_port = self.snapshot.config.tcp_port.to_string();
        self.form_icon = "sister".to_string();
        self.form_notes.clear();
        self.form_error = None;
        self.active_field = Some(ActiveField::ContactName);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_edit_contact(&mut self, contact: Contact, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalKind::ContactForm {
            editing_id: Some(contact.id),
        };
        self.form_name = contact.name;
        self.form_ip = contact.ip;
        self.form_tailscale_ip = contact.tailscale_ip.unwrap_or_default();
        self.form_port = contact.port.to_string();
        self.form_icon = contact.icon;
        self.form_notes = contact.notes;
        self.form_error = None;
        self.active_field = Some(ActiveField::ContactName);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_message_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalKind::MessageForm;
        self.msg_target_id = self.selected_contact_id.clone();
        self.msg_text.clear();
        self.form_error = None;
        self.active_field = Some(ActiveField::MessageText);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_settings_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cfg = self.snapshot.config.clone();
        self.cfg_name = cfg.device_name;
        self.cfg_icon = cfg.icon;
        self.cfg_download_dir = cfg.download_dir;
        self.cfg_auto_sync = cfg.auto_sync;
        self.cfg_vlan_name = cfg.vlan_name;
        self.cfg_network_pin = cfg.network_pin;
        self.cfg_tcp_port = cfg.tcp_port.to_string();
        self.cfg_udp_port = cfg.udp_port.to_string();
        self.cfg_history_retention_hours = cfg.history_retention_hours;
        self.cfg_refresh_interval_secs = cfg.refresh_interval_secs;
        self.cfg_receive_mode = cfg.receive_mode;
        self.cfg_notifications_enabled = cfg.notifications_enabled;
        self.cfg_minimize_to_tray = cfg.minimize_to_tray;
        self.cfg_start_with_windows = cfg.start_with_windows;
        self.cfg_theme = theme_palette(&cfg.theme).id.to_string();
        self.form_error = None;
        self.modal = ModalKind::SettingsForm;
        self.active_field = Some(ActiveField::SettingsName);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_add_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalKind::GroupForm { editing_id: None };
        self.grp_name.clear();
        self.grp_icon = "family".to_string();
        self.grp_member_ids.clear();
        self.form_error = None;
        self.active_field = Some(ActiveField::GroupName);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn open_edit_group(&mut self, group: DeviceGroup, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = ModalKind::GroupForm {
            editing_id: Some(group.id),
        };
        self.grp_name = group.name;
        self.grp_icon = group.icon;
        self.grp_member_ids = group.member_ids;
        self.form_error = None;
        self.active_field = Some(ActiveField::GroupName);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn submit_group(&mut self, cx: &mut Context<Self>) {
        let editing_id = match &self.modal {
            ModalKind::GroupForm { editing_id } => editing_id.clone(),
            _ => None,
        };
        let group = DeviceGroup {
            id: editing_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            name: self.grp_name.clone(),
            icon: self.grp_icon.clone(),
            member_ids: self.grp_member_ids.clone(),
        };
        match self.core.save_group(group) {
            Ok(()) => {
                self.modal = ModalKind::None;
                self.active_field = None;
                self.form_error = None;
                self.refresh(cx);
            }
            Err(e) => {
                self.form_error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn submit_contact(&mut self, cx: &mut Context<Self>) {
        let port = self.form_port.trim().parse::<u16>().unwrap_or(self.snapshot.config.tcp_port);
        let editing_id = match &self.modal {
            ModalKind::ContactForm { editing_id } => editing_id.clone(),
            _ => None,
        };
        let existing_meta = editing_id
            .as_ref()
            .and_then(|id| self.snapshot.contacts.iter().find(|c| &c.id == id))
            .map(|c| (c.device_id.clone(), c.favorite, c.last_seen));

        let contact = Contact {
            id: editing_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            name: self.form_name.clone(),
            ip: self.form_ip.clone(),
            tailscale_ip: {
                let ts = self.form_tailscale_ip.trim();
                (!ts.is_empty()).then(|| ts.to_string())
            },
            port,
            icon: self.form_icon.clone(),
            device_id: existing_meta.as_ref().and_then(|m| m.0.clone()),
            notes: self.form_notes.clone(),
            favorite: existing_meta.as_ref().map(|m| m.1).unwrap_or(false),
            last_seen: existing_meta.as_ref().map(|m| m.2).unwrap_or(0),
        };
        match self.core.save_contact(contact) {
            Ok(()) => {
                self.modal = ModalKind::None;
                self.active_field = None;
                self.form_error = None;
                self.refresh(cx);
            }
            Err(e) => {
                self.form_error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn submit_message(&mut self, cx: &mut Context<Self>) {
        let trimmed = self.msg_text.trim().to_string();
        if trimmed.is_empty() {
            self.form_error = Some("El texto no puede estar vacío".to_string());
            cx.notify();
            return;
        }
        self.pending_payload = Some(PendingPayload::Text(trimmed));
        self.msg_text.clear();
        self.form_error = None;
        self.active_field = None;
        self.modal = ModalKind::RecipientPicker;
        cx.notify();
    }

    fn confirm_pending_send(&mut self, target_id: Option<String>, cx: &mut Context<Self>) {
        self.confirm_pending_send_ex(target_id, None, cx);
    }

    fn confirm_pending_send_ex(
        &mut self,
        target_id: Option<String>,
        group_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(payload) = self.pending_payload.take() else {
            self.modal = ModalKind::None;
            cx.notify();
            return;
        };
        match payload {
            PendingPayload::Files(paths) => {
                let mut count = 0usize;
                for path in paths {
                    let res = if let Some(gid) = &group_id {
                        self.core.enqueue_file_to_group(path, gid.clone())
                    } else {
                        self.core.enqueue_file(path, target_id.clone())
                    };
                    if res.is_ok() {
                        count += 1;
                    }
                }
                if count > 0 {
                    self.core
                        .set_event(format!("{count} archivo(s) añadidos a la cola de salida"));
                }
            }
            PendingPayload::FolderFiles { folder_name, files } => {
                let mut count = 0usize;
                for (path, rel_path) in files {
                    let res = if let Some(gid) = &group_id {
                        self.core
                            .enqueue_file_with_rel_to_group(path, Some(rel_path), gid.clone())
                    } else {
                        self.core
                            .enqueue_file_with_rel(path, target_id.clone(), Some(rel_path))
                    };
                    if res.is_ok() {
                        count += 1;
                    }
                }
                if count > 0 {
                    self.core.set_event(format!(
                        "Carpeta \"{folder_name}\" en cola ({count} archivos sueltos, sin ZIP)"
                    ));
                }
            }
            PendingPayload::Text(text) => {
                if let Some(gid) = group_id {
                    let _ = self.core.enqueue_message_to_group(text, gid);
                } else {
                    let _ = self.core.enqueue_message(text, target_id);
                }
            }
        }
        self.modal = ModalKind::None;
        self.active_field = None;
        self.refresh(cx);
    }

    fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            if let Some(text) = item.text() {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    self.pending_payload = Some(PendingPayload::Text(trimmed));
                    self.modal = ModalKind::RecipientPicker;
                    self.active_field = None;
                    cx.notify();
                    return;
                }
            }
        }
        self.core
            .set_event("El portapapeles está vacío o no contiene texto");
        self.refresh(cx);
    }

    fn pick_and_send_folder(&mut self, cx: &mut Context<Self>) {
        let core = Arc::clone(&self.core);
        cx.spawn(async move |this, cx| {
            let folder = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Seleccionar carpeta para enviar en RocaBuzon")
                        .pick_folder()
                })
                .await;
            let Some(folder_path) = folder else { return };

            core.set_event("Leyendo archivos de la carpeta...");
            let snap_busy = core.snapshot();
            let _ = this.update(cx, |view, cx| {
                view.snapshot = snap_busy;
                cx.notify();
            });

            let collected = cx
                .background_executor()
                .spawn(async move {
                    let folder_name = folder_path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("carpeta")
                        .to_string();
                    let files = collect_folder_files(&folder_path);
                    (folder_name, files)
                })
                .await;

            let (folder_name, files) = collected;
            if files.is_empty() {
                core.set_event("La carpeta seleccionada está vacía");
                let snap = core.snapshot();
                let _ = this.update(cx, |view, cx| {
                    view.snapshot = snap;
                    cx.notify();
                });
                return;
            }

            let _ = this.update(cx, |view, cx| {
                view.pending_payload = Some(PendingPayload::FolderFiles { folder_name, files });
                view.modal = ModalKind::RecipientPicker;
                view.active_field = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn submit_settings(&mut self, cx: &mut Context<Self>) {
        let mut cfg = self.snapshot.config.clone();
        let name = self.cfg_name.trim();
        if !name.is_empty() {
            cfg.device_name = name.to_string();
        }
        cfg.icon = self.cfg_icon.clone();
        cfg.download_dir = self.cfg_download_dir.clone();
        cfg.auto_sync = self.cfg_auto_sync;
        cfg.vlan_name = self.cfg_vlan_name.trim().to_string();
        cfg.network_pin = self.cfg_network_pin.trim().to_string();
        if let Ok(p) = self.cfg_tcp_port.trim().parse::<u16>() {
            if p >= 1024 {
                cfg.tcp_port = p;
            }
        }
        if let Ok(p) = self.cfg_udp_port.trim().parse::<u16>() {
            if p >= 1024 {
                cfg.udp_port = p;
            }
        }
        cfg.history_retention_hours = self.cfg_history_retention_hours;
        cfg.refresh_interval_secs = self.cfg_refresh_interval_secs;
        cfg.receive_mode = self.cfg_receive_mode.clone();
        cfg.notifications_enabled = self.cfg_notifications_enabled;
        cfg.minimize_to_tray = self.cfg_minimize_to_tray;
        cfg.start_with_windows = self.cfg_start_with_windows;
        cfg.theme = self.cfg_theme.clone();
        match self.core.update_config(cfg) {
            Ok(()) => {
                self.modal = ModalKind::None;
                self.active_field = None;
                self.refresh(cx);
            }
            Err(e) => {
                self.form_error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn handle_dropped_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let has_dir = paths.iter().any(|p| p.is_dir());
        if !has_dir {
            self.pending_payload = Some(PendingPayload::Files(paths));
            self.modal = ModalKind::RecipientPicker;
            self.active_field = None;
            cx.notify();
            return;
        }

        // Send dropped folders as individual files preserving relative paths (no ZIP).
        let core = Arc::clone(&self.core);
        core.set_event("Leyendo archivos de la(s) carpeta(s) arrastrada(s)...");
        self.refresh(cx);
        cx.spawn(async move |this, cx| {
            let (label, collected) = cx
                .background_executor()
                .spawn(async move {
                    let mut out: Vec<(PathBuf, String)> = Vec::new();
                    let mut folder_label = "Carpetas".to_string();
                    let dir_count = paths.iter().filter(|p| p.is_dir()).count();
                    for path in paths {
                        if path.is_dir() {
                            if dir_count == 1 {
                                folder_label = path
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("carpeta")
                                    .to_string();
                            }
                            out.extend(collect_folder_files(&path));
                        } else if path.is_file() {
                            let name = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("archivo")
                                .to_string();
                            out.push((path, name));
                        }
                    }
                    (folder_label, out)
                })
                .await;

            if !collected.is_empty() {
                let _ = this.update(cx, |view, cx| {
                    view.pending_payload = Some(PendingPayload::FolderFiles {
                        folder_name: label,
                        files: collected,
                    });
                    view.modal = ModalKind::RecipientPicker;
                    view.active_field = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn pick_and_send_files(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Seleccionar archivos para enviar en RocaBuzon")
                        .pick_files()
                })
                .await;
            if let Some(paths) = files {
                if !paths.is_empty() {
                    let _ = this.update(cx, |view, cx| {
                        view.pending_payload = Some(PendingPayload::Files(paths));
                        view.modal = ModalKind::RecipientPicker;
                        view.active_field = None;
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn pick_download_folder(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let folder = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Carpeta donde guardar archivos recibidos")
                        .pick_folder()
                })
                .await;
            if let Some(path) = folder {
                let _ = this.update(cx, |view, cx| {
                    view.cfg_download_dir = path;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        if key == "escape" {
            if self.modal != ModalKind::None {
                self.modal = ModalKind::None;
                self.active_field = None;
                cx.notify();
            } else if self.active_field == Some(ActiveField::Search) {
                self.active_field = None;
                cx.notify();
            }
            return;
        }

        let Some(field) = self.active_field else {
            return;
        };

        // Paste support (Ctrl+V / Cmd+V)
        if (mods.control || mods.platform) && key == "v" {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let clean = text.replace('\r', "");
                    self.push_to_active_field(field, &clean);
                    cx.notify();
                }
            }
            return;
        }

        match key {
            "backspace" => {
                self.pop_from_active_field(field);
                cx.notify();
            }
            "enter" => match field {
                ActiveField::ContactName
                | ActiveField::ContactIp
                | ActiveField::ContactTailscaleIp
                | ActiveField::ContactPort
                | ActiveField::ContactNotes => self.submit_contact(cx),
                ActiveField::MessageText if !mods.shift => self.submit_message(cx),
                ActiveField::MessageText => {
                    self.msg_text.push('\n');
                    cx.notify();
                }
                ActiveField::SettingsName
                | ActiveField::SettingsVlan
                | ActiveField::SettingsPin
                | ActiveField::SettingsTcpPort
                | ActiveField::SettingsUdpPort => self.submit_settings(cx),
                ActiveField::GroupName => self.submit_group(cx),
                ActiveField::ChatInput => self.send_chat_draft(cx),
                ActiveField::Search => {}
            },
            "tab" => {
                self.active_field = match field {
                    ActiveField::ContactName => Some(ActiveField::ContactIp),
                    ActiveField::ContactIp => Some(ActiveField::ContactTailscaleIp),
                    ActiveField::ContactTailscaleIp => Some(ActiveField::ContactPort),
                    ActiveField::ContactPort => Some(ActiveField::ContactNotes),
                    ActiveField::ContactNotes => Some(ActiveField::ContactName),
                    ActiveField::SettingsName => Some(ActiveField::SettingsVlan),
                    ActiveField::SettingsVlan => Some(ActiveField::SettingsPin),
                    ActiveField::SettingsPin => Some(ActiveField::SettingsName),
                    other => Some(other),
                };
                cx.notify();
            }
            "space" => {
                self.push_to_active_field(field, " ");
                cx.notify();
            }
            _ => {
                if !mods.control && !mods.alt && !mods.platform {
                    if let Some(kc) = &event.keystroke.key_char {
                        self.push_to_active_field(field, kc);
                        cx.notify();
                    } else if key.chars().count() == 1 {
                        self.push_to_active_field(field, key);
                        cx.notify();
                    }
                }
            }
        }
    }

    fn push_to_active_field(&mut self, field: ActiveField, text: &str) {
        match field {
            ActiveField::Search => self.search_query.push_str(text),
            ActiveField::ContactName => self.form_name.push_str(text),
            ActiveField::ContactIp => self.form_ip.push_str(text),
            ActiveField::ContactTailscaleIp => self.form_tailscale_ip.push_str(text),
            ActiveField::ContactPort => self.form_port.push_str(text),
            ActiveField::ContactNotes => self.form_notes.push_str(text),
            ActiveField::GroupName => self.grp_name.push_str(text),
            ActiveField::MessageText => self.msg_text.push_str(text),
            ActiveField::SettingsName => self.cfg_name.push_str(text),
            ActiveField::SettingsVlan => self.cfg_vlan_name.push_str(text),
            ActiveField::SettingsPin => self.cfg_network_pin.push_str(text),
            ActiveField::SettingsTcpPort => self.cfg_tcp_port.push_str(text),
            ActiveField::SettingsUdpPort => self.cfg_udp_port.push_str(text),
            ActiveField::ChatInput => self.chat_draft.push_str(text),
        }
    }

    fn pop_from_active_field(&mut self, field: ActiveField) {
        match field {
            ActiveField::Search => {
                self.search_query.pop();
            }
            ActiveField::ContactName => {
                self.form_name.pop();
            }
            ActiveField::ContactIp => {
                self.form_ip.pop();
            }
            ActiveField::ContactTailscaleIp => {
                self.form_tailscale_ip.pop();
            }
            ActiveField::ContactPort => {
                self.form_port.pop();
            }
            ActiveField::ContactNotes => {
                self.form_notes.pop();
            }
            ActiveField::GroupName => {
                self.grp_name.pop();
            }
            ActiveField::MessageText => {
                self.msg_text.pop();
            }
            ActiveField::SettingsName => {
                self.cfg_name.pop();
            }
            ActiveField::SettingsVlan => {
                self.cfg_vlan_name.pop();
            }
            ActiveField::SettingsPin => {
                self.cfg_network_pin.pop();
            }
            ActiveField::SettingsTcpPort => {
                self.cfg_tcp_port.pop();
            }
            ActiveField::SettingsUdpPort => {
                self.cfg_udp_port.pop();
            }
            ActiveField::ChatInput => {
                self.chat_draft.pop();
            }
        }
    }

    fn filtered_items(&self) -> Vec<QueueItem> {
        let query = self.search_query.trim().to_lowercase();
        let selected_contact = self
            .selected_contact_id
            .as_ref()
            .and_then(|id| self.snapshot.contacts.iter().find(|c| &c.id == id));

        self.snapshot
            .items
            .iter()
            .filter(|item| match self.status_filter {
                StatusFilter::All => true,
                StatusFilter::Pending => item.status == ItemStatus::Pending,
                StatusFilter::Delivered => item.status == ItemStatus::Delivered,
                StatusFilter::Received => item.direction == ItemDirection::Incoming,
                StatusFilter::Outgoing => item.direction == ItemDirection::Outgoing,
            })
            .filter(|item| {
                let Some(contact) = selected_contact else {
                    return true;
                };
                item.peer_id.as_deref() == Some(contact.id.as_str())
                    || (contact.device_id.is_some()
                        && item.peer_id.as_deref() == contact.device_id.as_deref())
                    || item.peer_ip.as_deref() == Some(contact.ip.as_str())
                    || item.peer_name == contact.name
            })
            .filter(|item| {
                if query.is_empty() {
                    return true;
                }
                item.title.to_lowercase().contains(&query)
                    || item.peer_name.to_lowercase().contains(&query)
                    || item
                        .peer_ip
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query)
                    || item
                        .message_text
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query)
            })
            .cloned()
            .collect()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        let cfg = &self.snapshot.config;
        let local_ip = &self.snapshot.local_ip;

        // Discovered peers not already saved in contacts
        let unsaved_peers: Vec<_> = self
            .snapshot
            .discovered
            .values()
            .filter(|p| {
                !self
                    .snapshot
                    .contacts
                    .iter()
                    .any(|c| c.device_id.as_deref() == Some(p.device_id.as_str()) || c.ip == p.ip)
            })
            .cloned()
            .collect();

        let all_selected = self.selected_contact_id.is_none();

        div()
            .w(px(268.0))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgb(th.bg_sidebar))
            .border_r_1()
            .border_color(rgb(th.border))
            .child(
                // Brand header
                div()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        img(Arc::clone(&self.logo_image))
                            .w(px(34.0))
                            .h(px(34.0))
                            .rounded_lg(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(th.text_primary))
                                    .child("RocaBuzon"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(ACCENT_EMERALD))
                                    .child(match (
                                        self.snapshot.tailscale_ip.is_some(),
                                        self.snapshot.config.has_security(),
                                    ) {
                                        (true, true) => "● Wi-Fi + VPN · Protegido",
                                        (true, false) => "● P2P Wi-Fi + VPN",
                                        (false, true) => "● Red local · Protegido",
                                        (false, false) => "● P2P red local",
                                    }),
                            ),
                    ),
            )
            // My device card
            .child(
                div().px_3().pb_3().child(
                    div()
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(th.bg_card))
                        .border_1()
                        .border_color(rgb(th.border))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded_full()
                                .bg(rgb(th.accent_soft))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_base()
                                .child(icon_svg(&cfg.icon, 18.0, th.accent)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(th.text_muted))
                                        .child("Este equipo"),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.text_primary))
                                        .child(cfg.device_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(th.text_secondary))
                                        .child(format!("LAN: {local_ip}:{}", cfg.tcp_port)),
                                )
                                .when_some(self.snapshot.tailscale_ip.clone(), |this, ts_ip| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.accent))
                                            .child(format!("VPN: {ts_ip}:{}", cfg.tcp_port)),
                                    )
                                }),
                        ),
                ),
            )
            // Contacts section header
            .child(
                div()
                    .px_4()
                    .py_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(th.text_muted))
                            .child("DISPOSITIVOS GUARDADOS"),
                    )
                    .child(
                        div()
                            .id("btn-add-contact")
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .bg(rgb(th.accent))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(th.accent_fg))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(th.accent_hover)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_add_contact(window, cx);
                            }))
                            .child("+ Añadir"),
                    ),
            )
            // Contacts list
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    // "Todos" row
                    .child(
                        div()
                            .id("contact-all")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .bg(rgb(if all_selected { th.accent_soft } else { BG_SIDEBAR }))
                            .border_1()
                            .border_color(rgb(if all_selected { ACCENT_BLUE } else { BG_SIDEBAR }))
                            .hover(|s| s.bg(rgb(th.bg_card_hover)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_contact_id = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded_md()
                                            .bg(rgb(th.bg_input))
                                            .border_1()
                                            .border_color(rgb(th.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(th.accent))
                                            .child(icon_svg("all", 14.0, th.accent)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(th.text_primary))
                                            .child("Todos los equipos"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(th.text_muted))
                                    .child(format!("{}", self.snapshot.items.len())),
                            ),
                    )
                    .children(self.snapshot.contacts.iter().map(|contact| {
                        let c = contact.clone();
                        let c_edit = contact.clone();
                        let c_del_id = contact.id.clone();
                        let c_sel_id = contact.id.clone();
                        let selected = self.selected_contact_id.as_deref() == Some(&contact.id);
                        let online = self.is_contact_online(contact);
                        let dot_color = if online { ACCENT_EMERALD } else { TEXT_MUTED };

                        div()
                            .id(SharedString::from(format!("contact-{}", contact.id)))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .cursor_pointer()
                            .bg(rgb(if selected { th.accent_soft } else { BG_SIDEBAR }))
                            .border_1()
                            .border_color(rgb(if selected { ACCENT_BLUE } else { BG_SIDEBAR }))
                            .hover(|s| s.bg(rgb(th.bg_card_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_contact_id = Some(c_sel_id.clone());
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .w(px(28.0))
                                            .h(px(28.0))
                                            .rounded_md()
                                            .bg(rgb(th.bg_input))
                                            .border_1()
                                            .border_color(rgb(th.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .child(icon_svg(
                                                &c.icon,
                                                15.0,
                                                if online { ACCENT_EMERALD } else { th.accent },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(dot_color))
                                                            .child("●"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(rgb(th.text_primary))
                                                            .child(c.name.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(th.text_muted))
                                                    .child(match (
                                                        c.ip.trim().is_empty(),
                                                        c.normalized_tailscale_ip(),
                                                    ) {
                                                        (false, Some(ts)) => {
                                                            format!("{} · VPN {}", c.ip, ts)
                                                        }
                                                        (false, None) => {
                                                            format!("{}:{}", c.ip, c.port)
                                                        }
                                                        (true, Some(ts)) => {
                                                            format!("VPN {ts}:{}", c.port)
                                                        }
                                                        (true, None) => format!(":{}", c.port),
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("edit-{}", c.id)))
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .hover(|s| {
                                                s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary))
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_edit_contact(c_edit.clone(), window, cx);
                                            }))
                                            .child("✎"),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("del-{}", c.id)))
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .hover(|s| {
                                                s.bg(rgb(th.rose_dark)).text_color(rgb(th.rose))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.selected_contact_id.as_deref()
                                                    == Some(&c_del_id)
                                                {
                                                    this.selected_contact_id = None;
                                                }
                                                let _ = this.core.delete_contact(&c_del_id);
                                                this.refresh(cx);
                                            }))
                                            .child("×"),
                                    ),
                            )
                    }))
                    .when(self.snapshot.contacts.is_empty(), |this| {
                        this.child(
                            div()
                                .px_3()
                                .py_4()
                                .rounded_md()
                                .bg(rgb(th.bg_card))
                                .border_1()
                                .border_color(rgb(th.border))
                                .text_xs()
                                .text_color(rgb(th.text_muted))
                                .child("Guarda la IP de un equipo (ej. \"Ordenador de mi hermana\") con su nombre e icono."),
                        )
                    })
                    // Groups section
                    .child(
                        div()
                            .pt_4()
                            .pb_1()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.text_muted))
                                    .child("GRUPOS"),
                            )
                            .child(
                                div()
                                    .id("btn-add-group")
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .text_xs()
                                    .text_color(rgb(th.text_secondary))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary)))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_add_group(window, cx);
                                    }))
                                    .child("+ Grupo"),
                            ),
                    )
                    .children(self.snapshot.groups.iter().map(|group| {
                        let g_edit = group.clone();
                        let g_del_id = group.id.clone();
                        div()
                            .id(SharedString::from(format!("grp-{}", group.id)))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(th.bg_card))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon_svg(&group.icon, 15.0, ACCENT_AMBER))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(th.text_primary))
                                                    .child(group.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(th.text_muted))
                                                    .child(format!("{} equipos", group.member_ids.len())),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("grp-edit-{}", group.id)))
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary))
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_edit_group(g_edit.clone(), window, cx);
                                            }))
                                            .child("✎"),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("grp-del-{}", group.id)))
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(th.rose_dark)).text_color(rgb(th.rose))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let _ = this.core.delete_group(&g_del_id);
                                                this.refresh(cx);
                                            }))
                                            .child("×"),
                                    ),
                            )
                    }))
                    .when(!unsaved_peers.is_empty(), |this| {
                        this.child(
                            div()
                                .pt_4()
                                .pb_1()
                                .px_2()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(th.text_muted))
                                .child("DETECTADOS EN LAN"),
                        )
                        .children(unsaved_peers.into_iter().map(|peer| {
                            let peer_save = peer.clone();
                            div()
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(th.bg_card))
                                .border_1()
                                .border_color(rgb(th.border))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icon_svg(&peer.icon, 15.0, ACCENT_EMERALD))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(th.text_primary))
                                                        .child(peer.device_name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(th.text_muted))
                                                        .child(peer.ip.clone()),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "save-peer-{}",
                                            peer.device_id
                                        )))
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(rgb(0x1f3d34))
                                        .text_xs()
                                        .text_color(rgb(ACCENT_EMERALD))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let _ = this
                                                .core
                                                .add_discovered_as_contact(&peer_save);
                                            this.refresh(cx);
                                        }))
                                        .child("Guardar"),
                                )
                        }))
                    }),
            )
    }

    fn render_main(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        let header_title = if let Some(id) = &self.selected_contact_id {
            self.snapshot
                .contacts
                .iter()
                .find(|c| &c.id == id)
                .map(|c| match (c.ip.trim().is_empty(), c.normalized_tailscale_ip()) {
                    (false, Some(ts)) => format!("{} ({} · VPN {})", c.name, c.ip, ts),
                    (false, None) => format!("{} ({})", c.name, c.ip),
                    (true, Some(ts)) => format!("{} (VPN {})", c.name, ts),
                    (true, None) => c.name.clone(),
                })
                .unwrap_or_else(|| "Buzón general".to_string())
        } else {
            "Buzón general".to_string()
        };

        let items = self.filtered_items();
        let pending_count = self
            .snapshot
            .items
            .iter()
            .filter(|i| i.status == ItemStatus::Pending)
            .count();
        let delivered_count = self
            .snapshot
            .items
            .iter()
            .filter(|i| i.status == ItemStatus::Delivered)
            .count();
        let received_count = self
            .snapshot
            .items
            .iter()
            .filter(|i| i.direction == ItemDirection::Incoming)
            .count();

        let search_focused = self.active_field == Some(ActiveField::Search);
        let search_display = if search_focused {
            let caret = if self.cursor_blink_on { "|" } else { " " };
            if self.search_query.is_empty() {
                format!("{caret}Filtrar por nombre, mensaje, IP...")
            } else {
                format!("{}{caret}", self.search_query)
            }
        } else if self.search_query.is_empty() {
            "Filtrar por nombre, mensaje, IP...".to_string()
        } else {
            self.search_query.clone()
        };

        let filters = [
            StatusFilter::All,
            StatusFilter::Pending,
            StatusFilter::Delivered,
            StatusFilter::Received,
            StatusFilter::Outgoing,
        ];

        let mut item_cards = Vec::with_capacity(items.len());
        for item in items {
            if item.kind == ItemKind::File {
                if let Some(p) = &item.file_path {
                    if p.is_file() && is_image_path(p) && !self.card_thumbs.contains_key(p) {
                        if let (Some(fmt), Ok(bytes)) = (image_format_for_path(p), std::fs::read(p))
                        {
                            self.card_thumbs
                                .insert(p.clone(), Arc::new(Image::from_bytes(fmt, bytes)));
                        }
                    }
                }
            }
            item_cards.push(self.render_item_card(item, cx));
        }
        let has_items = !item_cards.is_empty();

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgb(th.bg_main))
            // Top bar
            .child(
                div()
                    .w_full()
                    .px_5()
                    .py_4()
                    .border_b_1()
                    .border_color(rgb(th.border))
                    .flex()
                    .flex_col()
                    .gap_3()
                    // Alert banners: network error / update available
                    .when_some(self.snapshot.network_error.clone(), |d, err| {
                        d.child(
                            div()
                                .w_full()
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(th.rose_dark))
                                .border_1()
                                .border_color(rgb(th.rose))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(rgb(th.rose))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(format!("⚠ {err}")),
                        )
                    })
                    .when_some(self.snapshot.update_available.clone(), |d, upd| {
                        let url = upd.url.clone();
                        let url_manual = upd.url.clone();
                        let ver = upd.version.clone();
                        let has_direct = upd.download_url.is_some();
                        let downloading = upd.downloading;
                        let err_msg = upd.error.clone();
                        d.child(
                            div()
                                .w_full()
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(if err_msg.is_some() {
                                    th.rose_dark
                                } else {
                                    th.accent_soft
                                }))
                                .border_1()
                                .border_color(rgb(if err_msg.is_some() {
                                    th.rose
                                } else {
                                    th.accent
                                }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(th.text_primary))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .child(if downloading {
                                                    format!("Descargando RocaBuzon v{ver}…")
                                                } else {
                                                    format!(
                                                        "Nueva versión disponible: RocaBuzon v{ver}"
                                                    )
                                                }),
                                        )
                                        .when_some(err_msg, |col, err| {
                                            col.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(th.rose))
                                                    .child(err),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_shrink_0()
                                        .when(has_direct, |row| {
                                            row.child(
                                                div()
                                                    .id("btn-self-update")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_md()
                                                    .bg(rgb(if downloading {
                                                        th.bg_card_hover
                                                    } else {
                                                        th.accent
                                                    }))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(if downloading {
                                                        th.text_muted
                                                    } else {
                                                        th.accent_fg
                                                    }))
                                                    .when(!downloading, |btn| {
                                                        btn.cursor_pointer()
                                                            .hover(|s| s.bg(rgb(th.accent_hover)))
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.core.start_self_update();
                                                                    this.refresh(cx);
                                                                },
                                                            ))
                                                    })
                                                    .child(if downloading {
                                                        "Actualizando…"
                                                    } else {
                                                        "Actualizar ahora"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-open-update")
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .bg(rgb(th.bg_card_hover))
                                                    .border_1()
                                                    .border_color(rgb(th.border))
                                                    .text_xs()
                                                    .text_color(rgb(th.text_secondary))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(th.border)))
                                                    .on_click(move |_, _, _| {
                                                        open_url_in_browser(&url_manual);
                                                    })
                                                    .child("GitHub"),
                                            )
                                        })
                                        .when(!has_direct, |row| {
                                            row.child(
                                                div()
                                                    .id("btn-open-update-fallback")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_md()
                                                    .bg(rgb(th.accent))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(th.accent_fg))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(th.accent_hover)))
                                                    .on_click(move |_, _, _| {
                                                        open_url_in_browser(&url);
                                                    })
                                                    .child("Descargar"),
                                            )
                                        }),
                                ),
                        )
                    })
                    // Row 1: Title + Buzón/Chat segmented toggle
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(th.text_primary))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(header_title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(if self.main_mode == MainViewMode::Chat {
                                                "Conversación instantánea con aviso PUSH y cola offline."
                                            } else {
                                                "Envíos instantáneos cuando ambos están online, cola si están apagados."
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .p_0p5()
                                            .rounded_md()
                                            .bg(rgb(th.bg_input))
                                            .border_1()
                                            .border_color(rgb(th.border))
                                            .child(
                                                div()
                                                    .id("mode-inbox")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .whitespace_nowrap()
                                                    .cursor_pointer()
                                                    .bg(rgb(if self.main_mode == MainViewMode::Inbox {
                                                        th.accent_soft
                                                    } else {
                                                        BG_INPUT
                                                    }))
                                                    .text_color(rgb(if self.main_mode == MainViewMode::Inbox {
                                                        TEXT_PRIMARY
                                                    } else {
                                                        TEXT_MUTED
                                                    }))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.main_mode = MainViewMode::Inbox;
                                                        cx.notify();
                                                    }))
                                                    .child(icon_svg(
                                                        "box",
                                                        13.0,
                                                        if self.main_mode == MainViewMode::Inbox {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_MUTED
                                                        },
                                                    ))
                                                    .child("Buzón"),
                                            )
                                            .child(
                                                div()
                                                    .id("mode-chat")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .whitespace_nowrap()
                                                    .cursor_pointer()
                                                    .bg(rgb(if self.main_mode == MainViewMode::Chat {
                                                        th.accent_soft
                                                    } else {
                                                        BG_INPUT
                                                    }))
                                                    .text_color(rgb(if self.main_mode == MainViewMode::Chat {
                                                        TEXT_PRIMARY
                                                    } else {
                                                        TEXT_MUTED
                                                    }))
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.main_mode = MainViewMode::Chat;
                                                        this.active_field = Some(ActiveField::ChatInput);
                                                        this.cursor_blink_on = true;
                                                        this.focus_handle.focus(window, cx);
                                                        cx.notify();
                                                    }))
                                                    .child(icon_svg(
                                                        "chat",
                                                        13.0,
                                                        if self.main_mode == MainViewMode::Chat {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_MUTED
                                                        },
                                                    ))
                                                    .child("Chat"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("btn-sync")
                                            .w(px(32.0))
                                            .h(px(32.0))
                                            .rounded_md()
                                            .bg(rgb(th.bg_card))
                                            .border_1()
                                            .border_color(rgb(th.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(th.bg_card_hover))
                                                    .border_color(rgb(ACCENT_EMERALD))
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.core.sync_now();
                                                this.core.set_event("Buscando pendientes en la red...");
                                                this.refresh(cx);
                                            }))
                                            .child(icon_svg("refresh", 15.0, ACCENT_EMERALD)),
                                    )
                                    .child(
                                        div()
                                            .id("btn-settings")
                                            .w(px(32.0))
                                            .h(px(32.0))
                                            .rounded_md()
                                            .bg(rgb(th.bg_card))
                                            .border_1()
                                            .border_color(rgb(th.border))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(th.bg_card_hover))
                                                    .border_color(rgb(th.accent))
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_settings_modal(window, cx);
                                            }))
                                            .child(icon_svg("settings", 15.0, TEXT_SECONDARY)),
                                    ),
                            ),
                    )
                    // Row 2: Compact single-line action buttons with SVG icons + labels
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_nowrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-send-file")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(th.accent))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.accent_fg))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(th.accent_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_and_send_files(cx);
                                    }))
                                    .child(icon_svg("file", 14.0, th.accent_fg))
                                    .child("Archivo"),
                            )
                            .child(
                                div()
                                    .id("btn-send-folder")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.amber))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_and_send_folder(cx);
                                    }))
                                    .child(icon_svg("folder", 14.0, ACCENT_AMBER))
                                    .child("Carpeta"),
                            )
                            .child(
                                div()
                                    .id("btn-send-msg")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(ACCENT_EMERALD))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_message_modal(window, cx);
                                    }))
                                    .child(icon_svg("chat", 14.0, ACCENT_EMERALD))
                                    .child("Texto"),
                            )
                            .child(
                                div()
                                    .id("btn-paste")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xa78bfa))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.paste_from_clipboard(cx);
                                    }))
                                    .child(icon_svg("clipboard", 14.0, 0xa78bfa))
                                    .child("Pegar"),
                            )
                            .child(
                                div()
                                    .id("btn-open-downloads")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.text_secondary))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary)))
                                    .on_click(cx.listener(|this, _, _, _| {
                                        let dir = this.snapshot.config.download_dir.clone();
                                        let _ = std::fs::create_dir_all(&dir);
                                        open_in_file_manager(&dir);
                                    }))
                                    .child(icon_svg("download", 14.0, TEXT_SECONDARY))
                                    .child("Descargas"),
                            ),
                    ),
            )
            // Stats + Filters + Search
            .child(
                div()
                    .w_full()
                    .px_5()
                    .py_3()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(th.border))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .children(filters.into_iter().map(|f| {
                                let active = self.status_filter == f;
                                div()
                                    .id(SharedString::from(format!("filter-{}", f.label())))
                                    .px_2p5()
                                    .py_1()
                                    .rounded_full()
                                    .text_xs()
                                    .whitespace_nowrap()
                                    .font_weight(if active {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .cursor_pointer()
                                    .bg(rgb(if active { th.accent_soft } else { BG_CARD }))
                                    .border_1()
                                    .border_color(rgb(if active { ACCENT_BLUE } else { BORDER }))
                                    .text_color(rgb(if active {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    }))
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.status_filter = f;
                                        cx.notify();
                                    }))
                                    .child(f.label())
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(th.text_muted))
                                    .whitespace_nowrap()
                                    .child(format!(
                                        "{pending_count} en cola · {delivered_count} entregados · {received_count} recibidos"
                                    )),
                            )
                            .when(delivered_count + received_count > 0, |this| {
                                this.child(
                                    div()
                                        .id("btn-clear-history")
                                        .px_2p5()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(th.bg_input))
                                        .border_1()
                                        .border_color(rgb(th.border))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .text_color(rgb(th.text_secondary))
                                        .cursor_pointer()
                                        .whitespace_nowrap()
                                        .hover(|s| {
                                            s.bg(rgb(0x2a1b22))
                                                .border_color(rgb(0x522938))
                                                .text_color(rgb(th.rose))
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let _ = this.core.clear_history();
                                            this.refresh(cx);
                                        }))
                                        .child(icon_svg("trash", 12.0, TEXT_SECONDARY))
                                        .child("Limpiar"),
                                )
                            })
                            .child(
                                div()
                                    .id("search-box")
                                    .w(px(195.0))
                                    .min_w(px(130.0))
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .bg(rgb(th.bg_input))
                                    .border_1()
                                    .border_color(rgb(if search_focused {
                                        BORDER_FOCUS
                                    } else {
                                        BORDER
                                    }))
                                    .text_xs()
                                    .whitespace_nowrap()
                                    .text_color(rgb(if self.search_query.is_empty() {
                                        TEXT_MUTED
                                    } else {
                                        TEXT_PRIMARY
                                    }))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_field = Some(ActiveField::Search);
                                        this.cursor_blink_on = true;
                                        this.focus_handle.focus(window, cx);
                                        cx.notify();
                                    }))
                                    .child(icon_svg("search", 12.0, TEXT_MUTED))
                                    .child(search_display),
                            ),
                    ),
            )
            // Item list or Chat conversation
            .when(self.main_mode == MainViewMode::Chat, |this| {
                this.child(self.render_chat_view(cx))
            })
            .when(self.main_mode == MainViewMode::Inbox, |this| {
                this.child(
                    div()
                        .id("items-scroll")
                        .flex_1()
                        .min_w_0()
                        .overflow_y_scroll()
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .when(!has_items, |this| {
                            let t = self.empty_anim_phase;
                            // Two smooth, concentric radar waves (LocalSend style) at 60 FPS
                            let p1 = (t * 0.48).fract();
                            let p2 = (t * 0.48 + 0.5).fract();
                            let ring1_size = 82.0 + p1 * 96.0;
                            let ring2_size = 82.0 + p2 * 96.0;
                            let ring1_alpha = (1.0 - p1).powi(2) * 0.55;
                            let ring2_alpha = (1.0 - p2).powi(2) * 0.55;
                            let box_size = 184.0_f32;
                            let center = box_size * 0.5;
                            let logo_size = 82.0_f32;
                            this.child(
                                div()
                                    .mt_10()
                                    .p_10()
                                    .rounded_xl()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(box_size))
                                            .h(px(box_size))
                                            // Radar wave 1 (exact center)
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(center - ring1_size * 0.5))
                                                    .top(px(center - ring1_size * 0.5))
                                                    .w(px(ring1_size))
                                                    .h(px(ring1_size))
                                                    .rounded_full()
                                                    .border_2()
                                                    .border_color(rgb(th.accent))
                                                    .opacity(ring1_alpha),
                                            )
                                            // Radar wave 2 (exact center, phase offset 0.5)
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(center - ring2_size * 0.5))
                                                    .top(px(center - ring2_size * 0.5))
                                                    .w(px(ring2_size))
                                                    .h(px(ring2_size))
                                                    .rounded_full()
                                                    .border_2()
                                                    .border_color(rgb(th.secondary_accent))
                                                    .opacity(ring2_alpha),
                                            )
                                            // Centered transparent mailbox cutout (completely still)
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(center - logo_size * 0.5))
                                                    .top(px(center - logo_size * 0.5))
                                                    .child(
                                                        img(Arc::clone(&self.logo_image))
                                                            .w(px(logo_size))
                                                            .h(px(logo_size)),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(th.text_primary))
                                            .child("Buzón listo — esperando archivos"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(th.text_muted))
                                            .child("Arrastra archivos o carpetas aquí, o usa Archivo / Carpeta / Texto / Pegar."),
                                    ),
                            )
                        })
                        .children(item_cards),
                )
            })
            // Status bar
            .child(
                div()
                    .w_full()
                    .px_5()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(th.border))
                    .bg(rgb(th.bg_sidebar))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .overflow_hidden()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .overflow_hidden()
                            .text_xs()
                            .text_color(rgb(th.text_secondary))
                            .child(
                                self.snapshot
                                    .last_event
                                    .clone()
                                    .unwrap_or_else(|| "Listo".to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(rgb(th.text_muted))
                            .child(if self.core.pending_outgoing_count() == 0 {
                                "Modo reposo ultraligero (0 pendientes)"
                            } else {
                                "Esperando conexión del destinatario..."
                            }),
                    ),
            )
    }

    fn render_chat_view(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        let selected_contact = self
            .selected_contact_id
            .as_ref()
            .and_then(|id| self.snapshot.contacts.iter().find(|c| &c.id == id))
            .cloned();

        let mut msgs: Vec<QueueItem> = self
            .snapshot
            .items
            .iter()
            .filter(|item| {
                let Some(contact) = &selected_contact else {
                    return true;
                };
                item.peer_id.as_deref() == Some(contact.id.as_str())
                    || (contact.device_id.is_some()
                        && item.peer_id.as_deref() == contact.device_id.as_deref())
                    || item
                        .peer_ip
                        .as_deref()
                        .is_some_and(|ip| contact.matches_ip(ip))
                    || item.peer_name == contact.name
            })
            .cloned()
            .collect();
        msgs.sort_by_key(|m| m.created_at);

        let mut bubbles = Vec::with_capacity(msgs.len());
        for item in msgs {
            let is_out = item.direction == ItemDirection::Outgoing;
            let is_img = item.kind == ItemKind::File
                && item
                    .file_path
                    .as_ref()
                    .is_some_and(|p| p.is_file() && is_image_path(p));
            let thumb = if is_img {
                item.file_path.as_ref().and_then(|p| {
                    if !self.card_thumbs.contains_key(p) {
                        if let (Some(fmt), Ok(bytes)) = (image_format_for_path(p), std::fs::read(p))
                        {
                            self.card_thumbs
                                .insert(p.clone(), Arc::new(Image::from_bytes(fmt, bytes)));
                        }
                    }
                    self.card_thumbs.get(p).cloned()
                })
            } else {
                None
            };
            let copy_text = item.message_text.clone();
            let found_url = copy_text.as_deref().and_then(extract_first_url);
            let open_path = item.file_path.clone();
            let photo_title = item.title.clone();
            let photo_size = item.size_bytes;

            let bubble = div()
                .w_full()
                .flex()
                .when(is_out, |d| d.justify_end())
                .when(!is_out, |d| d.justify_start())
                .child(
                    div()
                        .max_w(px(520.0))
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(if is_out { th.accent_soft } else { th.bg_card }))
                        .border_1()
                        .border_color(rgb(if is_out { th.accent } else { BORDER }))
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .when(selected_contact.is_none(), |d| {
                            let label = if is_out {
                                format!("→ {}", item.peer_name)
                            } else {
                                item.peer_name.clone()
                            };
                            let color = if is_out { th.accent } else { ACCENT_EMERALD };
                            d.child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(color))
                                    .child(label),
                            )
                        })
                        .when_some(thumb, |d, img_arc| {
                            let p = open_path.clone().unwrap_or_default();
                            let t = photo_title.clone();
                            d.child(
                                div()
                                    .id(SharedString::from(format!("chat-thumb-{}", item.id)))
                                    .w(px(260.0))
                                    .h(px(160.0))
                                    .rounded_md()
                                    .overflow_hidden()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_photo_viewer(t.clone(), p.clone(), photo_size, cx);
                                    }))
                                    .child(img(img_arc).w_full().h_full().object_fit(ObjectFit::Cover)),
                            )
                        })
                        .when(item.kind == ItemKind::Message, |d| {
                            d.child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(th.text_primary))
                                    .child(
                                        item.message_text
                                            .clone()
                                            .unwrap_or_else(|| item.title.clone()),
                                    ),
                            )
                        })
                        .when(item.kind == ItemKind::File && !is_img, |d| {
                            let p = open_path.clone();
                            d.child(
                                div()
                                    .id(SharedString::from(format!("chat-file-{}", item.id)))
                                    .text_sm()
                                    .text_color(rgb(th.accent))
                                    .cursor_pointer()
                                    .on_click(move |_, _, _| {
                                        if let Some(fp) = &p {
                                            open_in_file_manager(fp);
                                        }
                                    })
                                    .child(format!("{} ({})", item.title, format_bytes(item.size_bytes))),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .when_some(copy_text, |r, txt| {
                                            r.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "chat-copy-{}",
                                                        item.id
                                                    )))
                                                    .text_xs()
                                                    .text_color(rgb(ACCENT_EMERALD))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(txt.clone()),
                                                        );
                                                        this.core.set_event(
                                                            "Texto copiado al portapapeles",
                                                        );
                                                        this.refresh(cx);
                                                    }))
                                                    .child("Copiar"),
                                            )
                                        })
                                        .when_some(found_url, |r, url| {
                                            r.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "chat-url-{}",
                                                        item.id
                                                    )))
                                                    .text_xs()
                                                    .text_color(rgb(th.accent))
                                                    .cursor_pointer()
                                                    .on_click(move |_, _, _| {
                                                        open_url_in_browser(&url);
                                                    })
                                                    .child("Abrir enlace"),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(th.text_muted))
                                        .child(format!(
                                            "{} · {}",
                                            format_relative_time(item.updated_at),
                                            if is_out {
                                                item.delivery_badge()
                                            } else {
                                                "Recibido".to_string()
                                            }
                                        )),
                                ),
                        ),
                );
            bubbles.push(bubble);
        }

        let focused = self.active_field == Some(ActiveField::ChatInput);
        let placeholder = if let Some(c) = &selected_contact {
            format!("Escribe un mensaje para {}...", c.name)
        } else {
            "Escribe un mensaje para enviar...".to_string()
        };
        let draft_display = if focused {
            let caret = if self.cursor_blink_on { "|" } else { " " };
            if self.chat_draft.is_empty() {
                format!("{caret}{placeholder}")
            } else {
                format!("{}{caret}", self.chat_draft)
            }
        } else if self.chat_draft.is_empty() {
            placeholder
        } else {
            self.chat_draft.clone()
        };

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("chat-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .when(bubbles.is_empty(), |d| {
                        d.child(
                            div()
                                .mt_12()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .text_color(rgb(th.text_muted))
                                .child("Sin mensajes todavía. Escribe abajo para hablar al instante."),
                        )
                    })
                    .children(bubbles),
            )
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(th.border))
                    .bg(rgb(th.bg_sidebar))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("chat-attach")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(th.bg_card))
                            .border_1()
                            .border_color(rgb(th.border))
                            .text_xs()
                            .text_color(rgb(th.text_secondary))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_and_send_files(cx);
                            }))
                            .child("Archivo"),
                    )
                    .child(
                        div()
                            .id("chat-input")
                            .flex_1()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(th.bg_input))
                            .border_1()
                            .border_color(rgb(if focused { BORDER_FOCUS } else { BORDER }))
                            .text_sm()
                            .text_color(rgb(if self.chat_draft.is_empty() {
                                TEXT_MUTED
                            } else {
                                TEXT_PRIMARY
                            }))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.active_field = Some(ActiveField::ChatInput);
                                this.focus_handle.focus(window, cx);
                                cx.notify();
                            }))
                            .child(draft_display),
                    )
                    .child(
                        div()
                            .id("chat-send")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(th.accent))
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(th.accent_fg))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(th.accent_hover)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send_chat_draft(cx);
                            }))
                            .child("Enviar"),
                    ),
            )
    }

    fn render_item_card(&self, item: QueueItem, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let th = self.palette();
        let is_out = item.direction == ItemDirection::Outgoing;
        let is_img_item = item.kind == ItemKind::File
            && item
                .file_path
                .as_ref()
                .is_some_and(|p| is_image_path(p));
        let has_url_item = item.kind == ItemKind::Message
            && item
                .message_text
                .as_deref()
                .is_some_and(|t| extract_first_url(t).is_some());
        let (badge_txt, badge_bg, badge_fg) = match (is_img_item, has_url_item, item.direction, item.kind) {
            (true, _, _, _) => ("IMG", th.accent_soft, th.accent),
            (_, true, _, _) => ("URL", th.accent_soft, 0x38bdf8),
            (_, _, ItemDirection::Outgoing, ItemKind::File) => ("↑", th.accent_soft, ACCENT_BLUE),
            (_, _, ItemDirection::Incoming, ItemKind::File) => ("↓", th.accent_soft, ACCENT_EMERALD),
            (_, _, ItemDirection::Outgoing, ItemKind::Message) => ("TXT", 0x2a2442, 0xa78bfa),
            (_, _, ItemDirection::Incoming, ItemKind::Message) => ("MSG", th.accent_soft, 0x22d3ee),
        };
        let (status_bg, status_fg) = match item.status {
            ItemStatus::Pending => (0x3a2b12, ACCENT_AMBER),
            ItemStatus::Transferring => (th.accent_soft, ACCENT_BLUE),
            ItemStatus::Delivered => (th.accent_soft, ACCENT_EMERALD),
            ItemStatus::Received => (th.accent_soft, th.accent),
            ItemStatus::Failed => (th.rose_dark, ACCENT_ROSE),
        };
        let dir_label = if is_out { "Para" } else { "De" };
        let peer_desc = if let Some(ip) = &item.peer_ip {
            format!("{dir_label}: {} ({ip})", item.peer_name)
        } else {
            format!("{dir_label}: {}", item.peer_name)
        };
        let meta = match item.kind {
            ItemKind::File => format!(
                "{peer_desc}  ·  {}  ·  {}",
                format_bytes(item.size_bytes),
                format_relative_time(item.updated_at)
            ),
            ItemKind::Message => format!(
                "{peer_desc}  ·  Mensaje  ·  {}",
                format_relative_time(item.updated_at)
            ),
        };

        let open_path = item
            .file_path
            .clone()
            .unwrap_or_else(|| self.snapshot.config.download_dir.clone());
        let is_image_file = item.kind == ItemKind::File
            && item.file_path.as_ref().is_some_and(|p| p.is_file() && is_image_path(p));
        let inline_thumb = if is_image_file {
            item.file_path
                .as_ref()
                .and_then(|p| self.card_thumbs.get(p).cloned())
        } else {
            None
        };
        let msg_text_for_copy = item.message_text.clone();
        let msg_url = msg_text_for_copy.as_deref().and_then(extract_first_url);
        let photo_title = item.title.clone();
        let photo_title_thumb = item.title.clone();
        let photo_path = open_path.clone();
        let photo_path_thumb = open_path.clone();
        let photo_size = item.size_bytes;
        let id_retry = item.id.clone();
        let id_del = item.id.clone();

        div()
            .p_3p5()
            .rounded_lg()
            .bg(rgb(th.bg_card))
            .border_1()
            .border_color(rgb(th.border))
            .hover(|s| s.bg(rgb(th.bg_card_hover)))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .overflow_hidden()
                    .child(if let Some(thumb) = inline_thumb {
                        div()
                            .id(SharedString::from(format!("thumb-{}", item.id)))
                            .w(px(54.0))
                            .h(px(54.0))
                            .rounded_md()
                            .overflow_hidden()
                            .flex_shrink_0()
                            .border_1()
                            .border_color(rgb(th.border))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_photo_viewer(
                                    photo_title_thumb.clone(),
                                    photo_path_thumb.clone(),
                                    photo_size,
                                    cx,
                                );
                            }))
                            .child(img(thumb).w_full().h_full().object_fit(ObjectFit::Cover))
                            .into_any_element()
                    } else {
                        div()
                            .w(px(38.0))
                            .h(px(38.0))
                            .rounded_lg()
                            .bg(rgb(badge_bg))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(badge_fg))
                            .child(badge_txt)
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .overflow_hidden()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.text_primary))
                                    .child(item.title.clone()),
                            )
                            .when_some(item.message_text.clone(), |this, text| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(th.text_secondary))
                                        .child(text),
                                )
                            })
                            .child(div().text_xs().text_color(rgb(th.text_muted)).child(meta)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(status_bg))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(status_fg))
                            .child(item.delivery_badge()),
                    )
                    .when_some(msg_text_for_copy, |this, text| {
                        let url_opt = msg_url.clone();
                        this.child(
                            div()
                                .id(SharedString::from(format!("copy-{}", item.id)))
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(th.bg_card_hover))
                                .text_xs()
                                .text_color(rgb(ACCENT_EMERALD))
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .hover(|s| s.bg(rgb(th.border)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                                    this.core.set_event("Texto copiado al portapapeles");
                                    this.refresh(cx);
                                }))
                                .child("Copiar"),
                        )
                        .when_some(url_opt, |this, url| {
                            this.child(
                                div()
                                    .id(SharedString::from(format!("url-{}", item.id)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(th.accent_soft))
                                    .text_xs()
                                    .text_color(rgb(th.accent))
                                    .cursor_pointer()
                                    .whitespace_nowrap()
                                    .hover(|s| s.bg(rgb(0x284d7d)))
                                    .on_click(move |_, _, _| {
                                        open_url_in_browser(&url);
                                    })
                                    .child("Abrir enlace"),
                            )
                        })
                    })
                    .when(is_image_file, |this| {
                        let t = photo_title.clone();
                        let p = photo_path.clone();
                        this.child(
                            div()
                                .id(SharedString::from(format!("view-{}", item.id)))
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(th.accent_soft))
                                .text_xs()
                                .text_color(rgb(th.accent))
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .hover(|s| s.bg(rgb(0x284d7d)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_photo_viewer(t.clone(), p.clone(), photo_size, cx);
                                }))
                                .child("Ver foto"),
                        )
                    })
                    .when(item.kind == ItemKind::File, |this| {
                        let p = open_path.clone();
                        this.child(
                            div()
                                .id(SharedString::from(format!("open-{}", item.id)))
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(th.bg_card_hover))
                                .text_xs()
                                .text_color(rgb(th.text_primary))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(th.border)))
                                .on_click(move |_, _, _| {
                                    open_in_file_manager(&p);
                                })
                                .child("Abrir"),
                        )
                    })
                    .when_some(
                        self.snapshot.active_transfers.get(&item.id).cloned(),
                        |this, prog| {
                            let pct = if prog.total > 0 {
                                ((prog.transferred as f64 / prog.total as f64) * 100.0)
                                    .clamp(0.0, 100.0)
                            } else {
                                0.0
                            };
                            let id_cancel = item.id.clone();
                            this.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(72.0))
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(rgb(th.bg_input))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(px((pct as f32 / 100.0) * 72.0))
                                                    .bg(rgb(th.accent)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.accent))
                                            .whitespace_nowrap()
                                            .child(format!("{pct:.0}%")),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("cancel-{}", item.id)))
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .bg(rgb(th.rose_dark))
                                            .text_xs()
                                            .text_color(rgb(th.rose))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let _ = this.core.cancel_item(&id_cancel);
                                                this.refresh(cx);
                                            }))
                                            .child("Cancelar"),
                                    ),
                            )
                        },
                    )
                    .when(
                        item.direction == ItemDirection::Outgoing
                            && item.status == ItemStatus::Pending
                            && !self.snapshot.active_transfers.contains_key(&item.id),
                        |this| {
                            let id_cancel = item.id.clone();
                            this.child(
                                div()
                                    .id(SharedString::from(format!("cancel-pend-{}", item.id)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card_hover))
                                    .text_xs()
                                    .text_color(rgb(th.text_secondary))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(th.rose_dark)).text_color(rgb(th.rose)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.core.cancel_item(&id_cancel);
                                        this.refresh(cx);
                                    }))
                                    .child("Cancelar"),
                            )
                        },
                    )
                    .when(item.status == ItemStatus::Failed, |this| {
                        let id = id_retry.clone();
                        this.child(
                            div()
                                .id(SharedString::from(format!("retry-{}", item.id)))
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(th.accent_soft))
                                .text_xs()
                                .text_color(rgb(th.accent))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let _ = this.core.retry_item(&id);
                                    this.refresh(cx);
                                }))
                                .child("Reintentar"),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("rm-{}", item.id)))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .text_xs()
                            .text_color(rgb(th.text_muted))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(th.rose_dark)).text_color(rgb(th.rose)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.core.delete_item(&id_del);
                                this.refresh(cx);
                            }))
                            .child("×"),
                    ),
            )
    }

    fn render_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        match &self.modal {
            ModalKind::None => div().into_any_element(),
            ModalKind::ContactForm { editing_id } => {
                let title = if editing_id.is_some() {
                    "Editar dispositivo"
                } else {
                    "Añadir dispositivo por IP"
                };
                self.modal_shell(
                    title,
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(self.form_input(
                            "Nombre personalizado (ej. Ordenador de mi hermana)",
                            &self.form_name,
                            "Ordenador de mi hermana",
                            ActiveField::ContactName,
                            cx,
                        ))
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .gap_2()
                                .child(div().flex_1().min_w_0().child(self.form_input(
                                    "IP Wi-Fi / LAN (opcional si usas VPN)",
                                    &self.form_ip,
                                    "192.168.1.42",
                                    ActiveField::ContactIp,
                                    cx,
                                )))
                                .child(div().w(px(110.0)).flex_shrink_0().child(self.form_input(
                                    "Puerto",
                                    &self.form_port,
                                    "42778",
                                    ActiveField::ContactPort,
                                    cx,
                                ))),
                        )
                        .child(self.form_input(
                            "IP VPN (Tailscale, ZeroTier, WireGuard...)",
                            &self.form_tailscale_ip,
                            "100.x.y.z",
                            ActiveField::ContactTailscaleIp,
                            cx,
                        ))
                        .child(self.icon_picker(&self.form_icon, false, cx))
                        .child(self.form_input(
                            "Notas (opcional)",
                            &self.form_notes,
                            "Habitación, portátil, etc.",
                            ActiveField::ContactNotes,
                            cx,
                        ))
                        .when_some(self.form_error.clone(), |this, err| {
                            this.child(div().text_xs().text_color(rgb(th.rose)).child(err))
                        })
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(self.btn_secondary("Cancelar", cx))
                                .child(
                                    div()
                                        .id("btn-save-contact")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(th.accent))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.accent_fg))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_contact(cx);
                                        }))
                                        .child("Guardar"),
                                ),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::MessageForm => {
                self.modal_shell(
                    "Escribir texto o enlace",
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(th.text_secondary))
                                .child("Después elegirás a qué equipo enviárselo."),
                        )
                        .child(self.form_input(
                            "Escribe tu mensaje o nota",
                            &self.msg_text,
                            "Pega un enlace, una nota o un recordatorio...",
                            ActiveField::MessageText,
                            cx,
                        ))
                        .when_some(self.form_error.clone(), |this, err| {
                            this.child(div().text_xs().text_color(rgb(th.rose)).child(err))
                        })
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(self.btn_secondary("Cancelar", cx))
                                .child(
                                    div()
                                        .id("btn-submit-msg")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(th.accent))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.accent_fg))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_message(cx);
                                        }))
                                        .child("Siguiente"),
                                ),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::RecipientPicker => {
                let preview_card = match &self.pending_payload {
                    Some(PendingPayload::Files(paths)) if paths.len() == 1 => {
                        let p = &paths[0];
                        let name = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("archivo")
                            .to_string();
                        let size_str = std::fs::metadata(p)
                            .map(|m| format_bytes(m.len()))
                            .unwrap_or_else(|_| "archivo".to_string());
                        let is_img = p.is_file() && is_image_path(p);
                        let thumb_opt = if is_img {
                            let cached_ok = self
                                .staged_thumb_cache
                                .as_ref()
                                .is_some_and(|(cp, _)| cp == p);
                            if !cached_ok {
                                if let (Some(fmt), Ok(bytes)) =
                                    (image_format_for_path(p), std::fs::read(p))
                                {
                                    self.staged_thumb_cache =
                                        Some((p.clone(), Arc::new(Image::from_bytes(fmt, bytes))));
                                } else {
                                    self.staged_thumb_cache = None;
                                }
                            }
                            self.staged_thumb_cache.as_ref().map(|(_, i)| Arc::clone(i))
                        } else {
                            None
                        };
                        let ext_badge = if is_img {
                            "Imagen"
                        } else if p
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                        {
                            "ZIP"
                        } else {
                            "Archivo"
                        };

                        div()
                            .w_full()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(th.bg_input))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(if let Some(thumb) = thumb_opt {
                                div()
                                    .w(px(56.0))
                                    .h(px(56.0))
                                    .rounded_md()
                                    .overflow_hidden()
                                    .flex_shrink_0()
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .child(
                                        img(thumb)
                                            .w_full()
                                            .h_full()
                                            .object_fit(ObjectFit::Cover),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .w(px(46.0))
                                    .h(px(46.0))
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xl()
                                    .child(if is_img { "🖼️" } else { "📄" })
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(th.text_primary))
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .child(format!("{ext_badge} · {size_str}")),
                                    ),
                            )
                            .into_any_element()
                    }
                    Some(PendingPayload::FolderFiles { folder_name, files }) => {
                        let total_bytes: u64 = files
                            .iter()
                            .filter_map(|(p, _)| std::fs::metadata(p).ok().map(|m| m.len()))
                            .sum();
                        let preview_names: Vec<String> = files
                            .iter()
                            .take(3)
                            .map(|(_, rel)| rel.clone())
                            .collect();
                        let mut preview_str = preview_names.join(", ");
                        if files.len() > 3 {
                            preview_str.push_str(&format!(" +{} más", files.len() - 3));
                        }
                        div()
                            .w_full()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(th.bg_input))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(46.0))
                                    .h(px(46.0))
                                    .rounded_md()
                                    .bg(rgb(0x2a2415))
                                    .border_1()
                                    .border_color(rgb(0x4a3d1c))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_svg("folder", 22.0, ACCENT_AMBER)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(th.text_primary))
                                            .child(format!(
                                                "{folder_name} · {} archivos (sin ZIP)",
                                                files.len()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .child(format!(
                                                "{} · {preview_str}",
                                                format_bytes(total_bytes)
                                            )),
                                    ),
                            )
                            .into_any_element()
                    }
                    Some(PendingPayload::Files(paths)) => {
                        let total_bytes: u64 = paths
                            .iter()
                            .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
                            .sum();
                        let names: Vec<String> = paths
                            .iter()
                            .take(3)
                            .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string))
                            .collect();
                        let mut preview_names = names.join(", ");
                        if paths.len() > 3 {
                            preview_names.push_str(&format!(" +{} más", paths.len() - 3));
                        }
                        div()
                            .w_full()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(th.bg_input))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(46.0))
                                    .h(px(46.0))
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xl()
                                    .child("📦"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(th.text_primary))
                                            .child(format!(
                                                "{} archivos · {}",
                                                paths.len(),
                                                format_bytes(total_bytes)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.text_muted))
                                            .child(preview_names),
                                    ),
                            )
                            .into_any_element()
                    }
                    Some(PendingPayload::Text(t)) => {
                        let has_url = extract_first_url(t).is_some();
                        let mut snippet: String = t.chars().take(160).collect();
                        if t.chars().count() > 160 {
                            snippet.push('…');
                        }
                        let meta = if has_url {
                            format!("Enlace detectado · {} caract.", t.chars().count())
                        } else {
                            format!("Texto · {} caract.", t.chars().count())
                        };
                        div()
                            .w_full()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(th.bg_input))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .items_start()
                            .gap_2p5()
                            .child(
                                div()
                                    .text_lg()
                                    .flex_shrink_0()
                                    .child(if has_url { "🔗" } else { "💬" }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(th.text_primary))
                                            .child(snippet),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(if has_url {
                                                ACCENT_BLUE
                                            } else {
                                                TEXT_MUTED
                                            }))
                                            .child(meta),
                                    ),
                            )
                            .into_any_element()
                    }
                    None => div().into_any_element(),
                };

                let group_rows: Vec<_> = self.snapshot.groups.clone();
                let contact_rows: Vec<_> = self
                    .snapshot
                    .contacts
                    .iter()
                    .map(|c| (c.clone(), self.is_contact_online(c)))
                    .collect();

                self.modal_shell(
                    "¿A quién se lo envías?",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(preview_card)
                        .child(
                            div()
                                .id("pick-any")
                                .px_3()
                                .py_2p5()
                                .rounded_md()
                                .bg(rgb(th.bg_card))
                                .border_1()
                                .border_color(rgb(th.border))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(th.bg_card_hover)).border_color(rgb(th.accent)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_pending_send(None, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(div().text_base().child("🗂"))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(rgb(th.text_primary))
                                                        .child("Cualquier equipo"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(th.text_muted))
                                                        .child("El primero que se conecte lo recoge"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.accent))
                                        .child("Enviar →"),
                                ),
                        )
                        .when(!group_rows.is_empty(), |this| {
                            this.child(
                                div()
                                    .pt_1()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(th.text_muted))
                                    .child("GRUPOS"),
                            )
                            .children(group_rows.into_iter().map(|grp| {
                                let gid = grp.id.clone();
                                div()
                                    .id(SharedString::from(format!("pick-grp-{}", grp.id)))
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.amber))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.confirm_pending_send_ex(None, Some(gid.clone()), cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(icon_svg(&grp.icon, 16.0, ACCENT_AMBER))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(
                                                                gpui::FontWeight::SEMIBOLD,
                                                            )
                                                            .text_color(rgb(th.text_primary))
                                                            .child(grp.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(th.text_muted))
                                                            .child(format!(
                                                                "{} destinatarios independientes",
                                                                grp.member_ids.len()
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(th.amber))
                                            .child("Enviar grupo →"),
                                    )
                            }))
                        })
                        .children(contact_rows.into_iter().map(|(c, online)| {
                            let cid = c.id.clone();
                            let addr = match (c.ip.trim().is_empty(), c.normalized_tailscale_ip()) {
                                (false, Some(ts)) => format!("{} · VPN {}", c.ip, ts),
                                (false, None) => format!("{}:{}", c.ip, c.port),
                                (true, Some(ts)) => format!("VPN {ts}:{}", c.port),
                                (true, None) => format!(":{}", c.port),
                            };
                            div()
                                .id(SharedString::from(format!("pick-{}", c.id)))
                                .px_3()
                                .py_2p5()
                                .rounded_md()
                                .bg(rgb(th.bg_card))
                                .border_1()
                                .border_color(rgb(if online { ACCENT_EMERALD } else { BORDER }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(th.bg_card_hover)).border_color(rgb(th.accent)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.confirm_pending_send(Some(cid.clone()), cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(icon_svg(&c.icon, 16.0, th.accent))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(if online {
                                                                    ACCENT_EMERALD
                                                                } else {
                                                                    TEXT_MUTED
                                                                }))
                                                                .child("●"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(rgb(th.text_primary))
                                                                .child(c.name.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(th.text_muted))
                                                        .child(addr),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(ACCENT_EMERALD))
                                        .child("Enviar →"),
                                )
                        }))
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .child(self.btn_secondary("Cancelar", cx)),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::SettingsForm => {
                let th = self.palette();
                let current_theme = self.cfg_theme.clone();
                let dl_path = self.cfg_download_dir.to_string_lossy().to_string();
                let section_card = |label: &'static str| {
                    div()
                        .w_full()
                        .min_w_0()
                        .p_3p5()
                        .rounded_xl()
                        .bg(rgb(th.bg_card))
                        .border_1()
                        .border_color(rgb(th.border))
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(th.accent))
                                .child(label),
                        )
                };
                self.modal_shell(
                    "Ajustes de este equipo",
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        // Theme switcher card (live preview!)
                        .child(
                            section_card("TEMA VISUAL")
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .gap_2()
                                        .children(THEME_IDS.iter().map(|(id, label, swatch)| {
                                            let tid = (*id).to_string();
                                            let active = current_theme == *id;
                                            div()
                                                .id(SharedString::from(format!("theme-{id}")))
                                                .flex_1()
                                                .h(px(38.0))
                                                .px_3()
                                                .rounded_lg()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap_2()
                                                .cursor_pointer()
                                                .bg(rgb(if active {
                                                    th.accent_soft
                                                } else {
                                                    th.bg_input
                                                }))
                                                .border_1()
                                                .border_color(rgb(if active {
                                                    th.accent
                                                } else {
                                                    th.border
                                                }))
                                                .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.cfg_theme = tid.clone();
                                                    let mut next_cfg = this.snapshot.config.clone();
                                                    next_cfg.theme = tid.clone();
                                                    if this.core.update_config(next_cfg).is_ok() {
                                                        this.snapshot = this.core.snapshot();
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .w(px(12.0))
                                                        .h(px(12.0))
                                                        .rounded_full()
                                                        .bg(rgb(*swatch)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(rgb(if active {
                                                            th.text_primary
                                                        } else {
                                                            th.text_secondary
                                                        }))
                                                        .child(*label),
                                                )
                                        })),
                                ),
                        )
                        // Identity card
                        .child(
                            section_card("EQUIPO E IDENTIDAD")
                                .child(self.form_input(
                                    "Nombre visible en la red",
                                    &self.cfg_name,
                                    "Mi PC",
                                    ActiveField::SettingsName,
                                    cx,
                                ))
                                .child(self.icon_picker(&self.cfg_icon, true, cx))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(th.text_secondary))
                                                .child("Carpeta de descargas"),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .h(px(36.0))
                                                        .px_3()
                                                        .rounded_lg()
                                                        .bg(rgb(th.bg_input))
                                                        .border_1()
                                                        .border_color(rgb(th.border))
                                                        .flex()
                                                        .items_center()
                                                        .overflow_hidden()
                                                        .text_xs()
                                                        .text_color(rgb(th.text_primary))
                                                        .child(dl_path),
                                                )
                                                .child(
                                                    div()
                                                        .id("btn-pick-folder")
                                                        .h(px(36.0))
                                                        .px_4()
                                                        .rounded_lg()
                                                        .bg(rgb(th.bg_input))
                                                        .border_1()
                                                        .border_color(rgb(th.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .flex_shrink_0()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(rgb(th.text_primary))
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pick_download_folder(cx);
                                                        }))
                                                        .child("Elegir"),
                                                ),
                                        ),
                                ),
                        )
                        // Network & Security card
                        .child(
                            section_card("RED Y SEGURIDAD")
                                .child(self.form_input(
                                    "Subred / VLAN (nombre de sala · opcional)",
                                    &self.cfg_vlan_name,
                                    "ej. casa, familia, oficina",
                                    ActiveField::SettingsVlan,
                                    cx,
                                ))
                                .child(self.form_input(
                                    "PIN / Contraseña de seguridad (opcional)",
                                    &self.cfg_network_pin,
                                    "Deja vacío para red abierta",
                                    ActiveField::SettingsPin,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .gap_2()
                                        .child(div().flex_1().min_w_0().child(self.form_input(
                                            "Puerto TCP",
                                            &self.cfg_tcp_port,
                                            "42778",
                                            ActiveField::SettingsTcpPort,
                                            cx,
                                        )))
                                        .child(div().flex_1().min_w_0().child(self.form_input(
                                            "Puerto UDP",
                                            &self.cfg_udp_port,
                                            "42777",
                                            ActiveField::SettingsUdpPort,
                                            cx,
                                        ))),
                                ),
                        )
                        // Behavior switches card
                        .child(
                            section_card("COMPORTAMIENTO")
                                .child(self.switch_row(
                                    "toggle-autosync",
                                    "Descargar automáticamente pendientes",
                                    "Recibe archivos al instante al detectar equipos en red",
                                    self.cfg_auto_sync,
                                    th,
                                    |this, cx| {
                                        this.cfg_auto_sync = !this.cfg_auto_sync;
                                        cx.notify();
                                    },
                                    cx,
                                ))
                                .child(self.switch_row(
                                    "toggle-notifs",
                                    if cfg!(target_os = "windows") {
                                        "Notificaciones nativas de Windows"
                                    } else {
                                        "Notificaciones nativas del sistema"
                                    },
                                    "Aviso del sistema cuando llega un archivo o mensaje",
                                    self.cfg_notifications_enabled,
                                    th,
                                    |this, cx| {
                                        this.cfg_notifications_enabled =
                                            !this.cfg_notifications_enabled;
                                        cx.notify();
                                    },
                                    cx,
                                ))
                                .child(self.switch_row(
                                    "toggle-tray",
                                    "Mantener en segundo plano (bandeja)",
                                    "Sigue escuchando envíos con mínimo consumo",
                                    self.cfg_minimize_to_tray,
                                    th,
                                    |this, cx| {
                                        this.cfg_minimize_to_tray = !this.cfg_minimize_to_tray;
                                        cx.notify();
                                    },
                                    cx,
                                ))
                                .child(self.switch_row(
                                    "toggle-autostart",
                                    if cfg!(target_os = "windows") {
                                        "Iniciar automáticamente con Windows"
                                    } else {
                                        "Iniciar automáticamente con el sistema"
                                    },
                                    "Arranca el buzón solo al iniciar sesión",
                                    self.cfg_start_with_windows,
                                    th,
                                    |this, cx| {
                                        this.cfg_start_with_windows = !this.cfg_start_with_windows;
                                        cx.notify();
                                    },
                                    cx,
                                )),
                        )
                        // Preferences & Pairing card
                        .child(
                            section_card("PREFERENCIAS Y EMPAREJAMIENTO")
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(th.text_secondary))
                                                .child("Auto-limpieza del historial"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(
                                                    [
                                                        (0u64, "Nunca"),
                                                        (1, "1 h"),
                                                        (6, "6 h"),
                                                        (24, "24 h"),
                                                        (168, "7 días"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(h, lbl)| {
                                                        let active =
                                                            self.cfg_history_retention_hours == h;
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "ret-{h}"
                                                            )))
                                                            .h(px(34.0))
                                                            .px_3p5()
                                                            .rounded_lg()
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .bg(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.bg_input
                                                            }))
                                                            .border_1()
                                                            .border_color(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.border
                                                            }))
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(rgb(if active {
                                                                th.accent_fg
                                                            } else {
                                                                th.text_secondary
                                                            }))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.cfg_history_retention_hours =
                                                                        h;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(lbl)
                                                    }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(th.text_secondary))
                                                .child("Modo de energía (frecuencia de refresco)"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(
                                                    [
                                                        (2u64, "Tiempo real (2 s)"),
                                                        (5, "Equilibrado (5 s)"),
                                                        (15, "Ahorro (15 s)"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(secs, lbl)| {
                                                        let active =
                                                            self.cfg_refresh_interval_secs == secs;
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "pwr-{secs}"
                                                            )))
                                                            .h(px(34.0))
                                                            .px_3p5()
                                                            .rounded_lg()
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .bg(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.bg_input
                                                            }))
                                                            .border_1()
                                                            .border_color(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.border
                                                            }))
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(rgb(if active {
                                                                th.accent_fg
                                                            } else {
                                                                th.text_secondary
                                                            }))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.cfg_refresh_interval_secs =
                                                                        secs;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(lbl)
                                                    }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(th.text_secondary))
                                                .child("Modo de recepción"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(
                                                    [
                                                        ("auto", "Aceptar siempre"),
                                                        ("contacts_only", "Solo guardados"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(mode, lbl)| {
                                                        let m = mode.to_string();
                                                        let active = self.cfg_receive_mode == mode;
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "rcv-{mode}"
                                                            )))
                                                            .h(px(34.0))
                                                            .px_3p5()
                                                            .rounded_lg()
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .bg(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.bg_input
                                                            }))
                                                            .border_1()
                                                            .border_color(rgb(if active {
                                                                th.accent
                                                            } else {
                                                                th.border
                                                            }))
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(rgb(if active {
                                                                th.accent_fg
                                                            } else {
                                                                th.text_secondary
                                                            }))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.cfg_receive_mode =
                                                                        m.clone();
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(lbl)
                                                    }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("btn-copy-qr-payload")
                                        .w_full()
                                        .h(px(38.0))
                                        .px_4()
                                        .rounded_lg()
                                        .bg(rgb(th.accent_soft))
                                        .border_1()
                                        .border_color(rgb(th.accent))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap_2()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(th.accent))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(th.bg_card_hover)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let payload = this.snapshot.config.qr_payload(
                                                &this.snapshot.local_ip,
                                                this.snapshot.tailscale_ip.as_deref(),
                                            );
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                payload,
                                            ));
                                            this.core.set_event(
                                                "Código de emparejamiento copiado para el móvil",
                                            );
                                            this.refresh(cx);
                                        }))
                                        .child(icon_svg("clipboard", 14.0, th.accent))
                                        .child("Copiar código de emparejamiento (para añadir en móvil)"),
                                ),
                        )
                        // Footer buttons
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(self.btn_secondary("Cancelar", cx))
                                .child(
                                    div()
                                        .id("btn-save-settings")
                                        .h(px(38.0))
                                        .px_5()
                                        .rounded_lg()
                                        .bg(rgb(th.accent))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(th.accent_fg))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(th.accent_hover)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_settings(cx);
                                        }))
                                        .child("Guardar cambios"),
                                ),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::GroupForm { editing_id } => {
                let title = if editing_id.is_some() {
                    "Editar grupo"
                } else {
                    "Crear grupo de destinatarios"
                };
                let contacts = self.snapshot.contacts.clone();
                self.modal_shell(
                    title,
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(self.form_input(
                            "Nombre del grupo (ej. Familia, PCs Casa)",
                            &self.grp_name,
                            "Familia",
                            ActiveField::GroupName,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(th.text_secondary))
                                        .child("Equipos en este grupo"),
                                )
                                .children(contacts.into_iter().map(|c| {
                                    let cid = c.id.clone();
                                    let checked = self.grp_member_ids.contains(&c.id);
                                    div()
                                        .id(SharedString::from(format!("grp-mem-{}", c.id)))
                                        .px_3()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(if checked { th.accent_soft } else { BG_CARD }))
                                        .border_1()
                                        .border_color(rgb(if checked {
                                            ACCENT_BLUE
                                        } else {
                                            BORDER
                                        }))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(pos) = this
                                                .grp_member_ids
                                                .iter()
                                                .position(|x| x == &cid)
                                            {
                                                this.grp_member_ids.remove(pos);
                                            } else {
                                                this.grp_member_ids.push(cid.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(if checked {
                                                    ACCENT_EMERALD
                                                } else {
                                                    TEXT_MUTED
                                                }))
                                                .child(if checked { "☑" } else { "☐" }),
                                        )
                                        .child(icon_svg(&c.icon, 14.0, th.accent))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(th.text_primary))
                                                .child(c.name),
                                        )
                                })),
                        )
                        .when_some(self.form_error.clone(), |this, err| {
                            this.child(div().text_xs().text_color(rgb(th.rose)).child(err))
                        })
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(self.btn_secondary("Cancelar", cx))
                                .child(
                                    div()
                                        .id("btn-save-group")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(th.accent))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.accent_fg))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_group(cx);
                                        }))
                                        .child("Guardar grupo"),
                                ),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::ConfirmClose => {
                let pending = self.core.pending_outgoing_count();
                self.modal_shell(
                    "¿Seguro que quieres cerrar?",
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(th.text_secondary))
                                .child(format!(
                                    "Tienes {pending} envío(s) pendiente(s) en cola. Si cierras ahora, no se entregarán hasta que vuelvas a abrir RocaBuzon."
                                )),
                        )
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("btn-stay-open")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(th.accent))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.accent_fg))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modal = ModalKind::None;
                                            cx.notify();
                                        }))
                                        .child("Seguir abierto"),
                                )
                                .child(
                                    div()
                                        .id("btn-force-close")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .bg(rgb(th.rose_dark))
                                        .border_1()
                                        .border_color(rgb(th.rose))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(th.rose))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, window, _cx| {
                                            this.force_close = true;
                                            window.remove_window();
                                        }))
                                        .child("Cerrar igual"),
                                ),
                        ),
                    cx,
                )
                .into_any_element()
            }
            ModalKind::PhotoViewer {
                title,
                path,
                size_bytes,
            } => {
                let title = title.clone();
                let path_ext = path.clone();
                let path_dir = path.clone();
                let size_lbl = format_bytes(*size_bytes);
                let img_opt = self.preview_image.clone();

                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_full()
                    .bg(gpui::rgba(0x000000d8))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_6()
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .max_w(px(960.0))
                            .max_h(px(680.0))
                            .p_4()
                            .rounded_xl()
                            .bg(rgb(th.bg_modal))
                            .border_1()
                            .border_color(rgb(th.border))
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(th.text_primary))
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(th.text_muted))
                                                    .child(size_lbl),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .id("btn-photo-external")
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .bg(rgb(th.bg_card_hover))
                                                    .text_xs()
                                                    .text_color(rgb(th.text_primary))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(th.border)))
                                                    .on_click(move |_, _, _| {
                                                        open_path_default(&path_ext);
                                                    })
                                                    .child("Abrir externa"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-photo-folder")
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .bg(rgb(th.bg_card_hover))
                                                    .text_xs()
                                                    .text_color(rgb(th.text_primary))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(th.border)))
                                                    .on_click(move |_, _, _| {
                                                        open_in_file_manager(&path_dir);
                                                    })
                                                    .child("Carpeta"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-photo-close")
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_md()
                                                    .bg(rgb(th.accent))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(th.accent_fg))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.modal = ModalKind::None;
                                                        this.preview_image = None;
                                                        cx.notify();
                                                    }))
                                                    .child("Cerrar"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .rounded_lg()
                                    .bg(rgb(th.bg_main))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .p_2()
                                    .when_some(img_opt, |this, image| {
                                        this.child(
                                            img(image)
                                                .w_full()
                                                .h_full()
                                                .object_fit(ObjectFit::Contain),
                                        )
                                    }),
                            ),
                    )
                    .into_any_element()
            }
        }
    }

    fn modal_shell(
        &self,
        title: &str,
        content: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let th = self.palette();
        let width = if matches!(self.modal, ModalKind::SettingsForm) {
            600.0
        } else {
            520.0
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h_full()
            .bg(gpui::rgba(0x000000b0))
            .flex()
            .items_center()
            .justify_center()
            .p_5()
            .child(
                div()
                    .w(px(width))
                    .max_w_full()
                    .max_h(px(640.0))
                    .overflow_hidden()
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(th.bg_modal))
                    .border_1()
                    .border_color(rgb(th.border))
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .when(matches!(self.modal, ModalKind::SettingsForm), |d| {
                                        d.child(
                                            div()
                                                .w(px(32.0))
                                                .h(px(32.0))
                                                .rounded_lg()
                                                .bg(rgb(th.accent_soft))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(icon_svg("settings", 16.0, th.accent)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(th.text_primary))
                                            .child(title.to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-modal-close-x")
                                    .w(px(32.0))
                                    .h(px(32.0))
                                    .rounded_lg()
                                    .bg(rgb(th.bg_card))
                                    .border_1()
                                    .border_color(rgb(th.border))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(th.rose_dark)).border_color(rgb(th.rose))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = ModalKind::None;
                                        this.active_field = None;
                                        this.preview_image = None;
                                        cx.notify();
                                    }))
                                    .child(icon_svg("close", 15.0, th.text_secondary)),
                            ),
                    )
                    .child(
                        div()
                            .id("modal-body-scroll")
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .overflow_y_scroll()
                            .pr_1()
                            .child(content),
                    ),
            )
    }

    fn form_input(
        &self,
        label: &str,
        value: &str,
        placeholder: &str,
        field: ActiveField,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let th = self.palette();
        let focused = self.active_field == Some(field);
        let is_empty = value.is_empty();
        let caret = if self.cursor_blink_on { "|" } else { " " };
        let display = if focused {
            if is_empty {
                format!("{caret}{placeholder}")
            } else {
                format!("{value}{caret}")
            }
        } else if is_empty {
            placeholder.to_string()
        } else {
            value.to_string()
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(th.text_secondary))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("input-{label}")))
                    .w_full()
                    .min_w_0()
                    .h(px(36.0))
                    .px_3()
                    .rounded_lg()
                    .bg(rgb(th.bg_input))
                    .border_1()
                    .border_color(rgb(if focused { th.border_focus } else { th.border }))
                    .flex()
                    .items_center()
                    .text_sm()
                    .text_color(rgb(if is_empty {
                        if focused {
                            th.text_secondary
                        } else {
                            th.text_muted
                        }
                    } else {
                        th.text_primary
                    }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.active_field = Some(field);
                        this.cursor_blink_on = true;
                        this.focus_handle.focus(window, cx);
                        cx.notify();
                    }))
                    .child(display),
            )
    }

    fn icon_picker(
        &self,
        selected: &str,
        for_settings: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let th = self.palette();
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(th.text_secondary))
                    .child("Icono"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1p5()
                    .children(ICON_PRESETS.iter().map(|(key, label)| {
                        let k = (*key).to_string();
                        let active = selected == *key;
                        div()
                            .id(SharedString::from(format!("icon-{for_settings}-{key}")))
                            .h(px(32.0))
                            .px_2p5()
                            .rounded_lg()
                            .cursor_pointer()
                            .bg(rgb(if active {
                                th.accent_soft
                            } else {
                                th.bg_input
                            }))
                            .border_1()
                            .border_color(rgb(if active { th.accent } else { th.border }))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(if active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(rgb(if active {
                                th.text_primary
                            } else {
                                th.text_secondary
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if for_settings {
                                    this.cfg_icon = k.clone();
                                } else {
                                    this.form_icon = k.clone();
                                }
                                cx.notify();
                            }))
                            .child(icon_svg(
                                key,
                                14.0,
                                if active {
                                    th.accent
                                } else {
                                    th.text_secondary
                                },
                            ))
                            .child(*label)
                    })),
            )
    }

    fn btn_secondary(&self, label: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        div()
            .id(SharedString::from(format!("btn-cancel-{label}")))
            .h(px(38.0))
            .px_4()
            .rounded_lg()
            .bg(rgb(th.bg_card))
            .border_1()
            .border_color(rgb(th.border))
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(rgb(th.text_secondary))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(th.bg_card_hover)).text_color(rgb(th.text_primary)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.modal = ModalKind::None;
                this.active_field = None;
                cx.notify();
            }))
            .child(label.to_string())
    }
}

impl Render for RocaBuzonApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.palette();
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_drop(cx.listener(|this, external: &ExternalPaths, _, cx| {
                let paths: Vec<PathBuf> = external.paths().to_vec();
                this.handle_dropped_paths(paths, cx);
            }))
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .bg(rgb(th.bg_main))
            .text_color(rgb(th.text_primary))
            .child(self.render_sidebar(cx))
            .child(self.render_main(cx))
            .child(self.render_modal(cx))
    }
}

fn contact_monogram(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "EQ".to_string();
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() >= 2 {
        let a = words[0].chars().next().unwrap_or('E');
        let b = words[1].chars().next().unwrap_or('Q');
        return format!("{a}{b}").to_uppercase();
    }
    // CamelCase support: "RocaMovil" -> "RM"
    let chars: Vec<char> = trimmed.chars().collect();
    let first = chars[0];
    if let Some(second_upper) = chars.iter().skip(1).find(|c| c.is_uppercase()) {
        return format!("{first}{second_upper}").to_uppercase();
    }
    chars.iter().take(2).collect::<String>().to_uppercase()
}

#[allow(dead_code)]
fn device_badge_code(icon_key: &str) -> &'static str {
    match icon_key {
        "pc" => "PC",
        "laptop" => "LP",
        "phone" => "MV",
        "tablet" => "TB",
        "server" => "SV",
        "sister" | "person" => "PE",
        "family" => "FA",
        "home" => "HM",
        "work" => "TR",
        "gaming" => "GM",
        "tv" => "TV",
        "star" => "★",
        "heart" => "♥",
        "box" => "BZ",
        "rocket" => "RK",
        "cloud" => "CL",
        "music" => "MU",
        "camera" => "CM",
        "cat" => "CT",
        "dog" => "DG",
        "coffee" => "CF",
        "zap" => "ZP",
        "shield" => "SH",
        "folder" => "FL",
        _ => "EQ",
    }
}

fn collect_folder_files(root: &std::path::Path) -> Vec<(PathBuf, String)> {
    let root_name = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("carpeta")
        .to_string();
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                if let Ok(rel) = path.strip_prefix(root) {
                    let rel_str = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    if !rel_str.is_empty() {
                        out.push((path, format!("{root_name}/{rel_str}")));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn open_in_file_manager(path: &PathBuf) {
    #[cfg(target_os = "windows")]
    {
        if path.is_file() {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer").arg(path).spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path.as_path()
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = path;
    }
}

fn open_path_default(path: &PathBuf) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = path;
    }
}

fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = url;
    }
}

fn is_image_path(path: &std::path::Path) -> bool {
    image_format_for_path(path).is_some()
}

fn image_format_for_path(path: &std::path::Path) -> Option<ImageFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "webp" => Some(ImageFormat::Webp),
        "gif" => Some(ImageFormat::Gif),
        "bmp" => Some(ImageFormat::Bmp),
        _ => None,
    }
}

fn extract_first_url(text: &str) -> Option<String> {
    for raw in text.split_whitespace() {
        let trimmed = raw.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';')
        });
        let trimmed = trimmed.trim_end_matches('.');
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            if trimmed.len() > 10 {
                return Some(trimmed.to_string());
            }
        } else if lower.starts_with("www.") && trimmed.len() > 7 && trimmed.contains('.') {
            return Some(format!("https://{trimmed}"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn detects_urls_in_messages() {
        assert_eq!(
            extract_first_url("Mira esto https://github.com/RocamanMC/RocaBuzon."),
            Some("https://github.com/RocamanMC/RocaBuzon".to_string())
        );
        assert_eq!(
            extract_first_url("entra en www.ejemplo.com!"),
            Some("https://www.ejemplo.com!".to_string())
        );
        assert_eq!(extract_first_url("hola que tal"), None);
    }

    #[test]
    fn detects_supported_image_extensions() {
        assert!(is_image_path(Path::new("foto.JPG")));
        assert!(is_image_path(Path::new("captura.png")));
        assert!(is_image_path(Path::new("anim.gif")));
        assert!(!is_image_path(Path::new("archivo.zip")));
        assert!(!is_image_path(Path::new("nota.txt")));
    }

    #[test]
    fn collects_folder_files_preserving_relative_paths() {
        let base = std::env::temp_dir().join("rocabuzon_test_folder_walk");
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("MiCarpeta");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.txt"), b"1").unwrap();
        std::fs::write(root.join("sub").join("b.txt"), b"2").unwrap();

        let files = collect_folder_files(&root);
        let rels: Vec<String> = files.into_iter().map(|(_, r)| r).collect();
        assert_eq!(rels, vec!["MiCarpeta/a.txt", "MiCarpeta/sub/b.txt"]);
        let _ = std::fs::remove_dir_all(&base);
    }
}

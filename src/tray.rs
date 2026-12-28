#[cfg(target_os = "windows")]
mod imp {
    use core::ffi::c_void;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    type HWND = isize;
    type HINSTANCE = isize;
    type HICON = isize;
    type HMENU = isize;
    type HBRUSH = isize;
    type HCURSOR = isize;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type BOOL = i32;
    type UINT = u32;
    type DWORD = u32;
    type ATOM = u16;

    const WM_USER: UINT = 0x0400;
    const WM_TRAYICON: UINT = WM_USER + 42;
    const WM_LBUTTONUP: LPARAM = 0x0202;
    const WM_LBUTTONDBLCLK: LPARAM = 0x0203;
    const WM_RBUTTONUP: LPARAM = 0x0205;
    const WM_CONTEXTMENU: LPARAM = 0x007B;
    const WM_DESTROY: UINT = 0x0002;
    const WM_COMMAND: UINT = 0x0111;

    const NIM_ADD: DWORD = 0x00000000;
    const NIM_DELETE: DWORD = 0x00000002;
    const NIF_MESSAGE: UINT = 0x00000001;
    const NIF_ICON: UINT = 0x00000002;
    const NIF_TIP: UINT = 0x00000004;

    const IMAGE_ICON: UINT = 1;
    const LR_DEFAULTSIZE: UINT = 0x00000040;
    const LR_SHARED: UINT = 0x00008000;

    const MF_STRING: UINT = 0x00000000;
    const MF_SEPARATOR: UINT = 0x00000800;
    const TPM_RIGHTBUTTON: UINT = 0x0002;
    const TPM_NONOTIFY: UINT = 0x0080;
    const TPM_RETURNCMD: UINT = 0x0100;

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const ID_MENU_OPEN: usize = 1001;
    const ID_MENU_EXIT: usize = 1002;
    const TRAY_ICON_ID: UINT = 1;
    const TRAY_CLASS_NAME: &str = "RocaBuzonTrayMsgWindow";

    static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static TRAY_STARTED: AtomicBool = AtomicBool::new(false);

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
        time: DWORD,
        pt: POINT,
        l_private: DWORD,
    }

    #[repr(C)]
    struct WNDCLASSEXW {
        cb_size: UINT,
        style: UINT,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: HCURSOR,
        hbr_background: HBRUSH,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: HICON,
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: DWORD,
        h_wnd: HWND,
        u_id: UINT,
        u_flags: UINT,
        u_callback_message: UINT,
        h_icon: HICON,
        sz_tip: [u16; 128],
        dw_state: DWORD,
        dw_state_mask: DWORD,
        sz_info: [u16; 256],
        u_timeout_or_version: UINT,
        sz_info_title: [u16; 64],
        dw_info_flags: DWORD,
        guid_item: [u8; 16],
        h_balloon_icon: HICON,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
        fn GetCurrentProcessId() -> DWORD;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(dw_message: DWORD, lp_data: *mut NOTIFYICONDATAW) -> BOOL;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
        fn CreateWindowExW(
            dw_ex_style: DWORD,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: DWORD,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn GetMessageW(
            lp_msg: *mut MSG,
            h_wnd: HWND,
            w_msg_filter_min: UINT,
            w_msg_filter_max: UINT,
        ) -> BOOL;
        fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostQuitMessage(n_exit_code: i32);
        fn LoadImageW(
            h_inst: HINSTANCE,
            name: *const u16,
            r#type: UINT,
            cx: i32,
            cy: i32,
            fu_load: UINT,
        ) -> isize;
        fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> HICON;
        fn CreatePopupMenu() -> HMENU;
        fn AppendMenuW(
            h_menu: HMENU,
            u_flags: UINT,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> BOOL;
        fn TrackPopupMenu(
            h_menu: HMENU,
            u_flags: UINT,
            x: i32,
            y: i32,
            n_reserved: i32,
            h_wnd: HWND,
            prc_rect: *const c_void,
        ) -> BOOL;
        fn DestroyMenu(h_menu: HMENU) -> BOOL;
        fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
        fn SetForegroundWindow(h_wnd: HWND) -> BOOL;
        fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> BOOL;
        fn IsWindow(h_wnd: HWND) -> BOOL;
        fn IsWindowVisible(h_wnd: HWND) -> BOOL;
        fn GetWindowThreadProcessId(h_wnd: HWND, lpdw_process_id: *mut DWORD) -> DWORD;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(HWND, LPARAM) -> BOOL,
            l_param: LPARAM,
        ) -> BOOL;
        fn GetClassNameW(h_wnd: HWND, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn SetMenuDefaultItem(h_menu: HMENU, u_item: UINT, f_by_pos: UINT) -> BOOL;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn find_main_hwnd() -> HWND {
        let cached = MAIN_HWND.load(Ordering::SeqCst);
        if cached != 0 && unsafe { IsWindow(cached) != 0 } {
            return cached;
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
            let target_pid = unsafe { GetCurrentProcessId() };
            let mut pid: DWORD = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid != target_pid {
                return 1;
            }
            if unsafe { IsWindowVisible(hwnd) == 0 } {
                return 1;
            }
            let mut cls_buf = [0u16; 128];
            let len = unsafe { GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32) };
            if len > 0 {
                let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
                if cls == TRAY_CLASS_NAME {
                    return 1;
                }
            }
            unsafe {
                let out = l_param as *mut HWND;
                *out = hwnd;
            }
            0
        }
        let mut found: HWND = 0;
        unsafe {
            EnumWindows(enum_cb, (&mut found as *mut HWND) as LPARAM);
        }
        if found != 0 {
            MAIN_HWND.store(found, Ordering::SeqCst);
        }
        found
    }

    pub fn hide_main_window() -> bool {
        let hwnd = find_main_hwnd();
        if hwnd == 0 {
            return false;
        }
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        true
    }

    pub fn show_main_window() {
        let hwnd = find_main_hwnd();
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn remove_tray() {
        let tray_hwnd = TRAY_HWND.load(Ordering::SeqCst);
        if tray_hwnd == 0 {
            return;
        }
        let mut nid = unsafe { std::mem::zeroed::<NOTIFYICONDATAW>() };
        nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
        nid.h_wnd = tray_hwnd;
        nid.u_id = TRAY_ICON_ID;
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
        }
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        let menu = unsafe { CreatePopupMenu() };
        if menu == 0 {
            return;
        }
        let open_txt = to_wide("Abrir RocaBuzon");
        let exit_txt = to_wide("Salir del todo");
        unsafe {
            AppendMenuW(menu, MF_STRING, ID_MENU_OPEN, open_txt.as_ptr());
            SetMenuDefaultItem(menu, ID_MENU_OPEN as UINT, 0);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, ID_MENU_EXIT, exit_txt.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);
            match cmd as usize {
                ID_MENU_OPEN => show_main_window(),
                ID_MENU_EXIT => {
                    remove_tray();
                    std::process::exit(0);
                }
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let event = l_param & 0xFFFF;
                if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                    show_main_window();
                } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                    unsafe { show_context_menu(hwnd) };
                }
                0
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                match id {
                    ID_MENU_OPEN => show_main_window(),
                    ID_MENU_EXIT => {
                        remove_tray();
                        std::process::exit(0);
                    }
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                remove_tray();
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    pub fn spawn_tray() {
        if TRAY_STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("rocabuzon-tray".to_string())
            .spawn(|| unsafe {
                let h_inst = GetModuleHandleW(std::ptr::null());
                let class_name = to_wide(TRAY_CLASS_NAME);
                let wnd_name = to_wide("RocaBuzon Tray");
                let wc = WNDCLASSEXW {
                    cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
                    style: 0,
                    lpfn_wnd_proc: Some(wnd_proc),
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: h_inst,
                    h_icon: 0,
                    h_cursor: 0,
                    hbr_background: 0,
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                    h_icon_sm: 0,
                };
                RegisterClassExW(&wc);

                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    wnd_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    h_inst,
                    std::ptr::null_mut(),
                );
                if hwnd == 0 {
                    return;
                }
                TRAY_HWND.store(hwnd, Ordering::SeqCst);

                // Load app icon embedded by build.rs (resource ID 1), fallback to generic icon.
                let mut h_icon = LoadImageW(
                    h_inst,
                    1usize as *const u16,
                    IMAGE_ICON,
                    0,
                    0,
                    LR_DEFAULTSIZE | LR_SHARED,
                );
                if h_icon == 0 {
                    const IDI_APPLICATION: usize = 32512;
                    h_icon = LoadIconW(0, IDI_APPLICATION as *const u16);
                }

                let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
                nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
                nid.h_wnd = hwnd;
                nid.u_id = TRAY_ICON_ID;
                nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.u_callback_message = WM_TRAYICON;
                nid.h_icon = h_icon;

                let tip = "RocaBuzon — escuchando en segundo plano";
                let tip_w: Vec<u16> = OsStr::new(tip).encode_wide().collect();
                let copy_len = tip_w.len().min(nid.sz_tip.len() - 1);
                nid.sz_tip[..copy_len].copy_from_slice(&tip_w[..copy_len]);

                Shell_NotifyIconW(NIM_ADD, &mut nid);

                let mut msg = std::mem::zeroed::<MSG>();
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            });
    }
}

#[cfg(target_os = "windows")]
pub use imp::{hide_main_window, remove_tray, spawn_tray};

#[cfg(not(target_os = "windows"))]
pub fn spawn_tray() {}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn hide_main_window() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn remove_tray() {}

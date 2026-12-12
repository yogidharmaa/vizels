//! Thin Win32 helpers (raw FFI, no extra crates): cursor & mouse state, the
//! foreground window (for tucking the notch), TCP owner PIDs, process names,
//! NTFS file IDs (re-finding moved attachments) and the Windows Credential
//! Manager (used for the Google refresh token).

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct FileTime {
        pub low: u32,
        pub high: u32,
    }

    /// `CREDENTIALW` from wincred.h.
    #[repr(C)]
    pub struct CredentialW {
        pub flags: u32,
        pub kind: u32,
        pub target_name: *mut u16,
        pub comment: *mut u16,
        pub last_written: FileTime,
        pub credential_blob_size: u32,
        pub credential_blob: *mut u8,
        pub persist: u32,
        pub attribute_count: u32,
        pub attributes: *mut c_void,
        pub target_alias: *mut u16,
        pub user_name: *mut u16,
    }

    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    /// `MONITORINFO`
    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct MonitorInfo {
        pub cb_size: u32,
        pub monitor: Rect,
        pub work: Rect,
        pub flags: u32,
    }

    /// `BY_HANDLE_FILE_INFORMATION`
    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct ByHandleFileInformation {
        pub file_attributes: u32,
        pub creation_time: FileTime,
        pub last_access_time: FileTime,
        pub last_write_time: FileTime,
        pub volume_serial_number: u32,
        pub file_size_high: u32,
        pub file_size_low: u32,
        pub number_of_links: u32,
        pub file_index_high: u32,
        pub file_index_low: u32,
    }

    /// `FILE_ID_DESCRIPTOR` (dwSize, Type, 16-byte union aligned to 8).
    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy)]
    pub struct FileIdDescriptor {
        pub size: u32,
        pub kind: i32,
        pub id: [u64; 2],
    }

    /// `PROCESSENTRY32W` from tlhelp32.h.
    #[repr(C)]
    pub struct ProcessEntry32W {
        pub size: u32,
        pub cnt_usage: u32,
        pub process_id: u32,
        pub default_heap_id: usize,
        pub module_id: u32,
        pub cnt_threads: u32,
        pub parent_process_id: u32,
        pub pri_class_base: i32,
        pub flags: u32,
        pub exe_file: [u16; 260],
    }

    pub type EnumWindowsProc = unsafe extern "system" fn(*mut c_void, isize) -> i32;

    #[link(name = "user32")]
    extern "system" {
        pub fn GetCursorPos(point: *mut Point) -> i32;
        pub fn GetAsyncKeyState(vkey: i32) -> i16;
        pub fn GetForegroundWindow() -> *mut c_void;
        pub fn IsIconic(hwnd: *mut c_void) -> i32;
        pub fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        pub fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        pub fn IsZoomed(hwnd: *mut c_void) -> i32;
        pub fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        pub fn MonitorFromPoint(point: Point, flags: u32) -> *mut c_void;
        pub fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
        pub fn GetClassNameW(hwnd: *mut c_void, name: *mut u16, max: i32) -> i32;
        pub fn GetWindowTextW(hwnd: *mut c_void, text: *mut u16, max: i32) -> i32;
        pub fn GetWindowTextLengthW(hwnd: *mut c_void) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        pub fn EnumWindows(cb: EnumWindowsProc, lparam: isize) -> i32;
        pub fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        pub fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        pub fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        pub fn SetWindowPos(
            hwnd: *mut c_void,
            insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        pub fn GetWindow(hwnd: *mut c_void, cmd: u32) -> *mut c_void;
        pub fn OpenClipboard(owner: *mut c_void) -> i32;
        pub fn EmptyClipboard() -> i32;
        pub fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        pub fn CloseClipboard() -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmGetWindowAttribute(
            hwnd: *mut c_void,
            attr: u32,
            value: *mut c_void,
            size: u32,
        ) -> i32;
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        pub fn GetExtendedTcpTable(
            table: *mut c_void,
            size: *mut u32,
            order: i32,
            af: u32,
            class: i32,
            reserved: u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        pub fn QueryFullProcessImageNameW(
            process: *mut c_void,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> i32;
        pub fn CloseHandle(handle: *mut c_void) -> i32;
        pub fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        pub fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        pub fn GlobalUnlock(mem: *mut c_void) -> i32;
        pub fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        pub fn GetCurrentProcessId() -> u32;
        pub fn GetCurrentProcess() -> *mut c_void;
        pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        pub fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        pub fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *mut c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        pub fn GetFileInformationByHandle(
            file: *mut c_void,
            info: *mut ByHandleFileInformation,
        ) -> i32;
        pub fn OpenFileById(
            volume_hint: *mut c_void,
            id: *const FileIdDescriptor,
            access: u32,
            share: u32,
            security: *mut c_void,
            flags: u32,
        ) -> *mut c_void;
        pub fn GetFinalPathNameByHandleW(
            file: *mut c_void,
            path: *mut u16,
            len: u32,
            flags: u32,
        ) -> u32;
        pub fn GetVolumeInformationW(
            root: *const u16,
            name: *mut u16,
            name_len: u32,
            serial: *mut u32,
            max_component: *mut u32,
            fs_flags: *mut u32,
            fs_name: *mut u16,
            fs_name_len: u32,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        pub fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
        pub fn CredReadW(
            target: *const u16,
            kind: u32,
            flags: u32,
            credential: *mut *mut CredentialW,
        ) -> i32;
        pub fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
        pub fn CredFree(buffer: *mut c_void);
        pub fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        pub fn GetTokenInformation(
            token: *mut c_void,
            class: i32,
            info: *mut c_void,
            len: u32,
            ret_len: *mut u32,
        ) -> i32;
    }
}

/// `true` when Vizels runs as Administrator. Windows then blocks dragging
/// files onto it from Explorer (which runs as a normal user).
#[cfg(windows)]
pub fn is_elevated() -> bool {
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION: i32 = 20;
    unsafe {
        let mut token: *mut std::ffi::c_void = std::ptr::null_mut();
        if ffi::OpenProcessToken(ffi::GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevated: u32 = 0;
        let mut len: u32 = 0;
        let ok = ffi::GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            (&mut elevated as *mut u32).cast(),
            4,
            &mut len,
        );
        ffi::CloseHandle(token);
        ok != 0 && elevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// Position from Windows location services (GPS / Wi-Fi), as (latitude,
/// longitude). Fails when "Let desktop apps access your location" is off.
#[cfg(windows)]
pub fn locate() -> Result<(f64, f64), String> {
    use windows::Devices::Geolocation::Geolocator;
    use windows::Foundation::TimeSpan;
    const SECOND: i64 = 10_000_000;
    let locator = Geolocator::new().map_err(|e| e.to_string())?;
    let position = locator
        .GetGeopositionAsyncWithAgeAndTimeout(
            TimeSpan { Duration: 30 * 60 * SECOND },
            TimeSpan { Duration: 10 * SECOND },
        )
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let p = position
        .Coordinate()
        .and_then(|c| c.Point())
        .and_then(|pt| pt.Position())
        .map_err(|e| e.to_string())?;
    Ok((p.Latitude, p.Longitude))
}

#[cfg(not(windows))]
pub fn locate() -> Result<(f64, f64), String> {
    Err("unsupported".into())
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Cursor position in physical screen pixels.
#[cfg(windows)]
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = ffi::Point::default();
    let ok = unsafe { ffi::GetCursorPos(&mut p) };
    if ok != 0 {
        Some((p.x, p.y))
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn cursor_pos() -> Option<(i32, i32)> {
    None
}

/// `true` while the (physical) left mouse button is held — e.g. during a file drag.
#[cfg(windows)]
pub fn lbutton_down() -> bool {
    const VK_LBUTTON: i32 = 0x01;
    (unsafe { ffi::GetAsyncKeyState(VK_LBUTTON) } as u16 & 0x8000) != 0
}

#[cfg(not(windows))]
pub fn lbutton_down() -> bool {
    false
}

// ------------------------------------------------------- foreground window

/// Physical-pixel rectangle `(left, top, right, bottom)`.
pub type ScreenRect = (i32, i32, i32, i32);

#[derive(Debug, Clone, Copy)]
pub struct Foreground {
    /// Win32 handle of the active window (for Z-order checks).
    pub hwnd: isize,
    /// Covering its whole monitor, taskbar included (fullscreen video, games, F11).
    /// A merely maximized window does not count: the notch stays useful there.
    pub covers: bool,
    /// Maximized: its tab strip / toolbar sits right under the notch.
    pub maximized: bool,
    /// Its process (to tell a browser from other apps).
    pub pid: u32,
    /// Monitor of the foreground window.
    pub monitor: ScreenRect,
}

/// `true` when the active foreground window belongs to Vizels itself.
#[cfg(windows)]
pub fn foreground_is_self() -> bool {
    unsafe {
        let hwnd = ffi::GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        pid == ffi::GetCurrentProcessId()
    }
}

#[cfg(not(windows))]
pub fn foreground_is_self() -> bool {
    false
}

/// State of the active window, ignoring the desktop, the taskbar, cloaked UWP
/// windows (e.g. Windows Photos right after closing with Esc) and Vizels itself.
#[cfg(windows)]
pub fn foreground() -> Option<Foreground> {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    unsafe {
        let hwnd = ffi::GetForegroundWindow();
        if hwnd.is_null()
            || ffi::IsWindowVisible(hwnd) == 0
            || ffi::IsIconic(hwnd) != 0
            || is_window_cloaked(hwnd as isize)
        {
            return None;
        }
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == ffi::GetCurrentProcessId() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = ffi::GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "XamlExplorerHostIslandWindow"
                | "Shell_InputSwitchTopLevelWindow"
                | "ForegroundStaging"
                | "MultitaskingViewFrame"
                | "TaskListThumbnailWnd"
                | "DesktopWindowXamlSource"
        ) {
            return None;
        }
        let mon = ffi::MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = ffi::MonitorInfo {
            cb_size: std::mem::size_of::<ffi::MonitorInfo>() as u32,
            ..Default::default()
        };
        if mon.is_null() || ffi::GetMonitorInfoW(mon, &mut info) == 0 {
            return None;
        }
        let m = info.monitor;
        // Prefer DWM extended frame bounds so invisible 7 px resize shadows on
        // Windows 10/11 (especially with an auto-hidden taskbar) don't falsely
        // make normal windows look fullscreen.
        let mut r = ffi::Rect::default();
        let dwm_ok = ffi::DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut ffi::Rect).cast(),
            std::mem::size_of::<ffi::Rect>() as u32,
        );
        if dwm_ok != 0 || r.right <= r.left || r.bottom <= r.top {
            ffi::GetWindowRect(hwnd, &mut r);
        }
        // A maximized window can also reach every edge (auto-hidden taskbar, or a
        // monitor without a taskbar): that is not fullscreen, keep the notch.
        let maximized = ffi::IsZoomed(hwnd) != 0;
        let fullscreen = !maximized
            && r.left <= m.left
            && r.top <= m.top
            && r.right >= m.right
            && r.bottom >= m.bottom;
        Some(Foreground {
            hwnd: hwnd as isize,
            covers: fullscreen,
            maximized,
            pid,
            monitor: (m.left, m.top, m.right, m.bottom),
        })
    }
}

#[cfg(not(windows))]
pub fn foreground() -> Option<Foreground> {
    None
}

/// Monitor rectangle containing a screen point.
#[cfg(windows)]
pub fn monitor_at(x: i32, y: i32) -> Option<ScreenRect> {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    unsafe {
        let mon = ffi::MonitorFromPoint(ffi::Point { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = ffi::MonitorInfo {
            cb_size: std::mem::size_of::<ffi::MonitorInfo>() as u32,
            ..Default::default()
        };
        if mon.is_null() || ffi::GetMonitorInfoW(mon, &mut info) == 0 {
            return None;
        }
        let m = info.monitor;
        Some((m.left, m.top, m.right, m.bottom))
    }
}

#[cfg(not(windows))]
pub fn monitor_at(_x: i32, _y: i32) -> Option<ScreenRect> {
    None
}

/// Reads one `GetExtendedTcpTable` (TCP_TABLE_OWNER_PID_CONNECTIONS) as u32 words.
#[cfg(windows)]
fn tcp_table(af: u32) -> Vec<u32> {
    const TCP_TABLE_OWNER_PID_CONNECTIONS: i32 = 4;
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    let mut size: u32 = 0;
    let first = unsafe {
        ffi::GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            af,
            TCP_TABLE_OWNER_PID_CONNECTIONS,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER && first != 0 {
        return Vec::new();
    }
    for _ in 0..3 {
        let words = (size as usize + 3) / 4 + 16;
        let mut buf: Vec<u32> = vec![0; words];
        let mut cap = (words * 4) as u32;
        let rc = unsafe {
            ffi::GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                &mut cap,
                0,
                af,
                TCP_TABLE_OWNER_PID_CONNECTIONS,
                0,
            )
        };
        if rc == 0 {
            return buf;
        }
        if rc != ERROR_INSUFFICIENT_BUFFER {
            return Vec::new();
        }
        size = cap;
    }
    Vec::new()
}

/// PIDs that own an ESTABLISHED TCP connection (IPv4 + IPv6). No admin rights needed.
#[cfg(windows)]
pub fn established_pids() -> std::collections::HashSet<u32> {
    const AF_INET: u32 = 2;
    const AF_INET6: u32 = 23;
    const MIB_TCP_STATE_ESTAB: u32 = 5;
    let mut out = std::collections::HashSet::new();

    // MIB_TCPROW_OWNER_PID = 6 u32: state, local addr, local port, remote addr, remote port, pid
    let v4 = tcp_table(AF_INET);
    if let Some(&n) = v4.first() {
        for i in 0..n as usize {
            let base = 1 + i * 6;
            if base + 5 >= v4.len() {
                break;
            }
            if v4[base] == MIB_TCP_STATE_ESTAB {
                out.insert(v4[base + 5]);
            }
        }
    }
    // MIB_TCP6ROW_OWNER_PID = 14 u32: local addr[4], scope, port, remote addr[4], scope, port, state, pid
    let v6 = tcp_table(AF_INET6);
    if let Some(&n) = v6.first() {
        for i in 0..n as usize {
            let base = 1 + i * 14;
            if base + 13 >= v6.len() {
                break;
            }
            if v6[base + 12] == MIB_TCP_STATE_ESTAB {
                out.insert(v6[base + 13]);
            }
        }
    }
    out
}

#[cfg(not(windows))]
pub fn established_pids() -> std::collections::HashSet<u32> {
    std::collections::HashSet::new()
}

/// Executable name without `.exe` (e.g. `chrome`, `Code`).
#[cfg(windows)]
pub fn process_name(pid: u32) -> Option<String> {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let handle = unsafe { ffi::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = unsafe { ffi::QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    unsafe {
        ffi::CloseHandle(handle);
    }
    if ok == 0 || size == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..(size as usize).min(buf.len())]);
    let file = path.rsplit(['\\', '/']).next()?.to_string();
    let name = if file.to_lowercase().ends_with(".exe") {
        file[..file.len() - 4].to_string()
    } else {
        file
    };
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(not(windows))]
pub fn process_name(_pid: u32) -> Option<String> {
    None
}

// ------------------------------------------------------- credential manager

#[cfg(windows)]
const CRED_TYPE_GENERIC: u32 = 1;
#[cfg(windows)]
const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

/// Stores a secret in Windows Credential Manager (generic credential).
#[cfg(windows)]
pub fn cred_write(target: &str, secret: &str) -> Result<(), String> {
    let mut target_w = wide(target);
    let mut user_w = wide("vizels");
    let mut blob = secret.as_bytes().to_vec();
    if blob.len() > 2560 {
        return Err("secret_too_large".into());
    }
    let cred = ffi::CredentialW {
        flags: 0,
        kind: CRED_TYPE_GENERIC,
        target_name: target_w.as_mut_ptr(),
        comment: std::ptr::null_mut(),
        last_written: ffi::FileTime::default(),
        credential_blob_size: blob.len() as u32,
        credential_blob: blob.as_mut_ptr(),
        persist: CRED_PERSIST_LOCAL_MACHINE,
        attribute_count: 0,
        attributes: std::ptr::null_mut(),
        target_alias: std::ptr::null_mut(),
        user_name: user_w.as_mut_ptr(),
    };
    let ok = unsafe { ffi::CredWriteW(&cred, 0) };
    if ok == 0 {
        Err("credential_write_failed".into())
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn cred_read(target: &str) -> Option<String> {
    let target_w = wide(target);
    let mut p: *mut ffi::CredentialW = std::ptr::null_mut();
    let ok = unsafe { ffi::CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) };
    if ok == 0 || p.is_null() {
        return None;
    }
    let secret = unsafe {
        let c = &*p;
        if c.credential_blob.is_null() || c.credential_blob_size == 0 {
            String::new()
        } else {
            let bytes =
                std::slice::from_raw_parts(c.credential_blob, c.credential_blob_size as usize);
            String::from_utf8_lossy(bytes).into_owned()
        }
    };
    unsafe {
        ffi::CredFree(p as *mut std::ffi::c_void);
    }
    if secret.is_empty() {
        None
    } else {
        Some(secret)
    }
}

#[cfg(windows)]
pub fn cred_delete(target: &str) {
    let target_w = wide(target);
    unsafe {
        ffi::CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0);
    }
}

// Non-Windows fallback (development only): keeps secrets in memory.
#[cfg(not(windows))]
static MEMORY_STORE: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

#[cfg(not(windows))]
pub fn cred_write(target: &str, secret: &str) -> Result<(), String> {
    let mut store = MEMORY_STORE.lock().map_err(|e| e.to_string())?;
    store.retain(|(t, _)| t != target);
    store.push((target.to_string(), secret.to_string()));
    Ok(())
}

#[cfg(not(windows))]
pub fn cred_read(target: &str) -> Option<String> {
    let store = MEMORY_STORE.lock().ok()?;
    store
        .iter()
        .find(|(t, _)| t == target)
        .map(|(_, s)| s.clone())
}

#[cfg(not(windows))]
pub fn cred_delete(target: &str) {
    if let Ok(mut store) = MEMORY_STORE.lock() {
        store.retain(|(t, _)| t != target);
    }
}

// ------------------------------------------------------- NTFS file identity

/// Volume serial + 64-bit file index: stays the same when a file is moved or
/// renamed on the same volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIdentity {
    pub volume_serial: u32,
    pub file_index: u64,
}

#[cfg(windows)]
const INVALID_HANDLE: isize = -1;

#[cfg(windows)]
fn open_for_query(path: &str) -> Option<*mut std::ffi::c_void> {
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let w = wide(path);
    let h = unsafe {
        ffi::CreateFileW(
            w.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_ALL,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if h.is_null() || h as isize == INVALID_HANDLE {
        None
    } else {
        Some(h)
    }
}

/// File ID of an existing file or folder.
#[cfg(windows)]
pub fn file_identity(path: &str) -> Option<FileIdentity> {
    let h = open_for_query(path)?;
    let mut info = ffi::ByHandleFileInformation::default();
    let ok = unsafe { ffi::GetFileInformationByHandle(h, &mut info) };
    unsafe {
        ffi::CloseHandle(h);
    }
    if ok == 0 {
        return None;
    }
    Some(FileIdentity {
        volume_serial: info.volume_serial_number,
        file_index: (u64::from(info.file_index_high) << 32) | u64::from(info.file_index_low),
    })
}

#[cfg(not(windows))]
pub fn file_identity(_path: &str) -> Option<FileIdentity> {
    None
}

/// Finds the current path of a file by its ID. `old_path` gives the volume
/// (`C:\…`); the volume serial must still match.
#[cfg(windows)]
pub fn path_by_identity(old_path: &str, id: FileIdentity) -> Option<String> {
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let mut chars = old_path.chars();
    let (drive, colon) = (chars.next()?, chars.next()?);
    if !drive.is_ascii_alphabetic() || colon != ':' {
        return None;
    }
    let root = format!("{drive}:\\");
    let root_w = wide(&root);
    let mut serial = 0u32;
    let ok = unsafe {
        ffi::GetVolumeInformationW(
            root_w.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 || serial != id.volume_serial {
        return None;
    }
    let volume = open_for_query(&root)?;
    let desc = ffi::FileIdDescriptor {
        size: std::mem::size_of::<ffi::FileIdDescriptor>() as u32,
        kind: 0, // FileIdType
        id: [id.file_index, 0],
    };
    let h = unsafe {
        ffi::OpenFileById(
            volume,
            &desc,
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_ALL,
            std::ptr::null_mut(),
            FILE_FLAG_BACKUP_SEMANTICS,
        )
    };
    unsafe {
        ffi::CloseHandle(volume);
    }
    if h.is_null() || h as isize == INVALID_HANDLE {
        return None;
    }
    let mut buf = vec![0u16; 1024];
    let n = unsafe { ffi::GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, 0) };
    unsafe {
        ffi::CloseHandle(h);
    }
    if n == 0 || n as usize >= buf.len() {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..n as usize]);
    let path = path
        .strip_prefix("\\\\?\\UNC\\")
        .map(|p| format!("\\\\{p}"))
        .or_else(|| path.strip_prefix("\\\\?\\").map(|p| p.to_string()))
        .unwrap_or(path);
    Some(path)
}

#[cfg(not(windows))]
pub fn path_by_identity(_old_path: &str, _id: FileIdentity) -> Option<String> {
    None
}

/// Visible top-level desktop windows as `(exe_name, window_title)` — matches what
/// Task Manager groups under "Apps" (excludes Vizels and Windows shell surfaces).
#[cfg(windows)]
pub fn visible_window_apps() -> Vec<(String, String)> {
    use std::ffi::c_void;

    struct Ctx {
        self_pid: u32,
        out: Vec<(String, String)>,
    }

    unsafe extern "system" fn cb(hwnd: *mut c_void, lparam: isize) -> i32 {
        let ctx = &mut *(lparam as *mut Ctx);
        if ffi::IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let tlen = ffi::GetWindowTextLengthW(hwnd);
        if tlen <= 0 {
            return 1;
        }
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == ctx.self_pid {
            return 1;
        }
        let mut class = [0u16; 64];
        let cn = ffi::GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..cn.max(0) as usize]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "EdgeUiInputTopWndClass"
                | "PopupHost"
        ) {
            return 1;
        }
        let mut title_buf = vec![0u16; (tlen as usize + 1).min(256)];
        let n = ffi::GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = String::from_utf16_lossy(&title_buf[..n.max(0) as usize])
            .trim()
            .to_string();
        if title.is_empty() {
            return 1;
        }
        if let Some(exe) = process_name(pid) {
            ctx.out.push((exe, title));
        }
        1
    }

    let mut ctx = Ctx {
        self_pid: unsafe { ffi::GetCurrentProcessId() },
        out: Vec::new(),
    };
    unsafe {
        ffi::EnumWindows(cb, (&mut ctx as *mut Ctx) as isize);
    }
    ctx.out
}

#[cfg(not(windows))]
pub fn visible_window_apps() -> Vec<(String, String)> {
    Vec::new()
}

/// Distinct running process executable names (without `.exe`), matching Task Manager.
#[cfg(windows)]
pub fn running_process_names() -> Vec<String> {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    let snap = unsafe { ffi::CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == INVALID_HANDLE {
        return Vec::new();
    }
    let mut entry = ffi::ProcessEntry32W {
        size: std::mem::size_of::<ffi::ProcessEntry32W>() as u32,
        cnt_usage: 0,
        process_id: 0,
        default_heap_id: 0,
        module_id: 0,
        cnt_threads: 0,
        parent_process_id: 0,
        pri_class_base: 0,
        flags: 0,
        exe_file: [0u16; 260],
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut ok = unsafe { ffi::Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let len = entry
            .exe_file
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.exe_file.len());
        let file = String::from_utf16_lossy(&entry.exe_file[..len]);
        let name = if file.to_ascii_lowercase().ends_with(".exe") {
            file[..file.len() - 4].to_string()
        } else {
            file
        };
        if !name.is_empty() && seen.insert(name.to_ascii_lowercase()) {
            out.push(name);
        }
        ok = unsafe { ffi::Process32NextW(snap, &mut entry) };
    }
    unsafe {
        ffi::CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn running_process_names() -> Vec<String> {
    Vec::new()
}

/// Brings the first visible window whose exe or title matches `matcher` to the foreground.
#[cfg(windows)]
pub fn focus_window<F: Fn(&str, &str) -> bool>(matcher: F) -> bool {
    use std::ffi::c_void;
    const SW_RESTORE: i32 = 9;

    struct Ctx<'a, F> {
        self_pid: u32,
        matcher: &'a F,
        found: *mut c_void,
    }

    unsafe extern "system" fn cb<F: Fn(&str, &str) -> bool>(
        hwnd: *mut c_void,
        lparam: isize,
    ) -> i32 {
        let ctx = &mut *(lparam as *mut Ctx<'_, F>);
        if ffi::IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == ctx.self_pid {
            return 1;
        }
        let tlen = ffi::GetWindowTextLengthW(hwnd);
        if tlen <= 0 {
            return 1;
        }
        let mut title_buf = vec![0u16; (tlen as usize + 1).min(256)];
        let n = ffi::GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = String::from_utf16_lossy(&title_buf[..n.max(0) as usize]);
        let exe = process_name(pid).unwrap_or_default();
        if (ctx.matcher)(&exe, &title) {
            ctx.found = hwnd;
            return 0;
        }
        1
    }

    let mut ctx = Ctx {
        self_pid: unsafe { ffi::GetCurrentProcessId() },
        matcher: &matcher,
        found: std::ptr::null_mut(),
    };
    unsafe {
        ffi::EnumWindows(cb::<F>, (&mut ctx as *mut Ctx<'_, F>) as isize);
        if !ctx.found.is_null() {
            if ffi::IsIconic(ctx.found) != 0 {
                ffi::ShowWindow(ctx.found, SW_RESTORE);
            }
            ffi::SetForegroundWindow(ctx.found);
            true
        } else {
            false
        }
    }
}

#[cfg(not(windows))]
pub fn focus_window<F: Fn(&str, &str) -> bool>(_matcher: F) -> bool {
    false
}

/// Opens Explorer with the item selected ("Show in folder").
#[cfg(windows)]
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(_path: &str) -> Result<(), String> {
    Err("unsupported".into())
}

/// Copies UTF-8 text into the Windows clipboard (`CF_UNICODETEXT`).
#[cfg(windows)]
pub fn clipboard_set_text(text: &str) -> Result<(), String> {
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    let units = wide(text);
    let byte_len = units.len() * std::mem::size_of::<u16>();

    // Retry briefly if another app momentarily holds the clipboard lock.
    let mut opened = false;
    for _ in 0..6 {
        if unsafe { ffi::OpenClipboard(std::ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !opened {
        return Err("clipboard_busy".into());
    }

    let result = unsafe {
        if ffi::EmptyClipboard() == 0 {
            Err("clipboard_empty_failed".to_string())
        } else {
            let hmem = ffi::GlobalAlloc(GMEM_MOVEABLE, byte_len);
            if hmem.is_null() {
                Err("clipboard_alloc_failed".to_string())
            } else {
                let dst = ffi::GlobalLock(hmem) as *mut u16;
                if dst.is_null() {
                    ffi::GlobalFree(hmem);
                    Err("clipboard_lock_failed".to_string())
                } else {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len());
                    ffi::GlobalUnlock(hmem);
                    if ffi::SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                        ffi::GlobalFree(hmem);
                        Err("clipboard_set_failed".to_string())
                    } else {
                        // Clipboard owns `hmem` after a successful `SetClipboardData`.
                        Ok(())
                    }
                }
            }
        }
    };
    unsafe {
        ffi::CloseClipboard();
    }
    result
}

#[cfg(not(windows))]
pub fn clipboard_set_text(_text: &str) -> Result<(), String> {
    Err("unsupported".into())
}

/// `true` when Windows DWM has cloaked the window (typical for pre-created, hidden
/// UWP `CoreWindow`s like Windows 11 Notification Center that still report non-zero rects).
#[cfg(windows)]
pub fn is_window_cloaked(hwnd: isize) -> bool {
    const DWMWA_CLOAKED: u32 = 14;
    if hwnd == 0 {
        return false;
    }
    let mut cloaked: u32 = 0;
    let hr = unsafe {
        ffi::DwmGetWindowAttribute(
            hwnd as *mut std::ffi::c_void,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

#[cfg(windows)]
pub fn is_window_visible_hwnd(hwnd: isize) -> bool {
    if hwnd == 0 {
        return true;
    }
    unsafe { ffi::IsWindowVisible(hwnd as *mut std::ffi::c_void) != 0 }
}

#[cfg(not(windows))]
pub fn is_window_visible_hwnd(_hwnd: isize) -> bool {
    true
}

#[cfg(windows)]
pub fn is_window_iconic_hwnd(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { ffi::IsIconic(hwnd as *mut std::ffi::c_void) != 0 }
}

#[cfg(not(windows))]
pub fn is_window_iconic_hwnd(_hwnd: isize) -> bool {
    false
}

/// `true` when the window currently has `WS_EX_TOPMOST`.
#[cfg(windows)]
pub fn is_topmost_hwnd(hwnd: isize) -> bool {
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    if hwnd == 0 {
        return true;
    }
    let ex = unsafe { ffi::GetWindowLongW(hwnd as *mut std::ffi::c_void, GWL_EXSTYLE) } as u32;
    (ex & WS_EX_TOPMOST) != 0
}

#[cfg(not(windows))]
pub fn is_topmost_hwnd(_hwnd: isize) -> bool {
    true
}

/// `true` when `other_hwnd` currently sits above `our_hwnd` in the Windows Z-order.
#[cfg(windows)]
pub fn is_covered_by_hwnd(our_hwnd: isize, other_hwnd: isize) -> bool {
    const GW_HWNDPREV: u32 = 3;
    if our_hwnd == 0 || other_hwnd == 0 || our_hwnd == other_hwnd {
        return false;
    }
    let target = other_hwnd as *mut std::ffi::c_void;
    let mut cur = our_hwnd as *mut std::ffi::c_void;
    for _ in 0..64 {
        cur = unsafe { ffi::GetWindow(cur, GW_HWNDPREV) };
        if cur.is_null() {
            break;
        }
        if cur == target {
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_covered_by_hwnd(_our_hwnd: isize, _other_hwnd: isize) -> bool {
    false
}

/// Restores visibility / non-minimized state (without stealing focus) and re-asserts
/// `HWND_TOPMOST`. Returns `true` if the window had drifted off-screen and should be repositioned.
#[cfg(windows)]
pub fn ensure_topmost(hwnd: isize, restore_visible: bool) -> bool {
    const SW_SHOWNOACTIVATE: i32 = 4;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_NOSENDCHANGING: u32 = 0x0400;
    if hwnd == 0 {
        return false;
    }
    let h = hwnd as *mut std::ffi::c_void;
    let mut needs_reposition = false;
    unsafe {
        let iconic = ffi::IsIconic(h) != 0;
        let visible = ffi::IsWindowVisible(h) != 0;
        if iconic || (restore_visible && !visible) {
            ffi::ShowWindow(h, SW_SHOWNOACTIVATE);
            needs_reposition = true;
        }
        ffi::SetWindowPos(
            h,
            (-1isize) as *mut std::ffi::c_void, // HWND_TOPMOST
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
        );
        let mut r = ffi::Rect::default();
        if ffi::GetWindowRect(h, &mut r) != 0 && (r.left <= -10_000 || r.top <= -10_000) {
            needs_reposition = true;
        }
    }
    needs_reposition
}

#[cfg(not(windows))]
pub fn ensure_topmost(_hwnd: isize, _restore_visible: bool) -> bool {
    false
}

/// Sends a `Win+N` chord (Windows 11 Notification Center toggle) via `SendInput`.
#[cfg(windows)]
pub fn send_win_n() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_LWIN, VK_N,
    };
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let seq = [
        key(VK_LWIN, false),
        key(VK_N, false),
        key(VK_N, true),
        key(VK_LWIN, true),
    ];
    let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
    sent == seq.len() as u32
}

/// Sends a single `Escape` keypress (closes Windows Notification Center cleanly).
#[cfg(windows)]
pub fn send_escape() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_ESCAPE,
    };
    let seq = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_ESCAPE,
                    wScan: 0,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_ESCAPE,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];
    let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
    sent == seq.len() as u32
}

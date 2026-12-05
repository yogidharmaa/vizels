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
        pub fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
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
        pub fn GetCurrentProcessId() -> u32;
        pub fn GetCurrentProcess() -> *mut c_void;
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

/// State of the active window, ignoring the desktop, the taskbar and Vizels itself.
#[cfg(windows)]
pub fn foreground() -> Option<Foreground> {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    unsafe {
        let hwnd = ffi::GetForegroundWindow();
        if hwnd.is_null() || ffi::IsWindowVisible(hwnd) == 0 || ffi::IsIconic(hwnd) != 0 {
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
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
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
        let mut r = ffi::Rect::default();
        ffi::GetWindowRect(hwnd, &mut r);
        // A maximized window can also reach every edge (auto-hidden taskbar, or a
        // monitor without a taskbar): that is not fullscreen, keep the notch.
        let maximized = ffi::IsZoomed(hwnd) != 0;
        let fullscreen = !maximized
            && r.left <= m.left
            && r.top <= m.top
            && r.right >= m.right
            && r.bottom >= m.bottom;
        Some(Foreground {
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

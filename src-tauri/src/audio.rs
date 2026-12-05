//! Per-app volume through Windows Core Audio — the same slider as the Volume
//! Mixer (GSMTC has no volume). Only the playing app's audio sessions change;
//! the app's own in-app volume slider is independent of this one.

/// Does an audio session process (`Spotify`, `chrome`, `msedge`…) belong to
/// the media app (`Spotify` / AUMID `Spotify.exe`, `Edge` / `MSEdge`…)?
pub fn same_app(app_name: &str, app_id: &str, process: &str) -> bool {
    let p = process.to_lowercase();
    if p.is_empty() {
        return false;
    }
    let n = app_name.to_lowercase();
    let id = app_id.to_lowercase();
    let id_exe = id
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(&id)
        .trim_end_matches(".exe")
        .to_string();
    p == n
        || p == id_exe
        || (n == "edge" && p == "msedge")
        || (n == "media player" && p.contains("media.player"))
        || (n == "spotify" && p == "spotify")
}

#[cfg(windows)]
mod imp {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionEnumerator,
        IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    use crate::win;

    /// Volume controls of every audio session of the app on the default output.
    fn sessions(app_name: &str, app_id: &str) -> Vec<ISimpleAudioVolume> {
        let mut out = Vec::new();
        unsafe {
            // Harmless when COM is already initialised on this thread.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                    Ok(e) => e,
                    Err(_) => return out,
                };
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                return out;
            };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                return out;
            };
            let list: IAudioSessionEnumerator = match manager.GetSessionEnumerator() {
                Ok(l) => l,
                Err(_) => return out,
            };
            let count = list.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(control) = list.GetSession(i) else {
                    continue;
                };
                let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = control2.GetProcessId() else {
                    continue;
                };
                if pid == 0 {
                    continue;
                }
                let Some(process) = win::process_name(pid) else {
                    continue;
                };
                if !super::same_app(app_name, app_id, &process) {
                    continue;
                }
                if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                    out.push(volume);
                }
            }
        }
        out
    }

    pub fn get_volume(app_name: &str, app_id: &str) -> Option<f32> {
        let list = sessions(app_name, app_id);
        let first = list.first()?;
        unsafe { first.GetMasterVolume().ok() }
    }

    pub fn set_volume(app_name: &str, app_id: &str, level: f32) -> Result<(), String> {
        let list = sessions(app_name, app_id);
        if list.is_empty() {
            return Err("no_audio_session".into());
        }
        let level = level.clamp(0.0, 1.0);
        for v in list {
            unsafe {
                v.SetMasterVolume(level, std::ptr::null())
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use imp::{get_volume, set_volume};

#[cfg(not(windows))]
pub fn get_volume(_app_name: &str, _app_id: &str) -> Option<f32> {
    None
}

#[cfg(not(windows))]
pub fn set_volume(_app_name: &str, _app_id: &str, _level: f32) -> Result<(), String> {
    Err("unsupported".into())
}

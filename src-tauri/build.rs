//! Build script: Tauri codegen + an optional Google OAuth client baked in at
//! build time from `.env` (project root) or the environment, so users can just
//! click "Continue with Google". `.env` is git-ignored — never commit it.
//!
//! The build prints one line saying whether the built-in client is active.

use std::path::Path;

const KEYS: [&str; 2] = ["VIZELS_GOOGLE_CLIENT_ID", "VIZELS_GOOGLE_CLIENT_SECRET"];

/// Reads a text file written by Notepad / PowerShell: UTF-8 (with or without
/// BOM) or UTF-16 (PowerShell 5.1 `>` / `Out-File` default).
fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let utf16 = |le: bool| -> Option<String> {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16(&units).ok()
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return utf16(true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return utf16(false);
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(text.trim_start_matches('\u{feff}').to_string())
}

fn main() {
    let mut found = [false; 2];
    for file in ["../.env", ".env"] {
        // Also when missing: creating `.env` later re-runs this script.
        println!("cargo:rerun-if-changed={file}");
        let path = Path::new(file);
        if !path.is_file() {
            continue;
        }
        let Some(text) = read_text(path) else {
            println!("cargo:warning=Google: {file} tidak bisa dibaca (simpan sebagai UTF-8).");
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().trim_start_matches('\u{feff}');
            let value = value.trim().trim_matches('"').trim_matches('\'').trim();
            if let Some(i) = KEYS.iter().position(|k| *k == key) {
                if !value.is_empty() {
                    println!("cargo:rustc-env={key}={value}");
                    found[i] = true;
                }
            }
        }
    }
    for (i, key) in KEYS.iter().enumerate() {
        println!("cargo:rerun-if-env-changed={key}");
        if std::env::var(key).map_or(false, |v| !v.trim().is_empty()) {
            found[i] = true;
        }
    }
    if found.iter().all(|f| *f) {
        println!("cargo:warning=Google: client bawaan AKTIF (tombol Google langsung bisa dipakai).");
    } else {
        println!(
            "cargo:warning=Google: client bawaan TIDAK ADA. Isi VIZELS_GOOGLE_CLIENT_ID dan \
             VIZELS_GOOGLE_CLIENT_SECRET di file .env (folder proyek), lalu build ulang."
        );
    }
    tauri_build::build()
}

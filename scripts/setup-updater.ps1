# Vizels - kunci tanda tangan pembaruan (cukup SEKALI).
#
# Membuat pasangan kunci updater Tauri:
#   - kunci RAHASIA  -> %USERPROFILE%\.tauri\vizels.key  (jangan di-commit, simpan cadangannya)
#   - kunci PUBLIK   -> ditulis ke src-tauri\tauri.conf.json (aman di repo publik)
# lalu menyalin kunci rahasia ke clipboard untuk diisi ke GitHub Secrets.
#
# Jalankan dari folder proyek:  powershell -ExecutionPolicy Bypass -File scripts\setup-updater.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$keyDir = Join-Path $HOME '.tauri'
$key = Join-Path $keyDir 'vizels.key'
$conf = Join-Path $root 'src-tauri\tauri.conf.json'

if (Test-Path $key) {
    Write-Host "Kunci sudah ada: $key (tidak dibuat ulang)." -ForegroundColor Yellow
} else {
    New-Item -ItemType Directory -Force -Path $keyDir | Out-Null
    Write-Host ''
    Write-Host 'Membuat kunci. Kamu akan diminta PASSWORD dua kali.' -ForegroundColor Cyan
    Write-Host 'Pakai password yang kuat dan catat: nanti diisi ke GitHub sebagai TAURI_SIGNING_PRIVATE_KEY_PASSWORD.'
    Write-Host ''
    Push-Location $root
    try {
        npm run tauri signer generate -- -w $key
        if ($LASTEXITCODE -ne 0) { throw 'Gagal membuat kunci (lihat pesan di atas).' }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path "$key.pub")) { throw "Kunci publik tidak ditemukan: $key.pub" }
$pub = (Get-Content "$key.pub" -Raw).Trim()

$text = [IO.File]::ReadAllText($conf)
$updated = [regex]::Replace($text, '"pubkey":\s*"[^"]*"', ('"pubkey": "' + $pub + '"'))
if ($updated -eq $text -and $text -notmatch [regex]::Escape($pub)) {
    throw 'Baris "pubkey" tidak ditemukan di tauri.conf.json.'
}
[IO.File]::WriteAllText($conf, $updated, (New-Object Text.UTF8Encoding $false))
Write-Host 'Kunci publik ditulis ke src-tauri\tauri.conf.json.' -ForegroundColor Green

(Get-Content $key -Raw).Trim() | Set-Clipboard
Write-Host ''
Write-Host 'Kunci RAHASIA sudah disalin ke clipboard. Langkah berikutnya:' -ForegroundColor Cyan
Write-Host '  1. Buka https://github.com/yogidharmaa/vizels/settings/secrets/actions'
Write-Host '  2. New repository secret: TAURI_SIGNING_PRIVATE_KEY  -> tempel (Ctrl+V)'
Write-Host '  3. New repository secret: TAURI_SIGNING_PRIVATE_KEY_PASSWORD  -> password tadi'
Write-Host '  4. (Opsional, login Google bawaan) VIZELS_GOOGLE_CLIENT_ID dan VIZELS_GOOGLE_CLIENT_SECRET -> isi dari file .env'
Write-Host '  5. Commit src-tauri\tauri.conf.json (berisi kunci publik) lalu push.'
Write-Host ''
Write-Host "PENTING: cadangkan $key dan password-nya. Kalau hilang, Vizels yang sudah terpasang tidak bisa menerima pembaruan lagi." -ForegroundColor Yellow

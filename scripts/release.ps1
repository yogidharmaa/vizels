# Vizels - rilis versi baru lewat GitHub (installer + pembaruan otomatis).
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 1.0.6
#
# Menaikkan versi di package.json, package-lock.json, src-tauri\Cargo.toml dan
# src-tauri\tauri.conf.json, lalu commit, membuat tag v<versi>, dan push.
# GitHub Actions ("Rilis Vizels") kemudian membangun installer; Vizels yang
# terpasang akan menawarkan pembaruan sekitar 15 menit kemudian.

param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
$Version = $Version.TrimStart('v')
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Versi harus seperti 1.0.6 (dapat: $Version)" }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$conf = Join-Path $root 'src-tauri\tauri.conf.json'
$cargo = Join-Path $root 'src-tauri\Cargo.toml'
$utf8 = New-Object Text.UTF8Encoding $false

$confText = [IO.File]::ReadAllText($conf)
if ($confText -match '"pubkey":\s*""') {
    throw 'pubkey di tauri.conf.json kosong. Jalankan scripts\setup-updater.ps1 dulu.'
}
if (git tag --list "v$Version") { throw "Tag v$Version sudah ada." }

# Versi di keempat file.
npm version $Version --no-git-tag-version --allow-same-version | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'npm version gagal.' }
$confText = ([regex]'"version":\s*"[^"]*"').Replace($confText, ('"version": "' + $Version + '"'), 1)
[IO.File]::WriteAllText($conf, $confText, $utf8)
$cargoText = [IO.File]::ReadAllText($cargo)
$cargoText = ([regex]'(?m)^version = "[^"]*"').Replace($cargoText, ('version = "' + $Version + '"'), 1)
[IO.File]::WriteAllText($cargo, $cargoText, $utf8)
Write-Host "Versi dinaikkan ke $Version." -ForegroundColor Green

git add -A
git commit -m "Vizels $Version"
if ($LASTEXITCODE -ne 0) { throw 'git commit gagal.' }
git push
if ($LASTEXITCODE -ne 0) { throw 'git push gagal.' }
git tag "v$Version"
git push origin "v$Version"
if ($LASTEXITCODE -ne 0) { throw 'push tag gagal.' }

Write-Host ''
Write-Host "Rilis v$Version dikirim. Pantau: https://github.com/yogidharmaa/vizels/actions" -ForegroundColor Cyan
Write-Host 'Setelah centang hijau, Vizels yang terpasang akan menawarkan "Pasang".'

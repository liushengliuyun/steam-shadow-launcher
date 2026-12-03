# Build the portable release and stage everything a first run needs.
#
# Output in dist-portable\:
#   SteamShadowLauncher-v<ver>-x64-portable.exe   the launcher
#   Sandboxie-Plus-x64-*.exe                      bundled installer (optional but
#                                                 strongly recommended: without it
#                                                 first run must reach GitHub)
#   SHA256SUMS.txt
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\make-portable.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\make-portable.ps1 -SandboxieInstaller D:\path\Sandboxie-Plus-x64-v1.19.1.exe
#
# If -SandboxieInstaller is omitted the script looks in .\vendor\ and then
# %USERPROFILE%\Downloads, and finally falls back to downloading the current
# release from GitHub (with the same mirrors the app uses).

[CmdletBinding()]
param(
    [string]$SandboxieInstaller,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$outDir = Join-Path $root 'dist-portable'
$exeName = "SteamShadowLauncher-v$version-x64-portable.exe"
$exePath = Join-Path $outDir $exeName

# --- 1. build ---------------------------------------------------------------
if (-not $SkipBuild) {
    Write-Host "Building release..." -ForegroundColor Cyan
    npm run tauri build -- --no-bundle
}
$built = Join-Path $root 'src-tauri\target\release\steam-shadow-launcher.exe'
if (-not (Test-Path $built)) { throw "build output missing: $built" }

New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Copy-Item $built $exePath -Force
Write-Host "launcher -> $exePath" -ForegroundColor Green

# --- 2. Sandboxie installer -------------------------------------------------
function Resolve-SandboxieInstaller {
    if ($SandboxieInstaller) {
        if (-not (Test-Path $SandboxieInstaller)) { throw "not found: $SandboxieInstaller" }
        return (Resolve-Path $SandboxieInstaller).Path
    }
    foreach ($dir in @((Join-Path $root 'vendor'), $env:USERPROFILE + '\Downloads')) {
        if (-not (Test-Path $dir)) { continue }
        $hit = Get-ChildItem $dir -Filter 'Sandboxie-Plus-x64*.exe' -File -ErrorAction SilentlyContinue |
               Sort-Object Name -Descending | Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    Write-Host "No local Sandboxie installer found; querying GitHub..." -ForegroundColor Yellow
    $api = 'https://api.github.com/repos/sandboxie-plus/Sandboxie/releases/latest'
    $rel = Invoke-RestMethod -Uri $api -Headers @{ 'User-Agent' = 'steam-shadow-launcher-build' }
    $asset = $rel.assets | Where-Object { $_.name -like 'Sandboxie-Plus-x64*.exe' } | Select-Object -First 1
    if (-not $asset) { throw 'no Sandboxie-Plus-x64 asset in the latest release' }
    New-Item -ItemType Directory -Force -Path (Join-Path $root 'vendor') | Out-Null
    $dst = Join-Path (Join-Path $root 'vendor') $asset.name
    Write-Host "downloading $($asset.name) ($([math]::Round($asset.size/1MB,1)) MB)..."
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $dst -UseBasicParsing
    return $dst
}

try {
    $sb = Resolve-SandboxieInstaller
    $sbName = Split-Path -Leaf $sb
    Copy-Item $sb (Join-Path $outDir $sbName) -Force
    Write-Host "sandboxie -> $(Join-Path $outDir $sbName)" -ForegroundColor Green
} catch {
    Write-Warning "Sandboxie installer not bundled: $_"
    Write-Warning "First run will then need network access to github.com (mirrors are tried)."
}

# --- 3. quick start note ----------------------------------------------------
# Copy the Chinese quick-start next to the binaries so the drop-in folder is
# self-explanatory for someone who has never seen the project.
$quick = Join-Path $root 'docs\QUICKSTART-zh.md'
if (Test-Path $quick) {
    Copy-Item $quick (Join-Path $outDir 'README-从零开始.md') -Force
}

# --- 4. checksums -----------------------------------------------------------
# Use .NET directly: `Get-FileHash` is missing from some constrained hosts, and
# `certutil -hashfile` prints a localized banner we would have to filter.
function Get-Sha256($path) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead($path)
        try {
            ($sha.ComputeHash($stream) | ForEach-Object { $_.ToString('x2') }) -join ''
        } finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
}

$sums = Get-ChildItem $outDir -Filter *.exe | ForEach-Object {
    "$(Get-Sha256 $_.FullName)  $($_.Name)"
}
$sums | Set-Content (Join-Path $outDir 'SHA256SUMS.txt') -Encoding ASCII
Write-Host ''
Write-Host "Done. Contents of $outDir :" -ForegroundColor Cyan
Get-ChildItem $outDir | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize

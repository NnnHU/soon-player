# Build a portable Windows zip.
# Put mpv-2.dll (from an official mpv Windows build) next to this script or
# set LIBMPV_DLL to its path before running.
param(
    [string]$LibmpvDll = $env:LIBMPV_DLL
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Set-Location $Root

cargo build --release
$Dist = Join-Path $Root "dist\windows"
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
Copy-Item "target\release\soon-player.exe" (Join-Path $Dist "soon-player.exe") -Force
if (Test-Path "assets\icons\soon-player.ico") {
    Copy-Item "assets\icons\soon-player.ico" (Join-Path $Dist "soon-player.ico") -Force
}

if (-not $LibmpvDll) {
    foreach ($Name in @("libmpv-2.dll", "mpv-2.dll")) {
        $Candidate = Join-Path $PSScriptRoot $Name
        if (Test-Path $Candidate) {
            $LibmpvDll = $Candidate
            break
        }
    }
}
if ($LibmpvDll -and (Test-Path $LibmpvDll)) {
    Copy-Item $LibmpvDll (Join-Path $Dist (Split-Path $LibmpvDll -Leaf)) -Force
} else {
    Write-Host "提示：未找到 libmpv-2.dll / mpv-2.dll，请从官方 mpv Windows 构建复制到 dist\windows。"
}

$Zip = Join-Path $Root "dist\soon-player-windows.zip"
if (Test-Path $Zip) { Remove-Item $Zip -Force }
Compress-Archive -Path (Join-Path $Dist "*") -DestinationPath $Zip
Write-Host "已生成 $Zip"

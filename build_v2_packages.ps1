param(
    [ValidateSet("Light", "Installer", "Offline", "All")]
    [string]$Mode = "Light",

    [string]$FixedRuntimePath = "",
    [switch]$SkipCargoBuild
)

$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $scriptDir

$appVersion = ((Get-Content -Raw -Path (Join-Path $scriptDir "package.json") -Encoding UTF8) | ConvertFrom-Json).version
if ([string]::IsNullOrWhiteSpace($appVersion)) {
    $appVersion = "2.2.1"
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  PortableHub v$appVersion Packaging Script (Mode: $Mode)" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Build frontend if needed
if (-not $SkipCargoBuild) {
    Write-Host "`n[1/3] Building frontend assets (Vite + Vue 3)..." -ForegroundColor Yellow
    pnpm run build
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Frontend build failed!"
        exit 1
    }
}

$releaseDir = Join-Path $scriptDir "release"
if (-not (Test-Path $releaseDir)) {
    New-Item -ItemType Directory -Path $releaseDir | Out-Null
}

$tauriConfPath = Join-Path $scriptDir "src-tauri\tauri.conf.json"
$originalConfContent = Get-Content -Raw -Path $tauriConfPath -Encoding UTF8

function Get-ReleaseExePath {
    $candidates = @(
        (Join-Path $scriptDir "src-tauri\target\release\portablehub-v2.exe"),
        (Join-Path $scriptDir "src-tauri\target\release\PortableHub.exe")
    )
    foreach ($cand in $candidates) {
        if (Test-Path $cand) { return $cand }
    }
    return $null
}

function Update-PortableDirectory {
    param(
        [string]$BinSource,
        [string]$TargetDir,
        [string]$RuntimeDir = ""
    )

    if (-not (Test-Path $TargetDir)) {
        New-Item -ItemType Directory -Path $TargetDir | Out-Null
    }

    # IMPORTANT: Always preserve existing data/ directory (PortableHub.db, icons/, settings.json)
    $dataDir = Join-Path $TargetDir "data"
    if (-not (Test-Path $dataDir)) {
        New-Item -ItemType Directory -Path $dataDir | Out-Null
    }

    $destExe = Join-Path $TargetDir "PortableHub.exe"
    try {
        Copy-Item -Path $BinSource -Destination $destExe -Force
    }
    catch {
        $stagedExe = Join-Path $TargetDir "PortableHub.new.exe"
        Copy-Item -Path $BinSource -Destination $stagedExe -Force
        Write-Warning "PortableHub.exe is currently running/locked; staged updated binary to $stagedExe without touching data/."
    }

    if ($RuntimeDir -and (Test-Path $RuntimeDir)) {
        $destRuntime = Join-Path $TargetDir "WebView2"
        if (Test-Path $destRuntime) {
            Remove-Item -Recurse -Force $destRuntime
        }
        Write-Host "Copying WebView2 Fixed Runtime..." -ForegroundColor Gray
        Copy-Item -Recurse -Path $RuntimeDir -Destination $destRuntime
    }
}

function New-CleanPortableZip {
    param(
        [string]$BinSource,
        [string]$ZipPath,
        [string]$StageName,
        [string]$RuntimeDir = ""
    )

    $stageDir = Join-Path $releaseDir $StageName
    if (Test-Path $stageDir) {
        Remove-Item -Recurse -Force $stageDir
    }
    New-Item -ItemType Directory -Path $stageDir | Out-Null

    Copy-Item -Path $BinSource -Destination (Join-Path $stageDir "PortableHub.exe") -Force

    if ($RuntimeDir -and (Test-Path $RuntimeDir)) {
        Copy-Item -Recurse -Path $RuntimeDir -Destination (Join-Path $stageDir "WebView2")
    }

    if (Test-Path $ZipPath) {
        Remove-Item -Force $ZipPath
    }
    Compress-Archive -Path "$stageDir\*" -DestinationPath $ZipPath -CompressionLevel Optimal
    Remove-Item -Recurse -Force $stageDir
}

function Build-LightVersion {
    param([switch]$ReuseBinary)

    Write-Host "`n----------------------------------------------------------" -ForegroundColor Green
    Write-Host "  Building: Light Version (No embedded WebView2)" -ForegroundColor Green
    Write-Host "----------------------------------------------------------" -ForegroundColor Green

    if (-not $SkipCargoBuild -and -not $ReuseBinary) {
        Write-Host "Building Tauri release binary..." -ForegroundColor Gray
        pnpm tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) {
            throw "Tauri release build failed!"
        }
    }

    $binSource = Get-ReleaseExePath
    if ($binSource) {
        $targetDir = Join-Path $releaseDir "PortableHub-v2-Light"
        Update-PortableDirectory -BinSource $binSource -TargetDir $targetDir

        $zipPath = Join-Path $releaseDir "PortableHub-v2-Portable-Light.zip"
        New-CleanPortableZip -BinSource $binSource -ZipPath $zipPath -StageName "_stage_light"

        $sizeMB = (Get-Item $zipPath).Length / 1MB
        Write-Host ">> [SUCCESS] Light Portable Package: $zipPath ($([math]::Round($sizeMB, 2)) MB)" -ForegroundColor Green
    } else {
        Write-Error "Release executable not found in src-tauri/target/release!"
    }
}

function Build-InstallerVersion {
    Write-Host "`n----------------------------------------------------------" -ForegroundColor Yellow
    Write-Host "  Building: Windows NSIS Installer (Setup-x64.exe)" -ForegroundColor Yellow
    Write-Host "----------------------------------------------------------" -ForegroundColor Yellow

    if (-not $SkipCargoBuild) {
        Write-Host "Building Tauri NSIS installer..." -ForegroundColor Gray
        pnpm tauri build --bundles nsis
        if ($LASTEXITCODE -ne 0) {
            throw "Tauri NSIS installer build failed!"
        }
    }

    $nsisDir = Join-Path $scriptDir "src-tauri\target\release\bundle\nsis"
    $setupExe = Get-ChildItem -Path $nsisDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1

    if ($setupExe) {
        $destInstaller = Join-Path $releaseDir "PortableHub-v$appVersion-Setup-x64.exe"
        Copy-Item -Path $setupExe.FullName -Destination $destInstaller -Force
        $sizeMB = (Get-Item $destInstaller).Length / 1MB
        Write-Host ">> [SUCCESS] Windows Installer: $destInstaller ($([math]::Round($sizeMB, 2)) MB)" -ForegroundColor Green
    } else {
        throw "NSIS installer (*-setup.exe) not found in $nsisDir!"
    }
}

function Build-OfflineVersion {
    Write-Host "`n----------------------------------------------------------" -ForegroundColor Magenta
    Write-Host "  Building: Offline Version (Embedded WebView2 Runtime)" -ForegroundColor Magenta
    Write-Host "----------------------------------------------------------" -ForegroundColor Magenta

    $runtimeDir = $FixedRuntimePath
    if ([string]::IsNullOrWhiteSpace($runtimeDir)) {
        $localRuntime = Join-Path $scriptDir "webview2-fixed-runtime"
        if (Test-Path $localRuntime) {
            $runtimeDir = $localRuntime
        }
    }

    if ([string]::IsNullOrWhiteSpace($runtimeDir) -or -not (Test-Path $runtimeDir)) {
        Write-Warning "WebView2 Fixed Runtime directory not found at $runtimeDir."
        Write-Host "To bundle WebView2 offline, download Microsoft.WebView2.FixedVersionRuntime and place it into:" -ForegroundColor Yellow
        Write-Host "  $scriptDir\webview2-fixed-runtime" -ForegroundColor Yellow
        Write-Host "or provide -FixedRuntimePath <Path>" -ForegroundColor Yellow
        Write-Host "Packaging offline portable structure without embedded runtime folder for now..." -ForegroundColor Yellow
    }

    if (-not $SkipCargoBuild) {
        Write-Host "Building Tauri release binary..." -ForegroundColor Gray
        pnpm tauri build --no-bundle
    }

    $binSource = Get-ReleaseExePath
    if ($binSource) {
        $targetDir = Join-Path $releaseDir "PortableHub-v2-Offline"
        Update-PortableDirectory -BinSource $binSource -TargetDir $targetDir -RuntimeDir $runtimeDir

        $zipPath = Join-Path $releaseDir "PortableHub-v2-Portable-Offline.zip"
        New-CleanPortableZip -BinSource $binSource -ZipPath $zipPath -StageName "_stage_offline" -RuntimeDir $runtimeDir

        $sizeMB = (Get-Item $zipPath).Length / 1MB
        Write-Host ">> [SUCCESS] Offline Portable Package: $zipPath ($([math]::Round($sizeMB, 2)) MB)" -ForegroundColor Green
    } else {
        Write-Error "Release executable not found in src-tauri/target/release!"
    }
}

try {
    if ($Mode -eq "All") {
        Build-InstallerVersion
        Build-LightVersion -ReuseBinary
    } elseif ($Mode -eq "Installer") {
        Build-InstallerVersion
    } elseif ($Mode -eq "Light") {
        Build-LightVersion
    } elseif ($Mode -eq "Offline") {
        Build-OfflineVersion
    }
}
finally {
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($tauriConfPath, $originalConfContent, $utf8NoBom)
    Write-Host "`nTauri configuration verified." -ForegroundColor Gray
}

Write-Host "`n==========================================================" -ForegroundColor Cyan
Write-Host "  Build completed successfully! Output: $releaseDir" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

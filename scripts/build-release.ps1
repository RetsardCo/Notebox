[CmdletBinding()]
param(
    [switch]$SkipTests,
    [string]$TargetDir = (Join-Path $env:TEMP "notebox-phase4-release-target"),
    [string]$OutputDir = "",
    [switch]$NoCleanTarget
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    # 1. Read & verify synchronized version across package.json, Cargo.toml, tauri.conf.json
    $pkg = Get-Content (Join-Path $RepoRoot "package.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    $tauriConf = Get-Content (Join-Path $RepoRoot "src-tauri\tauri.conf.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    $cargoToml = Get-Content (Join-Path $RepoRoot "src-tauri\Cargo.toml") -Raw -Encoding UTF8
    $cargoVersionMatch = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $cargoVersionMatch.Success) {
        throw "Could not parse version from src-tauri/Cargo.toml"
    }
    $pkgVer = [string]$pkg.version
    $tauriVer = [string]$tauriConf.version
    $cargoVer = [string]$cargoVersionMatch.Groups[1].Value
    if ($pkgVer -ne $tauriVer -or $pkgVer -ne $cargoVer) {
        throw "Version mismatch: package.json=$pkgVer, tauri.conf.json=$tauriVer, Cargo.toml=$cargoVer"
    }
    $Version = $pkgVer
    if ([string]::IsNullOrWhiteSpace($OutputDir)) {
        $OutputDir = Join-Path $RepoRoot "dist\release\$Version"
    }

    # 2. Run verification suites unless explicitly skipped
    if (-not $SkipTests) {
        Write-Host "[build-release] Running npm run check..."
        npm run check
        if ($LASTEXITCODE -ne 0) { throw "npm run check failed ($LASTEXITCODE)" }

        Write-Host "[build-release] Running npm test..."
        npm test
        if ($LASTEXITCODE -ne 0) { throw "npm test failed ($LASTEXITCODE)" }

        Write-Host "[build-release] Running cargo test..."
        cargo test --manifest-path src-tauri/Cargo.toml --jobs 2
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed ($LASTEXITCODE)" }
    }

    # 3. Prepare clean isolated CARGO_TARGET_DIR to prevent stale DLL/bundle leakage
    if ((-not $NoCleanTarget) -and (Test-Path $TargetDir)) {
        Write-Host "[build-release] Cleaning isolated target directory: $TargetDir"
        Remove-Item -Path $TargetDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $TargetDir -Force | Out-Null

    $prevTarget = $env:CARGO_TARGET_DIR
    try {
        $env:CARGO_TARGET_DIR = $TargetDir
        Write-Host "[build-release] Building Notebox $Version NSIS installer in $TargetDir..."
        npx tauri build --bundles nsis
        if ($LASTEXITCODE -ne 0) { throw "npx tauri build --bundles nsis failed ($LASTEXITCODE)" }
    }
    finally {
        $env:CARGO_TARGET_DIR = $prevTarget
    }

    # 4. Validate built release binary & absence of stray library DLLs
    $ReleaseDir = Join-Path $TargetDir "release"
    $ReleaseExe = Join-Path $ReleaseDir "notebox.exe"
    if (-not (Test-Path $ReleaseExe)) {
        throw "Expected release binary missing: $ReleaseExe"
    }
    foreach ($staleDll in @("notebox_lib.dll", "noteflow_lib.dll")) {
        $dllPath = Join-Path $ReleaseDir $staleDll
        if (Test-Path $dllPath) {
            throw "Unexpected DLL found in release output: $dllPath"
        }
    }

    $vi = (Get-Item $ReleaseExe).VersionInfo
    if ($vi.ProductName -ne "Notebox") { throw "Unexpected ProductName: '$($vi.ProductName)'" }
    if ($vi.CompanyName -ne "RetsardCo") { throw "Unexpected CompanyName: '$($vi.CompanyName)'" }
    if ($vi.FileVersion -ne $Version) { throw "Unexpected FileVersion: '$($vi.FileVersion)'" }
    if (-not [string]::IsNullOrEmpty($vi.LegalCopyright)) {
        throw "Unexpected non-empty LegalCopyright: '$($vi.LegalCopyright)'"
    }

    $SetupSrc = Join-Path $ReleaseDir "bundle\nsis\Notebox_${Version}_x64-setup.exe"
    if (-not (Test-Path $SetupSrc)) {
        throw "Expected NSIS setup missing: $SetupSrc"
    }

    # 5. Assemble deterministic release output directory
    if (Test-Path $OutputDir) {
        Remove-Item -Path $OutputDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null

    $SetupDestName = "Notebox-$Version-win-x64-setup.exe"
    $SetupDest = Join-Path $OutputDir $SetupDestName
    Copy-Item -Path $SetupSrc -Destination $SetupDest -Force

    # 6. Build self-contained Portable ZIP (exact 3 files)
    $PortableStage = Join-Path $env:TEMP ("notebox-portable-stage-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $PortableStage -Force | Out-Null
    try {
        Copy-Item -Path $ReleaseExe -Destination (Join-Path $PortableStage "notebox.exe") -Force
        [System.IO.File]::WriteAllBytes((Join-Path $PortableStage "portable.flag"), [byte[]]@())
        Copy-Item -Path (Join-Path $PSScriptRoot "README-PORTABLE.txt") -Destination (Join-Path $PortableStage "README-PORTABLE.txt") -Force

        $PortableZipName = "Notebox-$Version-win-x64-portable.zip"
        $PortableZipDest = Join-Path $OutputDir $PortableZipName
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [System.IO.Compression.ZipFile]::CreateFromDirectory(
            $PortableStage,
            $PortableZipDest,
            [System.IO.Compression.CompressionLevel]::Optimal,
            $false
        )

        # Verify exact 3 entries in ZIP
        $zip = [System.IO.Compression.ZipFile]::OpenRead($PortableZipDest)
        try {
            $entries = @($zip.Entries | ForEach-Object { $_.FullName } | Sort-Object)
            $expected = @("README-PORTABLE.txt", "notebox.exe", "portable.flag") | Sort-Object
            if (($entries -join ",") -ne ($expected -join ",")) {
                throw "Unexpected portable ZIP entries: $($entries -join ', ')"
            }
        }
        finally {
            $zip.Dispose()
        }
    }
    finally {
        Remove-Item -Path $PortableStage -Recurse -Force -ErrorAction SilentlyContinue
    }

    # 7. Write SHA256SUMS.txt (UTF-8 without BOM, LF endings)
    $artifacts = @($SetupDestName, $PortableZipName) | Sort-Object
    $sumLines = New-Object System.Collections.Generic.List[string]
    $summaryArtifacts = New-Object System.Collections.Generic.List[object]
    foreach ($name in $artifacts) {
        $p = Join-Path $OutputDir $name
        $hash = (Get-FileHash -Path $p -Algorithm SHA256).Hash.ToLowerInvariant()
        $size = (Get-Item $p).Length
        $sumLines.Add("$hash  $name")
        $summaryArtifacts.Add([PSCustomObject]@{
            name = $name
            bytes = $size
            sha256 = $hash
        })
    }
    $sumPath = Join-Path $OutputDir "SHA256SUMS.txt"
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($sumPath, (($sumLines -join "`n") + "`n"), $utf8NoBom)

    Write-Host "[build-release] Completed cleanly:"
    [PSCustomObject]@{
        version = $Version
        output_dir = $OutputDir
        target_dir = $TargetDir
        artifacts = $summaryArtifacts
        checksums_file = $sumPath
    } | ConvertTo-Json -Depth 4
}
finally {
    Pop-Location
}

$ErrorActionPreference = 'Stop'

$Repo = if ($env:WRAITHPM_REPO) { $env:WRAITHPM_REPO } else { 'hchunhei81-cyber/wraithpm' }
$Version = if ($env:WRAITHPM_VERSION) {
    $env:WRAITHPM_VERSION
} else {
    $DefinedRepo = Get-Variable -Name Repo -ValueOnly -ErrorAction SilentlyContinue
    $TargetRepo = if ($DefinedRepo) { $DefinedRepo } elseif ($env:WRAITHPM_REPO) { $env:WRAITHPM_REPO } else { 'hchunhei81-cyber/wraithpm' }
    $LatestTag = $null
    try {
        $LatestTag = (Invoke-RestMethod -Uri "https://api.github.com/repos/$TargetRepo/releases/latest" -Headers @{ 'User-Agent' = 'wraithpm-installer' }).tag_name
    } catch {}
    if ($LatestTag) { $LatestTag } else { 'v2.0.0' }
}
$InstallDir = if ($env:WRAITHPM_INSTALL_DIR) {
    $env:WRAITHPM_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA 'Programs\wraithpm\bin'
}

$Arch = switch ($env:PROCESSOR_ARCHITECTURE) {
    'AMD64' { 'x86_64' }
    'ARM64' { 'aarch64' }
    default {
        Write-Error "[error] unsupported Windows architecture: $($env:PROCESSOR_ARCHITECTURE)"
        exit 1
    }
}

$Target = "$Arch-pc-windows-msvc"
$ArchiveName = "wraithpm-$Version-$Target.zip"
$ShaName = "$ArchiveName.sha256"
$BaseUrl = "https://github.com/$Repo/releases/download/$Version"

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("wpm_install_" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    $ArchivePath = Join-Path $TempDir $ArchiveName
    $ShaPath = Join-Path $TempDir $ShaName

    Write-Host "[info] downloading $ArchiveName from $Repo ($Version)..."
    Invoke-WebRequest -Uri "$BaseUrl/$ArchiveName" -OutFile $ArchivePath -UseBasicParsing
    Invoke-WebRequest -Uri "$BaseUrl/$ShaName" -OutFile $ShaPath -UseBasicParsing

    $ShaContent = (Get-Content -Path $ShaPath -Raw).Trim()
    $ExpectedHash = ($ShaContent -split '\s+')[0].ToLowerInvariant()
    if ($ExpectedHash -notmatch '^[0-9a-f]{64}$') {
        throw "[error] invalid checksum file"
    }

    $ActualHash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualHash -ne $ExpectedHash) {
        throw "[error] sha256 mismatch: expected $ExpectedHash, got $ActualHash"
    }

    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $TempDir -Force
    $ExtractedBin = Join-Path $TempDir 'wpm.exe'
    if (-not (Test-Path -Path $ExtractedBin)) {
        throw "[error] archive missing 'wpm.exe' binary"
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $DestBin = Join-Path $InstallDir 'wpm.exe'
    $BackupBin = Join-Path $InstallDir 'wpm.exe.old'

    if (Test-Path -Path $DestBin) {
        if (Test-Path -Path $BackupBin) {
            Remove-Item -Path $BackupBin -Force -ErrorAction SilentlyContinue
        }
        Move-Item -Path $DestBin -Destination $BackupBin -Force
    }

    Copy-Item -Path $ExtractedBin -Destination $DestBin -Force
    Write-Host "[ok] installed wpm ($Version) to $DestBin"

    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $PathEntries = if ($UserPath) { $UserPath -split ';' } else { @() }
    if ($PathEntries -notcontains $InstallDir) {
        $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
        Write-Host "[info] added $InstallDir to user PATH (open a new terminal to use 'wpm')"
    }
} finally {
    Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
}

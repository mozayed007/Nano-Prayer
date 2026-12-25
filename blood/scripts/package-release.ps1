#requires -Version 7
param(
    [string]$Version = "0.1.22"
)

$ErrorActionPreference = 'Stop'

$bloodRoot = Split-Path $PSScriptRoot -Parent
$repoRoot = Split-Path $bloodRoot -Parent
$toolchain = 'C:\Users\MoZayed\.blood\0.0.19-local'
$bloodExe = Join-Path $toolchain 'blood.exe'

if (!(Test-Path $bloodExe)) {
    throw "Blood 0.0.19 local toolchain missing at $bloodExe. See blood/README.md for bootstrap steps."
}

$env:PATH = "$toolchain;C:\Program Files\LLVM\bin;" + $env:PATH
$env:BLOOD_STD_STORE = Join-Path $toolchain 'std-store'

Push-Location $bloodRoot
try {
    Write-Host "==> Running blood test..."
    & $bloodExe test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "==> Running blood check app/main.blood --all-errors..."
    & $bloodExe check app/main.blood --all-errors
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "==> Running build.ps1..."
    & (Join-Path $PSScriptRoot 'build.ps1')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$distExe = Join-Path $bloodRoot 'dist\nanoprayer.exe'
if (!(Test-Path $distExe)) { throw "Expected built executable missing: $distExe" }
if (Test-Path (Join-Path $bloodRoot 'dist\assets')) {
    throw "Release dist\assets directory should not exist for standalone portable build."
}

$releaseDir = Join-Path $repoRoot "release-assets\v$Version"
New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null

$portableExe = Join-Path $releaseDir "NanoPrayer_v${Version}_blood_portable.exe"
$setupExe = Join-Path $releaseDir "NanoPrayer_v${Version}_blood_setup.exe"
$obsoleteZip = Join-Path $releaseDir "NanoPrayer_v${Version}_blood_portable.zip"

Copy-Item -Force $distExe $portableExe
if (Test-Path $obsoleteZip) {
    Remove-Item -Force $obsoleteZip
    Write-Host "==> Removed obsolete $obsoleteZip"
}

# Locate makensis.exe
$makensis = @(
    (Get-Command makensis.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source),
    (Join-Path $env:LOCALAPPDATA 'tauri\NSIS\makensis.exe'),
    'C:\Program Files (x86)\NSIS\makensis.exe',
    'C:\Program Files\NSIS\makensis.exe'
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

if (-not $makensis) {
    throw "makensis.exe not found in PATH, %LOCALAPPDATA%\tauri\NSIS, or Program Files."
}

$nsiScript = Join-Path $PSScriptRoot 'installer.nsi'
if (Test-Path $setupExe) { Remove-Item -Force $setupExe }
Write-Host "==> Compiling NSIS setup via $makensis..."
& $makensis /V2 "/DAPP_VERSION=$Version" "/DSRC_EXE=$distExe" "/DOUT_FILE=$setupExe" $nsiScript
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (!(Test-Path $setupExe)) { throw "Expected NSIS installer missing: $setupExe" }

# Verification helper for PE headers + RT_RCDATA sizes
if (-not ('NanoPeVerifier' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;

public static class NanoPeVerifier {
    const uint LOAD_LIBRARY_AS_DATAFILE = 0x00000002;
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr LoadLibraryExW(string path, IntPtr hFile, uint flags);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool FreeLibrary(IntPtr hMod);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr FindResourceW(IntPtr hMod, IntPtr lpName, IntPtr lpType);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern uint SizeofResource(IntPtr hMod, IntPtr hRes);

    public static string CheckPeHeader(string path, bool requireX64Gui) {
        using (var fs = File.OpenRead(path))
        using (var br = new BinaryReader(fs)) {
            ushort mz = br.ReadUInt16();
            if (mz != 0x5A4D) throw new Exception("Invalid MZ header in " + path);
            fs.Seek(0x3C, SeekOrigin.Begin);
            uint peOff = br.ReadUInt32();
            fs.Seek(peOff, SeekOrigin.Begin);
            uint peSig = br.ReadUInt32();
            if (peSig != 0x00004550) throw new Exception("Invalid PE signature in " + path);
            ushort machine = br.ReadUInt16();
            fs.Seek(peOff + 24, SeekOrigin.Begin);
            ushort magic = br.ReadUInt16();
            fs.Seek(peOff + 24 + 68, SeekOrigin.Begin);
            ushort subsystem = br.ReadUInt16();
            if (requireX64Gui) {
                if (machine != 0x8664 || magic != 0x020B) {
                    throw new Exception("Expected PE32+ x64 in " + path);
                }
                if (subsystem != 2) {
                    throw new Exception("Expected Windows GUI subsystem (2), got " + subsystem + " in " + path);
                }
            }
            return string.Format("Machine=0x{0:X4} Magic=0x{1:X4} Subsystem={2}", machine, magic, subsystem);
        }
    }

    public static void VerifyRcData(string exePath, int[] ids, long[] expectedSizes) {
        IntPtr hMod = LoadLibraryExW(exePath, IntPtr.Zero, LOAD_LIBRARY_AS_DATAFILE);
        if (hMod == IntPtr.Zero) throw new Exception("LoadLibraryExW failed for " + exePath);
        try {
            for (int i = 0; i < ids.Length; i++) {
                IntPtr hRes = FindResourceW(hMod, (IntPtr)ids[i], (IntPtr)10);
                if (hRes == IntPtr.Zero) throw new Exception("Missing RT_RCDATA resource ID " + ids[i]);
                uint sz = SizeofResource(hMod, hRes);
                if ((long)sz != expectedSizes[i]) {
                    throw new Exception("RT_RCDATA ID " + ids[i] + " size mismatch: " + sz + " != " + expectedSizes[i]);
                }
            }
        } finally {
            FreeLibrary(hMod);
        }
    }
}
'@
}

Write-Host "==> Verifying portable executable..."
$portablePe = [NanoPeVerifier]::CheckPeHeader($portableExe, $true)
$portableVi = (Get-Item $portableExe).VersionInfo
if ($portableVi.FileVersion -ne $Version -or $portableVi.ProductVersion -ne $Version) {
    throw "Portable VersionInfo mismatch: FileVersion='$($portableVi.FileVersion)' ProductVersion='$($portableVi.ProductVersion)' expected '$Version'"
}
$assetsDir = Join-Path $bloodRoot 'assets'
$rcIds = [int[]]@(101, 102, 103, 104, 105)
$rcFiles = @('adhan.mp3', 'adhan_fajr.mp3', 'classic_alarm.mp3', 'banner.png', 'icon.png')
$expectedSizes = [long[]]@($rcFiles | ForEach-Object { (Get-Item (Join-Path $assetsDir $_)).Length })
[NanoPeVerifier]::VerifyRcData($portableExe, $rcIds, $expectedSizes)
Write-Host "Portable verified: $portablePe | Version=$($portableVi.FileVersion) | 5/5 RT_RCDATA sizes matched"

Write-Host "==> Verifying NSIS setup executable..."
$setupPe = [NanoPeVerifier]::CheckPeHeader($setupExe, $false)
$setupVi = (Get-Item $setupExe).VersionInfo
if ($setupVi.FileVersion -ne $Version -or $setupVi.ProductVersion -ne $Version) {
    throw "Setup VersionInfo mismatch: FileVersion='$($setupVi.FileVersion)' ProductVersion='$($setupVi.ProductVersion)' expected '$Version'"
}
Write-Host "Setup verified: $setupPe | Version=$($setupVi.FileVersion)"

$pInfo = Get-Item $portableExe
$pHash = (Get-FileHash -Path $portableExe -Algorithm SHA256).Hash.ToLowerInvariant()
$sInfo = Get-Item $setupExe
$sHash = (Get-FileHash -Path $setupExe -Algorithm SHA256).Hash.ToLowerInvariant()

Write-Host "PORTABLE_PATH=$($pInfo.FullName)"
Write-Host "PORTABLE_BYTES=$($pInfo.Length)"
Write-Host "PORTABLE_SHA256=$pHash"
Write-Host "SETUP_PATH=$($sInfo.FullName)"
Write-Host "SETUP_BYTES=$($sInfo.Length)"
Write-Host "SETUP_SHA256=$sHash"

exit 0

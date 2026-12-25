#requires -Version 7
param([switch]$Dev)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$toolchain = 'C:\Users\MoZayed\.blood\0.0.19-local'
if (!(Test-Path (Join-Path $toolchain 'blood.exe'))) {
    throw 'Blood 0.0.19 local toolchain missing. See blood/README.md for bootstrap steps.'
}
$env:PATH = "$toolchain;C:\Program Files\LLVM\bin;" + $env:PATH
$env:BLOOD_STD_STORE = Join-Path $toolchain 'std-store'

# Parse version from blood/package.blood (e.g. version: "0.1.22")
$pkgPath = Join-Path $root 'package.blood'
$pkgText = Get-Content -Raw -Path $pkgPath
if ($pkgText -notmatch 'version:\s*"([^"]+)"') {
    throw "Could not parse package version from $pkgPath"
}
$appVersion = $Matches[1].Trim()
$verParts = $appVersion.Split('.')
[uint16]$verMajor = if ($verParts.Length -ge 1) { [uint16]$verParts[0] } else { 0 }
[uint16]$verMinor = if ($verParts.Length -ge 2) { [uint16]$verParts[1] } else { 0 }
[uint16]$verPatch = if ($verParts.Length -ge 3) { [uint16]$verParts[2] } else { 0 }
[uint16]$verBuild = if ($verParts.Length -ge 4) { [uint16]$verParts[3] } else { 0 }

Set-Location $root
& (Join-Path $toolchain 'blood.exe') check app/main.blood --all-errors
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force -Path (Join-Path $root 'dist') | Out-Null
$mode = if ($Dev) { '--dev' } else { '--release' }
& (Join-Path $toolchain 'blood.exe') build nanoprayer.app.main $mode -o dist\nanoprayer.exe
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Switch the PE subsystem to Windows GUI so the desktop app does not open a console window.
$editbin = $null
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null | Select-Object -First 1
    if ($vs) {
        $editbin = Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter editbin.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match 'Hostx64\\x64' } | Select-Object -First 1
    }
}
if ($editbin) {
    & $editbin.FullName /nologo /SUBSYSTEM:WINDOWS (Join-Path $root 'dist\nanoprayer.exe') | Out-Null
    if ($LASTEXITCODE -ne 0) { Write-Warning 'editbin could not switch the exe to the Windows GUI subsystem.' }
} else {
    Write-Warning 'editbin.exe was not found; the app will keep a console window.'
}

$distExe = Join-Path $root 'dist\nanoprayer.exe'
$iconSrc = Join-Path $root 'assets\icon.ico'
$assetsDir = Join-Path $root 'assets'

if (-not ('NanoResourceEmbedder' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class NanoResourceEmbedder {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResource(string fileName, bool deleteExisting);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool UpdateResource(IntPtr hUpdate, IntPtr type, IntPtr name, ushort lang, byte[] data, uint size);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool EndUpdateResource(IntPtr hUpdate, bool discard);

    static void Align4(MemoryStream ms) {
        while ((ms.Length & 3) != 0) ms.WriteByte(0);
    }

    static byte[] BuildNode(string key, byte[] value, ushort valueLen, ushort type, List<byte[]> children) {
        var ms = new MemoryStream();
        var bw = new BinaryWriter(ms, Encoding.Unicode, true);
        bw.Write((ushort)0); // wLength placeholder
        bw.Write(valueLen);
        bw.Write(type);
        bw.Write(Encoding.Unicode.GetBytes(key + "\0"));
        Align4(ms);
        if (value != null && value.Length > 0) {
            bw.Write(value);
        }
        if (children != null && children.Count > 0) {
            Align4(ms);
            for (int i = 0; i < children.Count; i++) {
                if (i > 0) Align4(ms);
                bw.Write(children[i]);
            }
        }
        bw.Flush();
        byte[] buf = ms.ToArray();
        ushort len = (ushort)buf.Length;
        buf[0] = (byte)(len & 0xFF);
        buf[1] = (byte)((len >> 8) & 0xFF);
        return buf;
    }

    static byte[] BuildStringNode(string key, string val) {
        byte[] valBytes = Encoding.Unicode.GetBytes(val + "\0");
        return BuildNode(key, valBytes, (ushort)(val.Length + 1), 1, null);
    }

    static byte[] BuildVersionInfo(ushort major, ushort minor, ushort patch, ushort build, string versionStr) {
        var ffi = new MemoryStream();
        var fw = new BinaryWriter(ffi);
        fw.Write((uint)0xFEEF04BD);                              // dwSignature
        fw.Write((uint)0x00010000);                              // dwStrucVersion
        fw.Write((uint)(((uint)major << 16) | minor));           // dwFileVersionMS
        fw.Write((uint)(((uint)patch << 16) | build));           // dwFileVersionLS
        fw.Write((uint)(((uint)major << 16) | minor));           // dwProductVersionMS
        fw.Write((uint)(((uint)patch << 16) | build));           // dwProductVersionLS
        fw.Write((uint)0x0000003F);                              // dwFileFlagsMask
        fw.Write((uint)0);                                       // dwFileFlags
        fw.Write((uint)0x00040004);                              // dwFileOS (VOS_NT_WINDOWS32)
        fw.Write((uint)0x00000001);                              // dwFileType (VFT_APP)
        fw.Write((uint)0);                                       // dwFileSubtype
        fw.Write((uint)0);                                       // dwFileDateMS
        fw.Write((uint)0);                                       // dwFileDateLS
        fw.Flush();
        byte[] ffiBytes = ffi.ToArray();

        var strings = new List<byte[]> {
            BuildStringNode("CompanyName", "Mo Zayed"),
            BuildStringNode("FileDescription", "NanoPrayer (Native Blood Edition)"),
            BuildStringNode("FileVersion", versionStr),
            BuildStringNode("InternalName", "nanoprayer"),
            BuildStringNode("OriginalFilename", "NanoPrayer_v" + versionStr + "_blood_portable.exe"),
            BuildStringNode("ProductName", "NanoPrayer"),
            BuildStringNode("ProductVersion", versionStr)
        };
        byte[] stringTable = BuildNode("040904B0", null, 0, 1, strings);
        byte[] stringFileInfo = BuildNode("StringFileInfo", null, 0, 1, new List<byte[]> { stringTable });

        byte[] transVal = new byte[] { 0x09, 0x04, 0xB0, 0x04 };
        byte[] varNode = BuildNode("Translation", transVal, (ushort)transVal.Length, 0, null);
        byte[] varFileInfo = BuildNode("VarFileInfo", null, 0, 1, new List<byte[]> { varNode });

        return BuildNode("VS_VERSION_INFO", ffiBytes, (ushort)ffiBytes.Length, 0, new List<byte[]> { stringFileInfo, varFileInfo });
    }

    public static bool EmbedAll(
        string exePath,
        string icoPath,
        int[] rcIds,
        string[] rcPaths,
        ushort major, ushort minor, ushort patch, ushort build,
        string versionStr
    ) {
        IntPtr h = BeginUpdateResource(exePath, false);
        if (h == IntPtr.Zero) return false;
        bool ok = true;

        // 1. RT_ICON (3) + RT_GROUP_ICON (14, ID 1)
        if (ok && !string.IsNullOrEmpty(icoPath) && File.Exists(icoPath)) {
            byte[] ico = File.ReadAllBytes(icoPath);
            if (ico.Length < 6) {
                ok = false;
            } else {
                int count = BitConverter.ToUInt16(ico, 4);
                if (BitConverter.ToUInt16(ico, 2) != 1 || count <= 0) {
                    ok = false;
                } else {
                    var group = new MemoryStream();
                    var bw = new BinaryWriter(group);
                    bw.Write((ushort)0); bw.Write((ushort)1); bw.Write((ushort)count);
                    for (int i = 0; i < count; i++) {
                        int e = 6 + i * 16;
                        if (e + 16 > ico.Length) { ok = false; break; }
                        byte w = ico[e], hgt = ico[e + 1], colors = ico[e + 2], res = ico[e + 3];
                        ushort planes = BitConverter.ToUInt16(ico, e + 4);
                        ushort bits = BitConverter.ToUInt16(ico, e + 6);
                        uint bytes = BitConverter.ToUInt32(ico, e + 8);
                        uint off = BitConverter.ToUInt32(ico, e + 12);
                        if ((long)off + bytes > ico.Length) { ok = false; break; }
                        byte[] img = new byte[bytes];
                        Buffer.BlockCopy(ico, (int)off, img, 0, (int)bytes);
                        ushort id = (ushort)(i + 1);
                        if (!UpdateResource(h, (IntPtr)3, (IntPtr)id, 1033, img, bytes)) { ok = false; break; }
                        bw.Write(w); bw.Write(hgt); bw.Write(colors); bw.Write(res);
                        bw.Write(planes); bw.Write(bits); bw.Write(bytes); bw.Write(id);
                    }
                    if (ok) {
                        byte[] g = group.ToArray();
                        ok = UpdateResource(h, (IntPtr)14, (IntPtr)1, 1033, g, (uint)g.Length);
                    }
                }
            }
        }

        // 2. RT_RCDATA (10) IDs 101..105
        if (ok && rcIds != null && rcPaths != null) {
            for (int i = 0; i < rcIds.Length; i++) {
                if (!File.Exists(rcPaths[i])) { ok = false; break; }
                byte[] data = File.ReadAllBytes(rcPaths[i]);
                if (!UpdateResource(h, (IntPtr)10, (IntPtr)rcIds[i], 1033, data, (uint)data.Length)) {
                    ok = false;
                    break;
                }
            }
        }

        // 3. RT_VERSION (16, ID 1)
        if (ok) {
            byte[] ver = BuildVersionInfo(major, minor, patch, build, versionStr);
            ok = UpdateResource(h, (IntPtr)16, (IntPtr)1, 1033, ver, (uint)ver.Length);
        }

        if (!EndUpdateResource(h, !ok)) ok = false;
        return ok;
    }
}
'@
}

$rcIds = [int[]]@(101, 102, 103, 104, 105)
$rcPaths = [string[]]@(
    (Join-Path $assetsDir 'adhan.mp3'),
    (Join-Path $assetsDir 'adhan_fajr.mp3'),
    (Join-Path $assetsDir 'classic_alarm.mp3'),
    (Join-Path $assetsDir 'banner.png'),
    (Join-Path $assetsDir 'icon.png')
)

if (-not [NanoResourceEmbedder]::EmbedAll($distExe, $iconSrc, $rcIds, $rcPaths, $verMajor, $verMinor, $verPatch, $verBuild, $appVersion)) {
    throw "Failed to embed PE resources (icon, assets, version info) into $distExe"
}

$assetsOut = Join-Path $root 'dist\assets'
if ($Dev) {
    New-Item -ItemType Directory -Force -Path $assetsOut | Out-Null
    foreach ($asset in @('adhan.mp3', 'adhan_fajr.mp3', 'classic_alarm.mp3', 'banner.png', 'icon.png', 'icon.ico')) {
        $srcAsset = Join-Path $assetsDir $asset
        if (Test-Path $srcAsset) { Copy-Item -Force $srcAsset (Join-Path $assetsOut $asset) }
    }
} else {
    if (Test-Path $assetsOut) {
        Remove-Item -Recurse -Force $assetsOut
    }
}
exit 0

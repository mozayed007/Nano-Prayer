// NanoPrayer native Windows helper (Blood port).
//
// Self-contained C shim behind blood/app/native_win.blood:
//   - Audio playback through MCI (winmm): mciSendStringW for MP3/WAV, with
//     PlaySoundW as WAV-only fallback. MCI play is asynchronous.
//   - Notification-area (tray) icon through Shell_NotifyIconW (shell32) on a
//     hidden top-level window, with a popup context menu.
//   - System beep through MessageBeep with Beep fallback.
//   - Async HTTPS GET through WinHTTP worker threads (winhttp).
//   - External URL launch through ShellExecuteW (shell32).
//   - Native audio file picker through GetOpenFileNameW (comdlg32).
//
// All entry points are plain C ABI, meant to be called on the UI thread, and
// use only OS DLLs: winmm, shell32, user32, gdi32, kernel32, advapi32,
// winhttp, comdlg32.

#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#ifndef WINVER
#define WINVER 0x0601
#endif

#include <windows.h>
#include <winreg.h>
#include <mmsystem.h>
#include <shellapi.h>
#include <winhttp.h>
#include <commdlg.h>
#include <objbase.h>
#include <initguid.h>
#include <wincodec.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <wchar.h>

// ---------------------------------------------------------------------------
// UTF-8 / wide string helpers
// ---------------------------------------------------------------------------

static int npw_utf8_to_wide(const uint8_t* s, size_t len, wchar_t* out, size_t cap) {
    if (out == NULL || cap == 0) return 0;
    out[0] = 0;
    if (s == NULL || len == 0) return 0;
    if (len > (size_t)0x3FFFFFFF) len = (size_t)0x3FFFFFFF;
    int n = MultiByteToWideChar(CP_UTF8, 0, (const char*)s, (int)len, out, (int)(cap - 1));
    if (n <= 0) {
        out[0] = 0;
        return 0;
    }
    out[n] = 0;
    return n;
}

static void npw_wappend(wchar_t* dst, size_t cap, const wchar_t* src) {
    size_t n = wcslen(dst);
    if (n + 1 >= cap) return;
    size_t room = cap - 1 - n;
    size_t m = wcslen(src);
    if (m > room) m = room;
    wmemcpy(dst + n, src, m);
    dst[n + m] = 0;
}

static void npw_wappend_u32(wchar_t* dst, size_t cap, unsigned value) {
    wchar_t digits[16];
    wchar_t out[16];
    int i = 0;
    do {
        digits[i++] = (wchar_t)(L'0' + (value % 10u));
        value /= 10u;
    } while (value != 0u && i < 12);
    for (int j = 0; j < i; j++) out[j] = digits[i - 1 - j];
    out[i] = 0;
    npw_wappend(dst, cap, out);
}

// ---------------------------------------------------------------------------
// Audio (MCI + PlaySound fallback)
// ---------------------------------------------------------------------------

#define NPW_AUDIO_ALIAS L"np_audio"
#define NPW_PATH_CHARS 2048
#define NPW_CMD_CHARS 2304

// ---------------------------------------------------------------------------
// Asset lookup, application icons, and image decoding (WIC)
// ---------------------------------------------------------------------------

static int npw_file_exists_w(const wchar_t* path) {
    DWORD attrs = GetFileAttributesW(path);
    return attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_DIRECTORY) == 0;
}

static void npw_wcopy(wchar_t* dst, size_t cap, const wchar_t* src) {
    if (dst == NULL || cap == 0) return;
    size_t i = 0;
    if (src != NULL) {
        while (src[i] != 0 && i + 1 < cap) {
            dst[i] = src[i];
            i++;
        }
    }
    dst[i] = 0;
}

static int npw_exe_dir(wchar_t* out, size_t cap) {
    wchar_t exe[NPW_PATH_CHARS];
    DWORD n = GetModuleFileNameW(NULL, exe, NPW_PATH_CHARS);
    if (n == 0 || n >= NPW_PATH_CHARS) return 0;
    exe[n] = 0;
    wchar_t* slash = wcsrchr(exe, L'\\');
    if (slash == NULL) slash = wcsrchr(exe, L'/');
    if (slash != NULL) *slash = 0;
    npw_wcopy(out, cap, exe);
    return 1;
}

// Embedded PE RT_RCDATA resource IDs (embedded by blood/scripts/build.ps1).
#define NPW_RES_ADHAN       101
#define NPW_RES_ADHAN_FAJR  102
#define NPW_RES_ALARM       103
#define NPW_RES_BANNER      104
#define NPW_RES_ICON_PNG    105

static WORD npw_embedded_asset_id(const wchar_t* name, int* is_image_out) {
    if (is_image_out != NULL) *is_image_out = 0;
    if (name == NULL) return 0;
    if (_wcsicmp(name, L"adhan.mp3") == 0) return NPW_RES_ADHAN;
    if (_wcsicmp(name, L"adhan_fajr.mp3") == 0) return NPW_RES_ADHAN_FAJR;
    if (_wcsicmp(name, L"classic_alarm.mp3") == 0) return NPW_RES_ALARM;
    if (_wcsicmp(name, L"banner.png") == 0) {
        if (is_image_out != NULL) *is_image_out = 1;
        return NPW_RES_BANNER;
    }
    if (_wcsicmp(name, L"icon.png") == 0) {
        if (is_image_out != NULL) *is_image_out = 1;
        return NPW_RES_ICON_PNG;
    }
    return 0;
}

static int npw_find_embedded_asset(WORD id, const void** data_out, DWORD* size_out) {
    if (id == 0 || data_out == NULL || size_out == NULL) return 0;
    HMODULE mod = GetModuleHandleW(NULL);
    HRSRC res = FindResourceW(mod, MAKEINTRESOURCEW(id), MAKEINTRESOURCEW(10));
    if (res == NULL) return 0;
    DWORD sz = SizeofResource(mod, res);
    if (sz == 0) return 0;
    HGLOBAL hmem = LoadResource(mod, res);
    if (hmem == NULL) return 0;
    const void* ptr = LockResource(hmem);
    if (ptr == NULL) return 0;
    *data_out = ptr;
    *size_out = sz;
    return 1;
}

static int npw_audio_cache_matches(const wchar_t* path, const uint8_t* data, DWORD size) {
    HANDLE h = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return 0;
    int match = 0;
    LARGE_INTEGER fsize;
    if (GetFileSizeEx(h, &fsize) && fsize.QuadPart == (LONGLONG)size) {
        DWORD head_n = size < 16u ? size : 16u;
        uint8_t buf[16];
        DWORD got = 0;
        if (ReadFile(h, buf, head_n, &got, NULL) && got == head_n && memcmp(buf, data, head_n) == 0) {
            if (size <= 16u) {
                match = 1;
            } else {
                LARGE_INTEGER pos;
                pos.QuadPart = (LONGLONG)(size - 16u);
                if (SetFilePointerEx(h, pos, NULL, FILE_BEGIN)) {
                    got = 0;
                    if (ReadFile(h, buf, 16u, &got, NULL) && got == 16u && memcmp(buf, data + (size - 16u), 16u) == 0) {
                        match = 1;
                    }
                }
            }
        }
    }
    CloseHandle(h);
    return match;
}

static int npw_materialize_embedded_audio(const wchar_t* name, WORD id, wchar_t* out, size_t cap) {
    const void* raw = NULL;
    DWORD size = 0;
    if (!npw_find_embedded_asset(id, &raw, &size)) return 0;
    const uint8_t* data = (const uint8_t*)raw;

    wchar_t base[NPW_PATH_CHARS];
    base[0] = 0;
    DWORD n = GetEnvironmentVariableW(L"LOCALAPPDATA", base, NPW_PATH_CHARS);
    if (n == 0 || n >= NPW_PATH_CHARS) {
        n = GetTempPathW(NPW_PATH_CHARS, base);
        if (n == 0 || n >= NPW_PATH_CHARS) return 0;
    }
    while (n > 0 && (base[n - 1] == L'\\' || base[n - 1] == L'/')) {
        base[--n] = 0;
    }

    wchar_t dir[NPW_PATH_CHARS];
    npw_wcopy(dir, NPW_PATH_CHARS, base);
    npw_wappend(dir, NPW_PATH_CHARS, L"\\NanoPrayer");
    (void)CreateDirectoryW(dir, NULL);
    npw_wappend(dir, NPW_PATH_CHARS, L"\\assets");
    (void)CreateDirectoryW(dir, NULL);

    wchar_t target[NPW_PATH_CHARS];
    npw_wcopy(target, NPW_PATH_CHARS, dir);
    npw_wappend(target, NPW_PATH_CHARS, L"\\");
    npw_wappend(target, NPW_PATH_CHARS, name);

    if (npw_audio_cache_matches(target, data, size)) {
        npw_wcopy(out, cap, target);
        return 1;
    }

    wchar_t tmp[NPW_PATH_CHARS];
    npw_wcopy(tmp, NPW_PATH_CHARS, target);
    npw_wappend(tmp, NPW_PATH_CHARS, L".tmp.");
    npw_wappend_u32(tmp, NPW_PATH_CHARS, (unsigned)GetCurrentProcessId());

    HANDLE h = CreateFileW(tmp, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) {
        if (npw_audio_cache_matches(target, data, size)) {
            npw_wcopy(out, cap, target);
            return 1;
        }
        return 0;
    }

    DWORD written_total = 0;
    int write_ok = 1;
    while (written_total < size) {
        DWORD chunk = size - written_total;
        DWORD wrote = 0;
        if (!WriteFile(h, data + written_total, chunk, &wrote, NULL) || wrote == 0) {
            write_ok = 0;
            break;
        }
        written_total += wrote;
    }
    CloseHandle(h);

    if (!write_ok) {
        DeleteFileW(tmp);
        return 0;
    }
    if (!MoveFileExW(tmp, target, MOVEFILE_REPLACE_EXISTING)) {
        DeleteFileW(tmp);
        if (npw_audio_cache_matches(target, data, size)) {
            npw_wcopy(out, cap, target);
            return 1;
        }
        return 0;
    }
    npw_wcopy(out, cap, target);
    return 1;
}

// Resolves a shipped asset by file name. Priority:
//   1. <exe>\assets\<name>
//   2. Embedded PE RT_RCDATA (images -> "embedded:<name>", audio -> atomic cache in %LOCALAPPDATA%\NanoPrayer\assets\<name>)
//   3. <exe>\..\assets\<name>
//   4. <cwd>\assets\<name>
static int npw_asset_path(const wchar_t* name, wchar_t* out, size_t cap) {
    wchar_t dir[NPW_PATH_CHARS];
    wchar_t cand[NPW_PATH_CHARS];
    int has_exe_dir = npw_exe_dir(dir, NPW_PATH_CHARS);
    if (has_exe_dir) {
        npw_wcopy(cand, NPW_PATH_CHARS, dir);
        npw_wappend(cand, NPW_PATH_CHARS, L"\\assets\\");
        npw_wappend(cand, NPW_PATH_CHARS, name);
        if (npw_file_exists_w(cand)) {
            npw_wcopy(out, cap, cand);
            return 1;
        }
    }

    int is_image = 0;
    WORD res_id = npw_embedded_asset_id(name, &is_image);
    if (res_id != 0) {
        if (is_image) {
            const void* ptr = NULL;
            DWORD sz = 0;
            if (npw_find_embedded_asset(res_id, &ptr, &sz)) {
                npw_wcopy(out, cap, L"embedded:");
                npw_wappend(out, cap, name);
                return 1;
            }
        } else {
            if (npw_materialize_embedded_audio(name, res_id, out, cap)) {
                return 1;
            }
        }
    }

    if (has_exe_dir) {
        npw_wcopy(cand, NPW_PATH_CHARS, dir);
        npw_wappend(cand, NPW_PATH_CHARS, L"\\..\\assets\\");
        npw_wappend(cand, NPW_PATH_CHARS, name);
        if (npw_file_exists_w(cand)) {
            npw_wcopy(out, cap, cand);
            return 1;
        }
    }
    wchar_t cwd[NPW_PATH_CHARS];
    DWORD m = GetCurrentDirectoryW(NPW_PATH_CHARS, cwd);
    if (m > 0 && m < NPW_PATH_CHARS) {
        npw_wcopy(cand, NPW_PATH_CHARS, cwd);
        npw_wappend(cand, NPW_PATH_CHARS, L"\\assets\\");
        npw_wappend(cand, NPW_PATH_CHARS, name);
        if (npw_file_exists_w(cand)) {
            npw_wcopy(out, cap, cand);
            return 1;
        }
    }
    return 0;
}

// Loads the real NanoPrayer icon: embedded RT_GROUP_ICON id 1 first, then
// assets\icon.ico beside the executable, then the stock Windows icon.
static HICON npw_load_app_icon(int want_small) {
    int cx = GetSystemMetrics(want_small ? SM_CXSMICON : SM_CXICON);
    int cy = GetSystemMetrics(want_small ? SM_CYSMICON : SM_CYICON);
    if (cx <= 0) cx = 32;
    if (cy <= 0) cy = 32;
    HINSTANCE hinst = GetModuleHandleW(NULL);
    HICON icon = (HICON)LoadImageW(hinst, MAKEINTRESOURCEW(1), IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR);
    if (icon != NULL) return icon;
    wchar_t path[NPW_PATH_CHARS];
    if (npw_asset_path(L"icon.ico", path, NPW_PATH_CHARS)) {
        icon = (HICON)LoadImageW(NULL, path, IMAGE_ICON, cx, cy, LR_LOADFROMFILE | LR_DEFAULTCOLOR);
        if (icon != NULL) return icon;
    }
    return (HICON)LoadImageW(NULL, (LPCWSTR)IDI_APPLICATION, IMAGE_ICON, cx, cy, LR_SHARED);
}

static HICON g_npw_win_icon_big = NULL;
static HICON g_npw_win_icon_small = NULL;

static BOOL CALLBACK npw_icon_window_cb(HWND hwnd, LPARAM lparam) {
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid != GetCurrentProcessId()) return TRUE;
    wchar_t title[256];
    int n = GetWindowTextW(hwnd, title, 256);
    if (n <= 0) return TRUE;
    if (wcsncmp(title, L"NanoPrayer", 10) != 0) return TRUE;
    if (wcscmp(title, L"NanoPrayer Tray") == 0) return TRUE;
    if (g_npw_win_icon_big != NULL) {
        SendMessageW(hwnd, WM_SETICON, (WPARAM)ICON_BIG, (LPARAM)g_npw_win_icon_big);
        SetClassLongPtrW(hwnd, GCLP_HICON, (LONG_PTR)g_npw_win_icon_big);
    }
    if (g_npw_win_icon_small != NULL) {
        SendMessageW(hwnd, WM_SETICON, (WPARAM)ICON_SMALL, (LPARAM)g_npw_win_icon_small);
#ifdef ICON_SMALL2
        SendMessageW(hwnd, WM_SETICON, (WPARAM)ICON_SMALL2, (LPARAM)g_npw_win_icon_small);
#endif
        SetClassLongPtrW(hwnd, GCLP_HICONSM, (LONG_PTR)g_npw_win_icon_small);
    }
    if (lparam != 0) {
        *(int*)lparam += 1;
    }
    return TRUE;
}

// Sets the real application icon on every NanoPrayer top-level window
// owned by this process (main window and reminder popup). Safe to call often.
// Returns 1 when at least one app window was updated, 0 otherwise.
int npw_apply_window_icons(void) {
    if (g_npw_win_icon_big == NULL) g_npw_win_icon_big = npw_load_app_icon(0);
    if (g_npw_win_icon_small == NULL) g_npw_win_icon_small = npw_load_app_icon(1);
    if (g_npw_win_icon_big == NULL && g_npw_win_icon_small == NULL) return 0;
    int applied = 0;
    EnumWindows(npw_icon_window_cb, (LPARAM)&applied);
    return applied > 0 ? 1 : 0;
}

static IWICImagingFactory* npw_wic_factory(void) {
    // The UI thread may already have initialized COM; any success or
    // "already initialized" result is fine and requires no teardown here.
    (void)CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    IWICImagingFactory* factory = NULL;
    HRESULT hr = CoCreateInstance(
        &CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER,
        &IID_IWICImagingFactory, (void**)&factory);
    return SUCCEEDED(hr) ? factory : NULL;
}

static int npw_open_wic_decoder(
    IWICImagingFactory* factory,
    const wchar_t* wpath,
    IWICBitmapDecoder** decoder_out
) {
    if (factory == NULL || wpath == NULL || decoder_out == NULL) return 0;
    *decoder_out = NULL;
    if (wcsncmp(wpath, L"embedded:", 9) == 0) {
        int is_image = 0;
        WORD res_id = npw_embedded_asset_id(wpath + 9, &is_image);
        if (res_id == 0 || !is_image) return 0;
        const void* bytes = NULL;
        DWORD size = 0;
        if (!npw_find_embedded_asset(res_id, &bytes, &size)) return 0;
        IWICStream* stream = NULL;
        HRESULT hr = factory->lpVtbl->CreateStream(factory, &stream);
        if (FAILED(hr) || stream == NULL) return 0;
        hr = stream->lpVtbl->InitializeFromMemory(stream, (WICInProcPointer)(uintptr_t)bytes, size);
        if (SUCCEEDED(hr)) {
            hr = factory->lpVtbl->CreateDecoderFromStream(
                factory, (IStream*)stream, NULL, WICDecodeMetadataCacheOnLoad, decoder_out);
        }
        stream->lpVtbl->Release(stream);
        return (SUCCEEDED(hr) && *decoder_out != NULL) ? 1 : 0;
    }
    HRESULT hr = factory->lpVtbl->CreateDecoderFromFilename(
        factory, wpath, NULL, GENERIC_READ, WICDecodeMetadataCacheOnLoad, decoder_out);
    return (SUCCEEDED(hr) && *decoder_out != NULL) ? 1 : 0;
}

// Returns (width << 32) | height for a decodable image file or embedded:<name>, or 0 on failure.
uint64_t npw_image_info(const uint8_t* path, size_t path_len) {
    wchar_t wpath[NPW_PATH_CHARS];
    if (npw_utf8_to_wide(path, path_len, wpath, NPW_PATH_CHARS) <= 0) return 0;
    IWICImagingFactory* factory = npw_wic_factory();
    if (factory == NULL) return 0;
    IWICBitmapDecoder* decoder = NULL;
    if (!npw_open_wic_decoder(factory, wpath, &decoder)) {
        factory->lpVtbl->Release(factory);
        return 0;
    }
    IWICBitmapFrameDecode* frame = NULL;
    HRESULT hr = decoder->lpVtbl->GetFrame(decoder, 0, &frame);
    UINT w = 0, h = 0;
    if (SUCCEEDED(hr) && frame != NULL) {
        hr = frame->lpVtbl->GetSize(frame, &w, &h);
    }
    if (frame != NULL) frame->lpVtbl->Release(frame);
    decoder->lpVtbl->Release(decoder);
    factory->lpVtbl->Release(factory);
    if (FAILED(hr) || w == 0 || h == 0 || w > 16384 || h > 16384) return 0;
    return ((uint64_t)w << 32) | (uint64_t)h;
}

// Decodes an image file or embedded:<name> to tightly packed straight-alpha RGBA8888 pixels.
// Returns 1 on success, 0 on failure or when `out` is too small.
int npw_image_pixels(const uint8_t* path, size_t path_len, uint8_t* out, size_t cap) {
    if (out == NULL || cap == 0) return 0;
    wchar_t wpath[NPW_PATH_CHARS];
    if (npw_utf8_to_wide(path, path_len, wpath, NPW_PATH_CHARS) <= 0) return 0;
    IWICImagingFactory* factory = npw_wic_factory();
    if (factory == NULL) return 0;
    int ok = 0;
    IWICBitmapDecoder* decoder = NULL;
    IWICBitmapFrameDecode* frame = NULL;
    IWICFormatConverter* converter = NULL;
    HRESULT hr = E_FAIL;
    if (npw_open_wic_decoder(factory, wpath, &decoder)) {
        hr = decoder->lpVtbl->GetFrame(decoder, 0, &frame);
    }
    if (SUCCEEDED(hr) && frame != NULL) {
        UINT w = 0, h = 0;
        hr = frame->lpVtbl->GetSize(frame, &w, &h);
        if (SUCCEEDED(hr) && w > 0 && h > 0 && w <= 16384 && h <= 16384) {
            uint64_t need = (uint64_t)w * (uint64_t)h * 4u;
            if (need <= (uint64_t)cap) {
                hr = factory->lpVtbl->CreateFormatConverter(factory, &converter);
                if (SUCCEEDED(hr) && converter != NULL) {
                    hr = converter->lpVtbl->Initialize(
                        converter, (IWICBitmapSource*)frame,
                        &GUID_WICPixelFormat32bppRGBA,
                        WICBitmapDitherTypeNone, NULL, 0.0,
                        WICBitmapPaletteTypeCustom);
                }
                if (SUCCEEDED(hr) && converter != NULL) {
                    hr = converter->lpVtbl->CopyPixels(
                        converter, NULL, (UINT)(w * 4u), (UINT)need, out);
                    if (SUCCEEDED(hr)) ok = 1;
                }
            }
        }
    }
    if (converter != NULL) converter->lpVtbl->Release(converter);
    if (frame != NULL) frame->lpVtbl->Release(frame);
    if (decoder != NULL) decoder->lpVtbl->Release(decoder);
    factory->lpVtbl->Release(factory);
    return ok;
}

static int g_npw_audio_open = 0;
static int g_npw_audio_fallback = 0;
static int g_npw_audio_paused = 0;

static void npw_audio_close_internal(void) {
    if (g_npw_audio_open) {
        mciSendStringW(L"stop np_audio", NULL, 0, NULL);
        mciSendStringW(L"close np_audio", NULL, 0, NULL);
        g_npw_audio_open = 0;
    }
    if (g_npw_audio_fallback) {
        PlaySoundW(NULL, NULL, 0);
        g_npw_audio_fallback = 0;
    }
    g_npw_audio_paused = 0;
}

static int npw_path_is_wav(const wchar_t* p) {
    size_t n = wcslen(p);
    if (n < 4) return 0;
    const wchar_t* e = p + n - 4;
    return e[0] == L'.'
        && (e[1] == L'w' || e[1] == L'W')
        && (e[2] == L'a' || e[2] == L'A')
        && (e[3] == L'v' || e[3] == L'V');
}

// Opens `path` with MCI as alias np_audio, applies 0..1000 volume, and starts
// asynchronous playback. Returns 1 on success, 0 when nothing could be played.
int npw_play_file(const uint8_t* path, size_t path_len, int volume_milli) {
    wchar_t wpath[NPW_PATH_CHARS];
    if (npw_utf8_to_wide(path, path_len, wpath, NPW_PATH_CHARS) <= 0) return 0;

    npw_audio_close_internal();

    if (volume_milli < 0) volume_milli = 0;
    if (volume_milli > 1000) volume_milli = 1000;

    const int is_wav = npw_path_is_wav(wpath);
    const wchar_t* type = is_wav ? L"waveaudio" : L"mpegvideo";

    wchar_t cmd[NPW_CMD_CHARS];
    cmd[0] = 0;
    npw_wappend(cmd, NPW_CMD_CHARS, L"open \"");
    npw_wappend(cmd, NPW_CMD_CHARS, wpath);
    npw_wappend(cmd, NPW_CMD_CHARS, L"\" type ");
    npw_wappend(cmd, NPW_CMD_CHARS, type);
    npw_wappend(cmd, NPW_CMD_CHARS, L" alias np_audio");

    MCIERROR err = mciSendStringW(cmd, NULL, 0, NULL);
    if (err == 0) {
        wchar_t vcmd[64];
        vcmd[0] = 0;
        npw_wappend(vcmd, 64, L"setaudio np_audio volume to ");
        npw_wappend_u32(vcmd, 64, (unsigned)volume_milli);
        // Volume is best-effort: some MCI devices reject setaudio.
        (void)mciSendStringW(vcmd, NULL, 0, NULL);

        err = mciSendStringW(L"play np_audio", NULL, 0, NULL);
        if (err == 0) {
            g_npw_audio_open = 1;
            g_npw_audio_paused = 0;
            return 1;
        }
        (void)mciSendStringW(L"close np_audio", NULL, 0, NULL);
    }

    // Fallback: PlaySoundW only plays WAV files asynchronously.
    if (is_wav) {
        if (PlaySoundW(wpath, NULL, SND_FILENAME | SND_ASYNC | SND_NODEFAULT)) {
            g_npw_audio_fallback = 1;
            g_npw_audio_paused = 0;
            return 1;
        }
    }
    return 0;
}

int npw_stop_audio(void) {
    npw_audio_close_internal();
    return 0;
}

// Pauses MCI playback if an audio alias is open. Returns 1 when the playback
// is paused after the call, 0 when nothing is open or MCI rejected the command.
int npw_pause_audio(void) {
    if (!g_npw_audio_open) {
        g_npw_audio_paused = 0;
        return 0;
    }
    if (g_npw_audio_paused) return 1;
    if (mciSendStringW(L"pause np_audio", NULL, 0, NULL) == 0) {
        g_npw_audio_paused = 1;
        return 1;
    }
    return 0;
}

// Resumes MCI playback previously paused by npw_pause_audio. Returns 1 when
// playback is unpaused after the call, 0 when nothing is open or MCI failed.
int npw_resume_audio(void) {
    if (!g_npw_audio_open) {
        g_npw_audio_paused = 0;
        return 0;
    }
    if (!g_npw_audio_paused) return 1;
    if (mciSendStringW(L"resume np_audio", NULL, 0, NULL) == 0) {
        g_npw_audio_paused = 0;
        return 1;
    }
    return 0;
}

// True while MCI playback is open and pause was requested.
int npw_audio_paused(void) {
    return (g_npw_audio_open && g_npw_audio_paused) ? 1 : 0;
}

// Best-effort query: asks MCI whether the alias is still playing. Returns 0
// when idle, closed, paused, or playing through the untracked PlaySound
// fallback.
int npw_is_audio_playing(void) {
    if (g_npw_audio_open) {
        if (g_npw_audio_paused) return 0;
        wchar_t mode[64];
        mode[0] = 0;
        MCIERROR err = mciSendStringW(L"status np_audio mode", mode, 64, NULL);
        if (err == 0) {
            if (_wcsicmp(mode, L"playing") == 0) return 1;
        }
    }
    return 0;
}

// ---------------------------------------------------------------------------
// Beep
// ---------------------------------------------------------------------------

int npw_beep(void) {
    if (!MessageBeep(MB_ICONASTERISK)) {
        (void)Beep(880, 150);
    }
    return 0;
}

// ---------------------------------------------------------------------------
// Tray icon
// ---------------------------------------------------------------------------

#define NPW_TRAY_CLASS L"NanoPrayerTrayWndClass"
#define NPW_TRAY_WINDOW_TITLE L"NanoPrayer Tray"
#define NPW_TRAY_MSG (WM_APP + 0x51)
#define NPW_TRAY_ID 1u
#define NPW_CMD_OPEN 101u
#define NPW_CMD_QUIT 102u
#define NPW_CMD_MUTE 103u
#define NPW_TRAY_TOOLTIP_CHARS 128

static HWND g_npw_tray_hwnd = NULL;
static HICON g_npw_tray_icon = NULL;
static UINT g_npw_taskbar_created_msg = 0;
static int g_npw_tray_added = 0;
static int g_npw_tray_pending_event = 0;
static int g_npw_tray_muted = 0;
static wchar_t g_npw_tray_tooltip[NPW_TRAY_TOOLTIP_CHARS] = L"NanoPrayer";

int npw_tray_set_tooltip(const uint8_t* tooltip, size_t tooltip_len);

static int npw_tray_add_icon(HWND hwnd) {
    NOTIFYICONDATAW nid;
    memset(&nid, 0, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = hwnd;
    nid.uID = NPW_TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
#ifdef NIF_SHOWTIP
    nid.uFlags |= NIF_SHOWTIP;
#endif
    nid.uCallbackMessage = NPW_TRAY_MSG;
    nid.hIcon = g_npw_tray_icon;
    wcsncpy(nid.szTip, g_npw_tray_tooltip, NPW_TRAY_TOOLTIP_CHARS - 1);
    nid.szTip[NPW_TRAY_TOOLTIP_CHARS - 1] = 0;

    BOOL ok = Shell_NotifyIconW(NIM_ADD, &nid);
    if (!ok) {
        // The shell may still hold a stale icon for this hwnd/id after a
        // previous remove; modifying it brings it back.
        ok = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
    g_npw_tray_added = ok ? 1 : 0;
    return ok ? 1 : 0;
}

static void npw_tray_show_menu(HWND hwnd) {
    HMENU menu = CreatePopupMenu();
    if (menu == NULL) return;
    AppendMenuW(menu, MF_STRING, NPW_CMD_OPEN, L"Open NanoPrayer");
    AppendMenuW(menu, MF_STRING, NPW_CMD_MUTE, g_npw_tray_muted ? L"Unmute" : L"Mute");
    AppendMenuW(menu, MF_SEPARATOR, 0u, NULL);
    AppendMenuW(menu, MF_STRING, NPW_CMD_QUIT, L"Quit");

    POINT pt;
    if (!GetCursorPos(&pt)) {
        pt.x = 0;
        pt.y = 0;
    }
    SetForegroundWindow(hwnd);
    UINT cmd = (UINT)TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        pt.x, pt.y, 0, hwnd, NULL);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    if (cmd == NPW_CMD_OPEN) g_npw_tray_pending_event = 1;
    else if (cmd == NPW_CMD_QUIT) g_npw_tray_pending_event = 2;
    else if (cmd == NPW_CMD_MUTE) g_npw_tray_pending_event = 3;
}

static LRESULT CALLBACK npw_tray_wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    (void)wp;
    if (g_npw_taskbar_created_msg != 0 && msg == g_npw_taskbar_created_msg) {
        // Explorer restarted: re-add the icon.
        g_npw_tray_added = 0;
        (void)npw_tray_add_icon(hwnd);
        return 0;
    }
    if (msg == NPW_TRAY_MSG) {
        UINT ev = (UINT)LOWORD(lp);
        if (ev == WM_LBUTTONDBLCLK) {
            g_npw_tray_pending_event = 1;
        } else if (ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU) {
            npw_tray_show_menu(hwnd);
        }
        return 0;
    }
    if (msg == WM_CLOSE) {
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

int npw_tray_init(const uint8_t* title, size_t title_len, const uint8_t* tooltip, size_t tooltip_len) {
    wchar_t wtitle[128];
    if (npw_utf8_to_wide(title, title_len, wtitle, 128) <= 0) {
        wcsncpy(wtitle, NPW_TRAY_WINDOW_TITLE, 127);
        wtitle[127] = 0;
    }

    if (g_npw_tray_hwnd != NULL) {
        (void)npw_tray_set_tooltip(tooltip, tooltip_len);
        return 1;
    }

    if (tooltip != NULL && tooltip_len > 0) {
        if (npw_utf8_to_wide(tooltip, tooltip_len, g_npw_tray_tooltip, NPW_TRAY_TOOLTIP_CHARS) <= 0) {
            wcsncpy(g_npw_tray_tooltip, L"NanoPrayer", NPW_TRAY_TOOLTIP_CHARS - 1);
            g_npw_tray_tooltip[NPW_TRAY_TOOLTIP_CHARS - 1] = 0;
        }
    } else {
        wcsncpy(g_npw_tray_tooltip, wtitle, NPW_TRAY_TOOLTIP_CHARS - 1);
        g_npw_tray_tooltip[NPW_TRAY_TOOLTIP_CHARS - 1] = 0;
    }

    HINSTANCE hinst = GetModuleHandleW(NULL);
    g_npw_taskbar_created_msg = RegisterWindowMessageW(L"TaskbarCreated");

    WNDCLASSEXW wc;
    memset(&wc, 0, sizeof(wc));
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = npw_tray_wnd_proc;
    wc.hInstance = hinst;
    wc.lpszClassName = NPW_TRAY_CLASS;
    wc.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
    if (!RegisterClassExW(&wc)) {
        DWORD err = GetLastError();
        if (err != ERROR_CLASS_ALREADY_EXISTS) return 0;
    }

    g_npw_tray_hwnd = CreateWindowExW(
        0,
        NPW_TRAY_CLASS,
        wtitle,
        WS_OVERLAPPEDWINDOW,
        0, 0, 0, 0,
        NULL, NULL, hinst, NULL);
    if (g_npw_tray_hwnd == NULL) return 0;

    g_npw_tray_icon = npw_load_app_icon(1);
    if (g_npw_tray_icon == NULL) {
        DestroyWindow(g_npw_tray_hwnd);
        g_npw_tray_hwnd = NULL;
        return 0;
    }

    g_npw_tray_pending_event = 0;
    g_npw_tray_muted = 0;
    if (!npw_tray_add_icon(g_npw_tray_hwnd)) {
        DestroyWindow(g_npw_tray_hwnd);
        g_npw_tray_hwnd = NULL;
        return 0;
    }
    return 1;
}

int npw_tray_set_tooltip(const uint8_t* tooltip, size_t tooltip_len) {
    if (g_npw_tray_hwnd == NULL) return 0;
    if (tooltip != NULL && tooltip_len > 0) {
        if (npw_utf8_to_wide(tooltip, tooltip_len, g_npw_tray_tooltip, NPW_TRAY_TOOLTIP_CHARS) <= 0) {
            return 0;
        }
    } else {
        g_npw_tray_tooltip[0] = 0;
    }
    if (!g_npw_tray_added) return 0;

    NOTIFYICONDATAW nid;
    memset(&nid, 0, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = g_npw_tray_hwnd;
    nid.uID = NPW_TRAY_ID;
    nid.uFlags = NIF_TIP;
#ifdef NIF_SHOWTIP
    nid.uFlags |= NIF_SHOWTIP;
#endif
    wcsncpy(nid.szTip, g_npw_tray_tooltip, NPW_TRAY_TOOLTIP_CHARS - 1);
    nid.szTip[NPW_TRAY_TOOLTIP_CHARS - 1] = 0;

    BOOL ok = Shell_NotifyIconW(NIM_MODIFY, &nid);
    return ok ? 1 : 0;
}

// Shows a balloon/info notification on the existing tray icon. Returns 1 when
// the shell accepted the modify request, 0 when no tray icon is active.
int npw_notify(const uint8_t* title, size_t title_len, const uint8_t* body, size_t body_len) {
    if (g_npw_tray_hwnd == NULL || !g_npw_tray_added) return 0;

    NOTIFYICONDATAW nid;
    memset(&nid, 0, sizeof(nid));
    nid.cbSize = sizeof(nid);
    nid.hWnd = g_npw_tray_hwnd;
    nid.uID = NPW_TRAY_ID;
    nid.uFlags = NIF_INFO;

    if (title != NULL && title_len > 0) {
        (void)npw_utf8_to_wide(title, title_len, nid.szInfoTitle, 64);
    }
    if (body != NULL && body_len > 0) {
        (void)npw_utf8_to_wide(body, body_len, nid.szInfo, 256);
    }
    nid.szInfoTitle[63] = 0;
    nid.szInfo[255] = 0;
    nid.dwInfoFlags = NIIF_INFO;
#ifdef NIIF_RESPECT_QUIET_TIME
    nid.dwInfoFlags |= NIIF_RESPECT_QUIET_TIME;
#endif

    BOOL ok = Shell_NotifyIconW(NIM_MODIFY, &nid);
    return ok ? 1 : 0;
}

// Pumps queued messages for the hidden tray window (only that window, so the
// app's own message stream is left alone) and returns the latest pending
// event: 0 none, 1 show/restore, 2 quit, 3 toggle mute.
int npw_tray_poll(void) {
    if (g_npw_tray_hwnd == NULL) return 0;
    MSG msg;
    int guard = 0;
    while (PeekMessageW(&msg, g_npw_tray_hwnd, 0, 0, PM_REMOVE)) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
        guard++;
        if (guard >= 64) break;
    }
    int ev = g_npw_tray_pending_event;
    g_npw_tray_pending_event = 0;
    return ev;
}

int npw_tray_set_muted(int muted) {
    g_npw_tray_muted = muted ? 1 : 0;
    return 0;
}

int npw_tray_remove(void) {
    if (g_npw_tray_hwnd != NULL) {
        if (g_npw_tray_added) {
            NOTIFYICONDATAW nid;
            memset(&nid, 0, sizeof(nid));
            nid.cbSize = sizeof(nid);
            nid.hWnd = g_npw_tray_hwnd;
            nid.uID = NPW_TRAY_ID;
            (void)Shell_NotifyIconW(NIM_DELETE, &nid);
            g_npw_tray_added = 0;
        }
        DestroyWindow(g_npw_tray_hwnd);
        g_npw_tray_hwnd = NULL;
    }
    if (g_npw_tray_icon != NULL) {
        DestroyIcon(g_npw_tray_icon);
        g_npw_tray_icon = NULL;
    }
    g_npw_tray_pending_event = 0;
    return 0;
}

// Extra probe for tests/diagnostics: 1 while the icon is registered.
int npw_tray_active(void) {
    return (g_npw_tray_hwnd != NULL && g_npw_tray_added) ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Per-user autostart (HKCU Run key)
// ---------------------------------------------------------------------------

// Registers or removes `"<full path to this exe>" --hidden` under HKCU Run.
// Returns 1 on success, 0 on failure.
int npw_set_autostart_self(int enable) {
    wchar_t wfull[NPW_PATH_CHARS];
    DWORD full_len = GetModuleFileNameW(NULL, wfull, NPW_PATH_CHARS);
    if (full_len == 0 || full_len >= NPW_PATH_CHARS) return 0;
    wfull[full_len] = 0;

    HKEY key = NULL;
    LONG rc = RegCreateKeyExW(
        HKEY_CURRENT_USER,
        L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL);
    if (rc != ERROR_SUCCESS || key == NULL) return 0;

    int ok = 0;
    if (enable != 0) {
        wchar_t cmd[NPW_PATH_CHARS + 32];
        cmd[0] = 0;
        npw_wappend(cmd, NPW_PATH_CHARS + 32, L"\"");
        npw_wappend(cmd, NPW_PATH_CHARS + 32, wfull);
        npw_wappend(cmd, NPW_PATH_CHARS + 32, L"\" --hidden");
        DWORD bytes = (DWORD)((wcslen(cmd) + 1) * sizeof(wchar_t));
        rc = RegSetValueExW(key, L"NanoPrayer", 0, REG_SZ, (const BYTE*)cmd, bytes);
        ok = (rc == ERROR_SUCCESS) ? 1 : 0;
    } else {
        rc = RegDeleteValueW(key, L"NanoPrayer");
        ok = (rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND) ? 1 : 0;
    }
    RegCloseKey(key);
    return ok;
}

int npw_has_arg(const uint8_t* arg, size_t arg_len) {
    wchar_t warg[128];
    if (npw_utf8_to_wide(arg, arg_len, warg, 128) <= 0) return 0;
    const wchar_t* cmd = GetCommandLineW();
    if (cmd == NULL || warg[0] == 0) return 0;
    return (wcsstr(cmd, warg) != NULL) ? 1 : 0;
}

// Reads HKCU\...\Themes\Personalize\AppsUseLightTheme. Returns 1 for light, 0 for dark/unknown.
int npw_prefers_light(void) {
    DWORD val = 0;
    DWORD size = sizeof(val);
    LONG rc = RegGetValueW(
        HKEY_CURRENT_USER,
        L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        L"AppsUseLightTheme",
        RRF_RT_REG_DWORD,
        NULL,
        &val,
        &size);
    if (rc != ERROR_SUCCESS) return 0;
    return val != 0 ? 1 : 0;
}

int npw_set_autostart(const uint8_t* path, size_t path_len, int enable) {
    wchar_t wpath[NPW_PATH_CHARS];
    if (npw_utf8_to_wide(path, path_len, wpath, NPW_PATH_CHARS) <= 0) return 0;

    wchar_t wfull[NPW_PATH_CHARS];
    DWORD full_len = GetFullPathNameW(wpath, NPW_PATH_CHARS, wfull, NULL);
    const wchar_t* target = (full_len > 0 && full_len < NPW_PATH_CHARS) ? wfull : wpath;

    HKEY key = NULL;
    LONG rc = RegCreateKeyExW(
        HKEY_CURRENT_USER,
        L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL);
    if (rc != ERROR_SUCCESS || key == NULL) return 0;

    int ok = 0;
    if (enable != 0) {
        wchar_t cmd[NPW_PATH_CHARS + 32];
        cmd[0] = 0;
        npw_wappend(cmd, NPW_PATH_CHARS + 32, L"\"");
        npw_wappend(cmd, NPW_PATH_CHARS + 32, target);
        npw_wappend(cmd, NPW_PATH_CHARS + 32, L"\" --hidden");
        DWORD bytes = (DWORD)((wcslen(cmd) + 1) * sizeof(wchar_t));
        rc = RegSetValueExW(key, L"NanoPrayer", 0, REG_SZ, (const BYTE*)cmd, bytes);
        ok = (rc == ERROR_SUCCESS) ? 1 : 0;
    } else {
        rc = RegDeleteValueW(key, L"NanoPrayer");
        ok = (rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND) ? 1 : 0;
    }
    RegCloseKey(key);
    return ok;
}

// ---------------------------------------------------------------------------
// Async HTTPS GET (WinHTTP, one detached worker thread per request slot)
// ---------------------------------------------------------------------------

#define NPW_HTTP_KINDS 3
#define NPW_HTTP_URL_MAX 2048
#define NPW_HTTP_PATH_MAX 2048
#define NPW_HTTP_MAX_BODY (2u * 1024u * 1024u)

typedef struct {
    int state; // 0 idle, 1 pending, 2 done, 3 error
    int status; // HTTP status code or 0
    uint8_t* body;
    size_t len;
    unsigned long long gen;
} NpwHttpSlot;

typedef struct {
    int kind;
    unsigned long long gen;
    char url[NPW_HTTP_URL_MAX];
} NpwHttpJob;

static NpwHttpSlot g_npw_http[NPW_HTTP_KINDS];
static CRITICAL_SECTION g_npw_http_cs;
static INIT_ONCE g_npw_http_once = INIT_ONCE_STATIC_INIT;

static BOOL CALLBACK npw_http_cs_init(PINIT_ONCE once, PVOID param, PVOID* ctx) {
    (void)once;
    (void)param;
    (void)ctx;
    InitializeCriticalSection(&g_npw_http_cs);
    return TRUE;
}

static void npw_http_lock(void) {
    (void)InitOnceExecuteOnce(&g_npw_http_once, npw_http_cs_init, NULL, NULL);
    EnterCriticalSection(&g_npw_http_cs);
}

static void npw_http_unlock(void) {
    LeaveCriticalSection(&g_npw_http_cs);
}

static int npw_ascii_ci_prefix(const char* s, const char* prefix) {
    while (*prefix != 0) {
        int a = (unsigned char)*s;
        int b = (unsigned char)*prefix;
        if (a >= 'A' && a <= 'Z') a += 32;
        if (b >= 'A' && b <= 'Z') b += 32;
        if (a != b) return 0;
        s++;
        prefix++;
    }
    return 1;
}

// Parses an https:// URL into wide host, wide path and port. Only https is
// accepted; fragments are dropped, an empty path becomes "/".
static int npw_http_parse_url(const char* url, wchar_t* host_out, size_t host_cap,
                              wchar_t* path_out, size_t path_cap, INTERNET_PORT* port_out) {
    if (url == NULL || !npw_ascii_ci_prefix(url, "https://")) return 0;
    const char* auth = url + 8;
    if (*auth == 0) return 0;
    const char* auth_end = auth;
    while (*auth_end != 0 && *auth_end != '/' && *auth_end != '?' && *auth_end != '#') auth_end++;
    if (auth_end == auth) return 0;

    const char* host_end = auth_end;
    const char* colon = NULL;
    for (const char* p = auth; p < auth_end; p++) {
        if (*p == ':') {
            colon = p;
            break;
        }
    }
    INTERNET_PORT port = INTERNET_DEFAULT_HTTPS_PORT;
    if (colon != NULL) {
        host_end = colon;
        if (colon + 1 >= auth_end) return 0;
        unsigned long v = 0ul;
        for (const char* p = colon + 1; p < auth_end; p++) {
            if (*p < '0' || *p > '9') return 0;
            v = v * 10ul + (unsigned long)(*p - '0');
            if (v > 65535ul) return 0;
        }
        if (v == 0ul) return 0;
        port = (INTERNET_PORT)v;
    }
    size_t host_len = (size_t)(host_end - auth);
    if (host_len == 0 || host_len >= 256u || host_cap < 2u) return 0;
    int hw = MultiByteToWideChar(CP_UTF8, 0, auth, (int)host_len, host_out, (int)(host_cap - 1));
    if (hw <= 0) return 0;
    host_out[hw] = 0;

    const char* path = auth_end;
    const char* path_end = path;
    while (*path_end != 0 && *path_end != '#') path_end++;
    size_t path_len = (size_t)(path_end - path);
    if (path_len == 0) {
        if (path_cap < 2u) return 0;
        path_out[0] = L'/';
        path_out[1] = 0;
    } else if (path[0] == '?') {
        if (path_cap < 3u) return 0;
        path_out[0] = L'/';
        int pw = MultiByteToWideChar(CP_UTF8, 0, path, (int)path_len, path_out + 1, (int)(path_cap - 2));
        if (pw <= 0) return 0;
        path_out[1 + pw] = 0;
    } else {
        if (path_cap < 2u) return 0;
        int pw = MultiByteToWideChar(CP_UTF8, 0, path, (int)path_len, path_out, (int)(path_cap - 1));
        if (pw <= 0) return 0;
        path_out[pw] = 0;
    }
    if (port_out != NULL) *port_out = port;
    return 1;
}

// Copies and validates the UTF-8 URL bytes into a NUL-terminated buffer.
static int npw_http_prepare_url(const uint8_t* url, size_t url_len, char* out, size_t out_cap) {
    if (url == NULL || url_len == 0 || url_len >= out_cap) return 0;
    for (size_t i = 0; i < url_len; i++) {
        unsigned char c = (unsigned char)url[i];
        if (c <= 0x20 || c == 0x7f) return 0;
    }
    memcpy(out, url, url_len);
    out[url_len] = 0;
    wchar_t thost[256];
    wchar_t tpath[NPW_HTTP_PATH_MAX];
    INTERNET_PORT port = 0;
    return npw_http_parse_url(out, thost, 256, tpath, NPW_HTTP_PATH_MAX, &port);
}

// Stores a worker result into its slot unless the slot was reset or reused.
static void npw_http_finish(int kind, unsigned long long gen, int state, int status,
                            uint8_t* body, size_t len) {
    int consumed = 0;
    npw_http_lock();
    NpwHttpSlot* s = &g_npw_http[kind];
    if (s->gen == gen) {
        if (s->body != NULL) {
            HeapFree(GetProcessHeap(), 0, s->body);
            s->body = NULL;
        }
        if (state == 2) {
            s->body = body;
            s->len = len;
            s->status = status;
            s->state = 2;
            consumed = 1;
        } else {
            s->len = 0;
            s->status = 0;
            s->state = 3;
        }
    }
    npw_http_unlock();
    if (!consumed && body != NULL) {
        HeapFree(GetProcessHeap(), 0, body);
    }
}

static DWORD WINAPI npw_http_thread(LPVOID param) {
    NpwHttpJob* job = (NpwHttpJob*)param;
    wchar_t whost[256];
    wchar_t wpath[NPW_HTTP_PATH_MAX];
    INTERNET_PORT port = INTERNET_DEFAULT_HTTPS_PORT;
    if (!npw_http_parse_url(job->url, whost, 256, wpath, NPW_HTTP_PATH_MAX, &port)) {
        npw_http_finish(job->kind, job->gen, 3, 0, NULL, 0);
        HeapFree(GetProcessHeap(), 0, job);
        return 0;
    }

    HINTERNET hSession = NULL;
    HINTERNET hConnect = NULL;
    HINTERNET hRequest = NULL;
    DWORD status = 0;
    int got_status = 0;
    int read_ok = 0;
    uint8_t* body = NULL;
    size_t len = 0;

    hSession = WinHttpOpen(L"NanoPrayer-Blood/1.0", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                           WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (hSession == NULL) goto done;
    (void)WinHttpSetTimeouts(hSession, 4000, 4000, 6000, 8000);

    hConnect = WinHttpConnect(hSession, whost, port, 0);
    if (hConnect == NULL) goto done;

    hRequest = WinHttpOpenRequest(hConnect, L"GET", wpath, NULL, WINHTTP_NO_REFERER,
                                  WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);
    if (hRequest == NULL) goto done;

    {
        static const wchar_t headers[] =
            L"Accept: application/vnd.github+json\r\n"
            L"User-Agent: NanoPrayer-Blood\r\n";
        if (!WinHttpSendRequest(hRequest, headers, (DWORD)-1L, WINHTTP_NO_REQUEST_DATA, 0, 0, 0)) {
            goto done;
        }
    }

    if (!WinHttpReceiveResponse(hRequest, NULL)) goto done;

    {
        DWORD status_size = (DWORD)sizeof(status);
        if (!WinHttpQueryHeaders(hRequest, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                                 WINHTTP_HEADER_NAME_BY_INDEX, &status, &status_size,
                                 WINHTTP_NO_HEADER_INDEX)) {
            goto done;
        }
        got_status = 1;
    }

    read_ok = 1;
    {
        uint8_t chunk[16384];
        size_t cap = 0;
        for (;;) {
            if (len >= (size_t)NPW_HTTP_MAX_BODY) break;
            DWORD got = 0;
            if (!WinHttpReadData(hRequest, chunk, (DWORD)sizeof(chunk), &got)) {
                read_ok = 0;
                break;
            }
            if (got == 0) break;
            size_t take = (size_t)got;
            if (len + take > (size_t)NPW_HTTP_MAX_BODY) take = (size_t)NPW_HTTP_MAX_BODY - len;
            if (len + take > cap) {
                size_t newcap = (cap == 0u) ? 16384u : cap * 2u;
                while (newcap < len + take) newcap *= 2u;
                if (newcap > (size_t)NPW_HTTP_MAX_BODY) newcap = (size_t)NPW_HTTP_MAX_BODY;
                uint8_t* grown = (body == NULL)
                    ? (uint8_t*)HeapAlloc(GetProcessHeap(), 0, newcap)
                    : (uint8_t*)HeapReAlloc(GetProcessHeap(), 0, body, newcap);
                if (grown == NULL) {
                    read_ok = 0;
                    break;
                }
                body = grown;
                cap = newcap;
            }
            memcpy(body + len, chunk, take);
            len += take;
        }
    }

done:
    if (hRequest != NULL) WinHttpCloseHandle(hRequest);
    if (hConnect != NULL) WinHttpCloseHandle(hConnect);
    if (hSession != NULL) WinHttpCloseHandle(hSession);

    if (got_status && read_ok && status >= 100u && status <= 599u) {
        npw_http_finish(job->kind, job->gen, 2, (int)status, body, len);
        body = NULL;
    } else {
        npw_http_finish(job->kind, job->gen, 3, 0, NULL, 0);
    }
    if (body != NULL) HeapFree(GetProcessHeap(), 0, body);
    HeapFree(GetProcessHeap(), 0, job);
    return 0;
}

// Starts an asynchronous HTTPS GET for slot `kind` (0..2). Returns 1 when a
// worker thread was started, 0 when the kind/URL is invalid, the slot is busy,
// or thread creation failed. Invalid URLs leave the slot in state 3 (error).
int npw_http_start(int kind, const uint8_t* url, size_t url_len) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    char url_buf[NPW_HTTP_URL_MAX];
    int valid = npw_http_prepare_url(url, url_len, url_buf, NPW_HTTP_URL_MAX);

    npw_http_lock();
    NpwHttpSlot* s = &g_npw_http[kind];
    if (s->state == 1) {
        npw_http_unlock();
        return 0;
    }
    s->gen += 1ull;
    unsigned long long gen = s->gen;
    if (s->body != NULL) {
        HeapFree(GetProcessHeap(), 0, s->body);
        s->body = NULL;
    }
    s->len = 0;
    s->status = 0;
    if (!valid) {
        s->state = 3;
        npw_http_unlock();
        return 0;
    }
    NpwHttpJob* job = (NpwHttpJob*)HeapAlloc(GetProcessHeap(), 0, sizeof(NpwHttpJob));
    if (job == NULL) {
        s->state = 3;
        npw_http_unlock();
        return 0;
    }
    job->kind = kind;
    job->gen = gen;
    memcpy(job->url, url_buf, url_len + 1u);
    s->state = 1;
    npw_http_unlock();

    HANDLE th = CreateThread(NULL, 0, npw_http_thread, job, 0, NULL);
    if (th == NULL) {
        HeapFree(GetProcessHeap(), 0, job);
        npw_http_lock();
        if (s->gen == gen) {
            s->state = 3;
            s->status = 0;
        }
        npw_http_unlock();
        return 0;
    }
    CloseHandle(th);
    return 1;
}

// Slot state: 0 idle, 1 pending, 2 done, 3 error.
int npw_http_state(int kind) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    npw_http_lock();
    int v = g_npw_http[kind].state;
    npw_http_unlock();
    return v;
}

// HTTP status code of the last completed response, or 0.
int npw_http_status(int kind) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    npw_http_lock();
    int v = g_npw_http[kind].status;
    npw_http_unlock();
    return v;
}

// Body length in bytes of the last completed response.
int npw_http_len(int kind) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    npw_http_lock();
    size_t n = g_npw_http[kind].len;
    npw_http_unlock();
    if (n > (size_t)0x7FFFFFFF) n = (size_t)0x7FFFFFFF;
    return (int)n;
}

// Copies min(len, cap) body bytes into `buf` and returns the copied count.
// With buf == NULL or cap == 0, returns the full body length without copying.
int npw_http_read(int kind, uint8_t* buf, size_t cap) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    npw_http_lock();
    NpwHttpSlot* s = &g_npw_http[kind];
    size_t n = s->len;
    if (buf == NULL || cap == 0u) {
        npw_http_unlock();
        if (n > (size_t)0x7FFFFFFF) n = (size_t)0x7FFFFFFF;
        return (int)n;
    }
    if (n > cap) n = cap;
    if (n > 0u && s->body != NULL) memcpy(buf, s->body, n);
    npw_http_unlock();
    return (int)n;
}

// Clears the slot (state, status, body) and invalidates any in-flight worker.
int npw_http_reset(int kind) {
    if (kind < 0 || kind >= NPW_HTTP_KINDS) return 0;
    npw_http_lock();
    NpwHttpSlot* s = &g_npw_http[kind];
    s->gen += 1ull;
    if (s->body != NULL) {
        HeapFree(GetProcessHeap(), 0, s->body);
        s->body = NULL;
    }
    s->len = 0;
    s->status = 0;
    s->state = 0;
    npw_http_unlock();
    return 1;
}

// ---------------------------------------------------------------------------
// External URL launch
// ---------------------------------------------------------------------------

// Opens an http:// or https:// URL in the default browser. Returns 1 when
// ShellExecuteW succeeded, 0 for other schemes/keywords or launch failure.
int npw_open_url(const uint8_t* url, size_t url_len) {
    if (url == NULL || url_len == 0 || url_len >= 2048u) return 0;
    char tmp[2048];
    for (size_t i = 0; i < url_len; i++) {
        unsigned char c = (unsigned char)url[i];
        if (c <= 0x20 || c == 0x7f) return 0;
    }
    memcpy(tmp, url, url_len);
    tmp[url_len] = 0;
    if (!npw_ascii_ci_prefix(tmp, "http://") && !npw_ascii_ci_prefix(tmp, "https://")) {
        return 0;
    }
    const char* rest = npw_ascii_ci_prefix(tmp, "https://") ? tmp + 8 : tmp + 7;
    if (*rest == 0 || *rest == '/') return 0;

    wchar_t wurl[2048];
    if (npw_utf8_to_wide(url, url_len, wurl, 2048) <= 0) return 0;
    HINSTANCE r = ShellExecuteW(NULL, L"open", wurl, NULL, NULL, SW_SHOWNORMAL);
    return ((INT_PTR)r > 32) ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Native audio file picker
// ---------------------------------------------------------------------------

// Shows a modal Open dialog filtered to audio files. Writes the selected path
// as UTF-8 bytes into `out` and returns the byte count, or 0 on cancel/error.
int npw_pick_audio_file(uint8_t* out, size_t cap) {
    if (out == NULL || cap == 0u) return 0;
    wchar_t file[NPW_PATH_CHARS];
    file[0] = 0;
    OPENFILENAMEW ofn;
    memset(&ofn, 0, sizeof(ofn));
    ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = NULL;
    ofn.lpstrFilter =
        L"Audio Files (*.mp3;*.wav)\0*.mp3;*.wav\0All Files (*.*)\0*.*\0\0";
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file;
    ofn.nMaxFile = NPW_PATH_CHARS;
    ofn.lpstrTitle = L"Choose sound";
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if (!GetOpenFileNameW(&ofn)) return 0;
    size_t wlen = wcslen(file);
    if (wlen == 0u) return 0;
    if (wlen > (size_t)0x7FFFFFFF) return 0;
    int n = WideCharToMultiByte(CP_UTF8, 0, file, (int)wlen, (char*)out, (int)cap, NULL, NULL);
    if (n <= 0) return 0;
    return n;
}

// ---------------------------------------------------------------------------
// Shipped asset resolution (exe-relative, independent of argv[0] shape)
// ---------------------------------------------------------------------------

// Resolves `name` under the shipped assets folder: <exe>\assets\<name>,
// then <exe>\..\assets\<name>, then <cwd>\assets\<name>. Writes the UTF-8
// path into `out` and returns its byte count, or 0 when no candidate exists.
int npw_asset_resolve(const uint8_t* name, size_t name_len, uint8_t* out, size_t cap) {
    if (name == NULL || name_len == 0 || out == NULL || cap == 0u) return 0;
    wchar_t wname[512];
    if (npw_utf8_to_wide(name, name_len, wname, 512) <= 0) return 0;
    wchar_t path[NPW_PATH_CHARS];
    if (!npw_asset_path(wname, path, NPW_PATH_CHARS)) return 0;
    size_t wlen = wcslen(path);
    if (wlen == 0u || wlen > (size_t)0x7FFFFFFF) return 0;
    int n = WideCharToMultiByte(CP_UTF8, 0, path, (int)wlen, (char*)out, (int)cap, NULL, NULL);
    if (n <= 0) return 0;
    return n;
}

// ---------------------------------------------------------------------------
// Memory trimming
// ---------------------------------------------------------------------------

// Requests Windows to trim cold pages (D3D12 shader compiler, WIC, startup
// pages) from the process working set. Safe to call after initial render and
// when minimizing to the system tray.
int npw_trim_memory(void) {
    return SetProcessWorkingSetSize(GetCurrentProcess(), (SIZE_T)-1, (SIZE_T)-1) ? 1 : 0;
}

// NanoPrayer native Linux helper (Blood port).
//
// Self-contained C23 shim behind blood/app/native_win.blood (npw_* ABI):
//   - Audio playback via spawned system player (ffplay / paplay / pw-play / mpg123)
//   - Notifications via notify-send
//   - Async HTTPS GET via pthread + curl (fork/execvp, no shell)
//   - External URL launch via xdg-open
//   - Native file picker via zenity / kdialog
//   - PNG decoding via libpng (optional via __has_include)
//   - Autostart via ~/.config/autostart/nanoprayer.desktop
//   - Working-set trim via malloc_trim(0)

#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <malloc.h>
#include <pthread.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#if __has_include(<png.h>)
#include <png.h>
#define NPW_HAS_LIBPNG 1
#else
#define NPW_HAS_LIBPNG 0
#endif

#define NPW_PATH_CAP 4096
#define NPW_HTTP_SLOTS 3
#define NPW_HTTP_MAX_BODY (2u * 1024u * 1024u)

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

static int npw_file_exists(const char* path) {
    struct stat st;
    return path != NULL && path[0] != 0 && stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

static int npw_copy_utf8(const uint8_t* src, size_t len, char* dst, size_t cap) {
    if (dst == NULL || cap == 0) return 0;
    dst[0] = 0;
    if (src == NULL || len == 0) return 0;
    if (len >= cap) len = cap - 1;
    memcpy(dst, src, len);
    dst[len] = 0;
    return (int)len;
}

static int npw_exe_dir(char* out, size_t cap) {
    char buf[NPW_PATH_CAP];
    ssize_t n = readlink("/proc/self/exe", buf, sizeof(buf) - 1);
    if (n <= 0 || (size_t)n >= sizeof(buf)) return 0;
    buf[n] = 0;
    char* slash = strrchr(buf, '/');
    if (slash != NULL) *slash = 0;
    if (strlen(buf) + 1 > cap) return 0;
    strcpy(out, buf);
    return 1;
}

static int npw_ascii_ci_prefix(const char* s, const char* prefix) {
    while (*prefix) {
        if (tolower((unsigned char)*s) != tolower((unsigned char)*prefix)) return 0;
        s++;
        prefix++;
    }
    return 1;
}

static void npw_spawn_detached(char* const argv[]) {
    pid_t pid = fork();
    if (pid == 0) {
        int devnull = open("/dev/null", O_RDWR);
        if (devnull >= 0) {
            dup2(devnull, STDIN_FILENO);
            dup2(devnull, STDOUT_FILENO);
            dup2(devnull, STDERR_FILENO);
            if (devnull > 2) close(devnull);
        }
        execvp(argv[0], argv);
        _exit(127);
    }
}

// ---------------------------------------------------------------------------
// Audio playback (ffplay / pw-play / paplay / mpg123)
// ---------------------------------------------------------------------------

static pid_t g_audio_pid = -1;
static int g_audio_paused = 0;

static void npw_reap_audio(void) {
    if (g_audio_pid > 0) {
        int status = 0;
        pid_t r = waitpid(g_audio_pid, &status, WNOHANG);
        if (r == g_audio_pid || r < 0) {
            g_audio_pid = -1;
            g_audio_paused = 0;
        }
    }
}

int npw_stop_audio(void) {
    if (g_audio_pid > 0) {
        kill(g_audio_pid, SIGCONT);
        kill(g_audio_pid, SIGTERM);
        int status = 0;
        waitpid(g_audio_pid, &status, WNOHANG);
        g_audio_pid = -1;
    }
    g_audio_paused = 0;
    return 1;
}

int npw_play_file(const uint8_t* path, size_t path_len, int32_t volume_milli) {
    char fpath[NPW_PATH_CAP];
    if (npw_copy_utf8(path, path_len, fpath, sizeof(fpath)) <= 0) return 0;
    if (!npw_file_exists(fpath)) return 0;
    npw_stop_audio();

    int vol100 = volume_milli / 10;
    if (vol100 < 0) vol100 = 0;
    if (vol100 > 100) vol100 = 100;
    char vol_str[16];
    snprintf(vol_str, sizeof(vol_str), "%d", vol100);

    pid_t pid = fork();
    if (pid < 0) return 0;
    if (pid == 0) {
        int devnull = open("/dev/null", O_RDWR);
        if (devnull >= 0) {
            dup2(devnull, STDIN_FILENO);
            dup2(devnull, STDOUT_FILENO);
            dup2(devnull, STDERR_FILENO);
            if (devnull > 2) close(devnull);
        }
        char* ffplay_args[] = {"ffplay", "-nodisp", "-autoexit", "-loglevel", "quiet", "-volume", vol_str, fpath, NULL};
        execvp("ffplay", ffplay_args);
        char* pw_args[] = {"pw-play", fpath, NULL};
        execvp("pw-play", pw_args);
        char* pa_args[] = {"paplay", fpath, NULL};
        execvp("paplay", pa_args);
        char* mpg_args[] = {"mpg123", "-q", fpath, NULL};
        execvp("mpg123", mpg_args);
        _exit(127);
    }
    g_audio_pid = pid;
    g_audio_paused = 0;
    return 1;
}

int npw_pause_audio(void) {
    npw_reap_audio();
    if (g_audio_pid <= 0) return 0;
    if (kill(g_audio_pid, SIGSTOP) == 0) {
        g_audio_paused = 1;
        return 1;
    }
    return 0;
}

int npw_resume_audio(void) {
    npw_reap_audio();
    if (g_audio_pid <= 0) return 0;
    if (kill(g_audio_pid, SIGCONT) == 0) {
        g_audio_paused = 0;
        return 1;
    }
    return 0;
}

int npw_audio_paused(void) {
    npw_reap_audio();
    return (g_audio_pid > 0 && g_audio_paused) ? 1 : 0;
}

int npw_is_audio_playing(void) {
    npw_reap_audio();
    return (g_audio_pid > 0) ? 1 : 0;
}

int npw_beep(void) {
    return 1;
}

// ---------------------------------------------------------------------------
// Tray & notifications
// ---------------------------------------------------------------------------

int npw_tray_init(const uint8_t* title, size_t title_len, const uint8_t* tooltip, size_t tooltip_len) {
    (void)title; (void)title_len; (void)tooltip; (void)tooltip_len;
    return 0;
}

int npw_tray_set_tooltip(const uint8_t* tooltip, size_t tooltip_len) {
    (void)tooltip; (void)tooltip_len;
    return 0;
}

int npw_tray_poll(void) {
    return 0;
}

int npw_tray_remove(void) {
    return 0;
}

int npw_tray_set_muted(int32_t muted) {
    (void)muted;
    return 0;
}

int npw_tray_active(void) {
    return 0;
}

int npw_notify(const uint8_t* title, size_t title_len, const uint8_t* body, size_t body_len) {
    char t[512], b[2048];
    npw_copy_utf8(title, title_len, t, sizeof(t));
    npw_copy_utf8(body, body_len, b, sizeof(b));
    if (t[0] == 0) strcpy(t, "NanoPrayer");
    char* args[] = {"notify-send", "-a", "NanoPrayer", t, b, NULL};
    npw_spawn_detached(args);
    return 1;
}

// ---------------------------------------------------------------------------
// Autostart & CLI flags
// ---------------------------------------------------------------------------

static int npw_autostart_path(char* out, size_t cap) {
    const char* xdg = getenv("XDG_CONFIG_HOME");
    const char* home = getenv("HOME");
    if (xdg != NULL && xdg[0] != 0) {
        snprintf(out, cap, "%s/autostart/nanoprayer.desktop", xdg);
        return 1;
    }
    if (home != NULL && home[0] != 0) {
        snprintf(out, cap, "%s/.config/autostart/nanoprayer.desktop", home);
        return 1;
    }
    return 0;
}

int npw_set_autostart(const uint8_t* exe_path, size_t exe_len, int32_t enable) {
    char desktop[NPW_PATH_CAP];
    if (!npw_autostart_path(desktop, sizeof(desktop))) return 0;
    if (!enable) {
        unlink(desktop);
        return 1;
    }
    char exe[NPW_PATH_CAP];
    if (npw_copy_utf8(exe_path, exe_len, exe, sizeof(exe)) <= 0) return 0;
    char dir[NPW_PATH_CAP];
    strncpy(dir, desktop, sizeof(dir) - 1);
    dir[sizeof(dir) - 1] = 0;
    char* slash = strrchr(dir, '/');
    if (slash != NULL) {
        *slash = 0;
        mkdir(dir, 0755);
    }
    FILE* f = fopen(desktop, "wb");
    if (f == NULL) return 0;
    fprintf(f,
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=NanoPrayer\n"
        "Exec=\"%s\"\n"
        "X-GNOME-Autostart-enabled=true\n",
        exe);
    fclose(f);
    return 1;
}

int npw_set_autostart_self(int32_t enable) {
    char exe[NPW_PATH_CAP];
    ssize_t n = readlink("/proc/self/exe", exe, sizeof(exe) - 1);
    if (n <= 0 || (size_t)n >= sizeof(exe)) return 0;
    exe[n] = 0;
    return npw_set_autostart((const uint8_t*)exe, (size_t)n, enable);
}

int npw_has_arg(const uint8_t* arg, size_t arg_len) {
    char needle[256];
    if (npw_copy_utf8(arg, arg_len, needle, sizeof(needle)) <= 0) return 0;
    FILE* f = fopen("/proc/self/cmdline", "rb");
    if (f == NULL) return 0;
    char buf[4096];
    size_t n = fread(buf, 1, sizeof(buf) - 1, f);
    fclose(f);
    buf[n] = 0;
    size_t i = 0;
    while (i < n) {
        if (strcmp(buf + i, needle) == 0) return 1;
        i += strlen(buf + i) + 1;
    }
    return 0;
}

// ---------------------------------------------------------------------------
// Async HTTPS GET (pthread + curl)
// ---------------------------------------------------------------------------

typedef struct {
    pthread_mutex_t mu;
    int inited;
    int state; // 0=idle, 1=pending, 2=done, 3=error
    int status;
    uint8_t* body;
    size_t len;
    uint64_t gen;
} NpwHttpSlot;

static NpwHttpSlot g_http[NPW_HTTP_SLOTS];
static pthread_mutex_t g_http_init_mu = PTHREAD_MUTEX_INITIALIZER;

static void npw_http_ensure_init(void) {
    pthread_mutex_lock(&g_http_init_mu);
    for (int i = 0; i < NPW_HTTP_SLOTS; i++) {
        if (!g_http[i].inited) {
            pthread_mutex_init(&g_http[i].mu, NULL);
            g_http[i].inited = 1;
        }
    }
    pthread_mutex_unlock(&g_http_init_mu);
}

typedef struct {
    int kind;
    uint64_t gen;
    char url[2048];
} NpwHttpJob;

static void* npw_http_worker(void* arg) {
    NpwHttpJob* job = (NpwHttpJob*)arg;
    int pipefd[2];
    int ok = 0;
    int status_code = 0;
    uint8_t* buf = NULL;
    size_t len = 0;
    size_t cap = 0;

    if (pipe(pipefd) == 0) {
        pid_t pid = fork();
        if (pid == 0) {
            close(pipefd[0]);
            dup2(pipefd[1], STDOUT_FILENO);
            int devnull = open("/dev/null", O_WRONLY);
            if (devnull >= 0) {
                dup2(devnull, STDERR_FILENO);
                if (devnull > 2) close(devnull);
            }
            close(pipefd[1]);
            char* args[] = {"curl", "-fsSL", "--max-time", "15", "-A", "NanoPrayer", "-w", "\n%{http_code}", job->url, NULL};
            execvp("curl", args);
            _exit(127);
        } else if (pid > 0) {
            close(pipefd[1]);
            uint8_t tmp[4096];
            ssize_t r;
            while ((r = read(pipefd[0], tmp, sizeof(tmp))) > 0) {
                if (len + (size_t)r > NPW_HTTP_MAX_BODY) break;
                if (len + (size_t)r + 1 > cap) {
                    size_t ncap = cap == 0 ? 8192 : cap * 2;
                    while (ncap < len + (size_t)r + 1) ncap *= 2;
                    uint8_t* nb = (uint8_t*)realloc(buf, ncap);
                    if (nb == NULL) break;
                    buf = nb;
                    cap = ncap;
                }
                memcpy(buf + len, tmp, (size_t)r);
                len += (size_t)r;
            }
            close(pipefd[0]);
            int wstatus = 0;
            waitpid(pid, &wstatus, 0);
            if (WIFEXITED(wstatus) && WEXITSTATUS(wstatus) == 0 && buf != NULL && len > 0) {
                buf[len] = 0;
                char* nl = strrchr((char*)buf, '\n');
                if (nl != NULL) {
                    status_code = atoi(nl + 1);
                    len = (size_t)(nl - (char*)buf);
                    buf[len] = 0;
                    ok = (status_code > 0);
                }
            }
        } else {
            close(pipefd[0]);
            close(pipefd[1]);
        }
    }

    NpwHttpSlot* slot = &g_http[job->kind];
    pthread_mutex_lock(&slot->mu);
    if (slot->gen == job->gen) {
        free(slot->body);
        if (ok) {
            slot->body = buf;
            slot->len = len;
            slot->status = status_code;
            slot->state = 2;
            buf = NULL;
        } else {
            slot->body = NULL;
            slot->len = 0;
            slot->status = 0;
            slot->state = 3;
        }
    }
    pthread_mutex_unlock(&slot->mu);
    free(buf);
    free(job);
    return NULL;
}

int npw_http_start(int32_t kind, const uint8_t* url, size_t url_len) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
    if (url == NULL || url_len == 0 || url_len >= 2048) return 0;
    npw_http_ensure_init();

    NpwHttpJob* job = (NpwHttpJob*)calloc(1, sizeof(NpwHttpJob));
    if (job == NULL) return 0;
    memcpy(job->url, url, url_len);
    job->url[url_len] = 0;
    if (!npw_ascii_ci_prefix(job->url, "https://") && !npw_ascii_ci_prefix(job->url, "http://")) {
        free(job);
        return 0;
    }

    NpwHttpSlot* slot = &g_http[kind];
    pthread_mutex_lock(&slot->mu);
    slot->gen++;
    free(slot->body);
    slot->body = NULL;
    slot->len = 0;
    slot->status = 0;
    slot->state = 1;
    job->kind = kind;
    job->gen = slot->gen;
    pthread_mutex_unlock(&slot->mu);

    pthread_t th;
    if (pthread_create(&th, NULL, npw_http_worker, job) != 0) {
        free(job);
        pthread_mutex_lock(&slot->mu);
        slot->state = 3;
        pthread_mutex_unlock(&slot->mu);
        return 0;
    }
    pthread_detach(th);
    return 1;
}

int npw_http_state(int32_t kind) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
    npw_http_ensure_init();
    pthread_mutex_lock(&g_http[kind].mu);
    int st = g_http[kind].state;
    pthread_mutex_unlock(&g_http[kind].mu);
    return st;
}

int npw_http_status(int32_t kind) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
    npw_http_ensure_init();
    pthread_mutex_lock(&g_http[kind].mu);
    int code = g_http[kind].status;
    pthread_mutex_unlock(&g_http[kind].mu);
    return code;
}

int npw_http_len(int32_t kind) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
    npw_http_ensure_init();
    pthread_mutex_lock(&g_http[kind].mu);
    int n = (int)g_http[kind].len;
    pthread_mutex_unlock(&g_http[kind].mu);
    return n;
}

int npw_http_read(int32_t kind, uint8_t* buf, size_t cap) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS || buf == NULL || cap == 0) return 0;
    npw_http_ensure_init();
    pthread_mutex_lock(&g_http[kind].mu);
    size_t n = g_http[kind].len;
    if (n > cap) n = cap;
    if (n > 0 && g_http[kind].body != NULL) memcpy(buf, g_http[kind].body, n);
    pthread_mutex_unlock(&g_http[kind].mu);
    return (int)n;
}

int npw_http_reset(int32_t kind) {
    if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
    npw_http_ensure_init();
    pthread_mutex_lock(&g_http[kind].mu);
    g_http[kind].gen++;
    free(g_http[kind].body);
    g_http[kind].body = NULL;
    g_http[kind].len = 0;
    g_http[kind].status = 0;
    g_http[kind].state = 0;
    pthread_mutex_unlock(&g_http[kind].mu);
    return 1;
}

// ---------------------------------------------------------------------------
// External URL, file picker, theme, icons
// ---------------------------------------------------------------------------

int npw_open_url(const uint8_t* url, size_t url_len) {
    if (url == NULL || url_len == 0 || url_len >= 2048) return 0;
    char tmp[2048];
    for (size_t i = 0; i < url_len; i++) {
        if (url[i] <= 0x20 || url[i] == 0x7f) return 0;
    }
    memcpy(tmp, url, url_len);
    tmp[url_len] = 0;
    if (!npw_ascii_ci_prefix(tmp, "http://") && !npw_ascii_ci_prefix(tmp, "https://")) return 0;
    char* args[] = {"xdg-open", tmp, NULL};
    npw_spawn_detached(args);
    return 1;
}

int npw_pick_audio_file(uint8_t* out, size_t cap) {
    if (out == NULL || cap == 0) return 0;
    int pipefd[2];
    if (pipe(pipefd) != 0) return 0;
    pid_t pid = fork();
    if (pid == 0) {
        close(pipefd[0]);
        dup2(pipefd[1], STDOUT_FILENO);
        int devnull = open("/dev/null", O_WRONLY);
        if (devnull >= 0) {
            dup2(devnull, STDERR_FILENO);
            if (devnull > 2) close(devnull);
        }
        close(pipefd[1]);
        char* zargs[] = {"zenity", "--file-selection", "--title=Choose sound", "--file-filter=Audio files | *.mp3 *.wav", NULL};
        execvp("zenity", zargs);
        char* kargs[] = {"kdialog", "--getopenfilename", ".", "*.mp3 *.wav | Audio files", NULL};
        execvp("kdialog", kargs);
        _exit(127);
    }
    close(pipefd[1]);
    char buf[NPW_PATH_CAP];
    ssize_t n = read(pipefd[0], buf, sizeof(buf) - 1);
    close(pipefd[0]);
    int st = 0;
    if (pid > 0) waitpid(pid, &st, 0);
    if (n <= 0) return 0;
    while (n > 0 && (buf[n - 1] == '\n' || buf[n - 1] == '\r')) n--;
    if (n <= 0) return 0;
    if ((size_t)n > cap) n = (ssize_t)cap;
    memcpy(out, buf, (size_t)n);
    return (int)n;
}

int npw_prefers_light(void) {
    return 0; // Default dark on Linux unless overridden in app settings
}

int npw_apply_window_icons(void) {
    return 1;
}

// ---------------------------------------------------------------------------
// PNG decoding (optional libpng) & asset resolution
// ---------------------------------------------------------------------------

uint64_t npw_image_info(const uint8_t* path, size_t path_len) {
#if NPW_HAS_LIBPNG
    char fpath[NPW_PATH_CAP];
    if (npw_copy_utf8(path, path_len, fpath, sizeof(fpath)) <= 0) return 0;
    png_image img;
    memset(&img, 0, sizeof(img));
    img.version = PNG_IMAGE_VERSION;
    if (!png_image_begin_read_from_file(&img, fpath)) return 0;
    uint64_t w = (uint64_t)img.width;
    uint64_t h = (uint64_t)img.height;
    png_image_free(&img);
    return (w << 32) | (h & 0xffffffffull);
#else
    (void)path; (void)path_len;
    return 0;
#endif
}

int npw_image_pixels(const uint8_t* path, size_t path_len, uint8_t* out, size_t cap) {
#if NPW_HAS_LIBPNG
    if (out == NULL || cap == 0) return 0;
    char fpath[NPW_PATH_CAP];
    if (npw_copy_utf8(path, path_len, fpath, sizeof(fpath)) <= 0) return 0;
    png_image img;
    memset(&img, 0, sizeof(img));
    img.version = PNG_IMAGE_VERSION;
    if (!png_image_begin_read_from_file(&img, fpath)) return 0;
    img.format = PNG_FORMAT_RGBA;
    size_t need = PNG_IMAGE_SIZE(img);
    int ok = 0;
    if (need <= cap) {
        ok = png_image_finish_read(&img, NULL, out, 0, NULL) ? 1 : 0;
    } else {
        png_image_free(&img);
    }
    return ok;
#else
    (void)path; (void)path_len; (void)out; (void)cap;
    return 0;
#endif
}

int npw_asset_resolve(const uint8_t* name, size_t name_len, uint8_t* out, size_t cap) {
    if (name == NULL || name_len == 0 || out == NULL || cap == 0) return 0;
    char fname[512];
    if (npw_copy_utf8(name, name_len, fname, sizeof(fname)) <= 0) return 0;
    char dir[NPW_PATH_CAP];
    char cand[NPW_PATH_CAP];
    if (npw_exe_dir(dir, sizeof(dir))) {
        snprintf(cand, sizeof(cand), "%s/assets/%s", dir, fname);
        if (npw_file_exists(cand)) {
            size_t n = strlen(cand);
            if (n > cap) n = cap;
            memcpy(out, cand, n);
            return (int)n;
        }
        snprintf(cand, sizeof(cand), "%s/../share/nanoprayer/assets/%s", dir, fname);
        if (npw_file_exists(cand)) {
            size_t n = strlen(cand);
            if (n > cap) n = cap;
            memcpy(out, cand, n);
            return (int)n;
        }
        snprintf(cand, sizeof(cand), "%s/../assets/%s", dir, fname);
        if (npw_file_exists(cand)) {
            size_t n = strlen(cand);
            if (n > cap) n = cap;
            memcpy(out, cand, n);
            return (int)n;
        }
    }
    snprintf(cand, sizeof(cand), "assets/%s", fname);
    if (npw_file_exists(cand)) {
        size_t n = strlen(cand);
        if (n > cap) n = cap;
        memcpy(out, cand, n);
        return (int)n;
    }
    return 0;
}

int npw_trim_memory(void) {
    return malloc_trim(0) ? 1 : 0;
}

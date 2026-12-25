// NanoPrayer native macOS helper (Blood port).
//
// Self-contained Objective-C (ARC) shim behind blood/app/native_win.blood
// (npw_* ABI), using only Apple system frameworks:
//   - Audio playback via AVAudioPlayer (AVFoundation)
//   - Menu-bar tray icon via NSStatusBar / NSStatusItem (AppKit)
//   - Async HTTPS GET via NSURLSession (Foundation)
//   - Image decoding via CGImageSource (ImageIO + CoreGraphics)
//   - External URL launch via NSWorkspace
//   - Native file picker via NSOpenPanel
//   - Autostart via ~/Library/LaunchAgents/com.mozayed.nanoprayer.plist

#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <mach-o/dyld.h>
#import <pthread.h>
#import <stdint.h>
#import <string.h>

#define NPW_HTTP_SLOTS 3
#define NPW_HTTP_MAX_BODY (2u * 1024u * 1024u)

static NSString* npw_nsstring(const uint8_t* s, size_t len) {
    if (s == NULL || len == 0) return @"";
    NSString* str = [[NSString alloc] initWithBytes:s length:len encoding:NSUTF8StringEncoding];
    return str ?: @"";
}

// ---------------------------------------------------------------------------
// Audio (AVAudioPlayer)
// ---------------------------------------------------------------------------

static AVAudioPlayer* g_player = nil;
static int g_audio_paused = 0;

int npw_stop_audio(void) {
    @autoreleasepool {
        if (g_player != nil) {
            [g_player stop];
            g_player = nil;
        }
        g_audio_paused = 0;
        return 1;
    }
}

int npw_play_file(const uint8_t* path, size_t path_len, int32_t volume_milli) {
    @autoreleasepool {
        NSString* fpath = npw_nsstring(path, path_len);
        if (fpath.length == 0) return 0;
        NSURL* url = [NSURL fileURLWithPath:fpath];
        NSError* err = nil;
        AVAudioPlayer* p = [[AVAudioPlayer alloc] initWithContentsOfURL:url error:&err];
        if (p == nil || err != nil) return 0;
        float vol = (float)volume_milli / 1000.0f;
        if (vol < 0.0f) vol = 0.0f;
        if (vol > 1.0f) vol = 1.0f;
        p.volume = vol;
        [p prepareToPlay];
        if (![p play]) return 0;
        if (g_player != nil) [g_player stop];
        g_player = p;
        g_audio_paused = 0;
        return 1;
    }
}

int npw_pause_audio(void) {
    @autoreleasepool {
        if (g_player != nil && g_player.isPlaying) {
            [g_player pause];
            g_audio_paused = 1;
            return 1;
        }
        return 0;
    }
}

int npw_resume_audio(void) {
    @autoreleasepool {
        if (g_player != nil && g_audio_paused) {
            if ([g_player play]) {
                g_audio_paused = 0;
                return 1;
            }
        }
        return 0;
    }
}

int npw_audio_paused(void) {
    return (g_player != nil && g_audio_paused) ? 1 : 0;
}

int npw_is_audio_playing(void) {
    @autoreleasepool {
        if (g_player == nil) return 0;
        if (g_player.isPlaying) return 1;
        if (g_audio_paused) return 1;
        g_player = nil;
        return 0;
    }
}

int npw_beep(void) {
    NSBeep();
    return 1;
}

// ---------------------------------------------------------------------------
// Tray (NSStatusItem) & Notifications
// ---------------------------------------------------------------------------

static int g_tray_events[16];
static int g_tray_head = 0;
static int g_tray_tail = 0;
static NSStatusItem* g_status_item = nil;
static NSMenuItem* g_mute_item = nil;

static void npw_tray_push(int ev) {
    int next = (g_tray_tail + 1) % 16;
    if (next != g_tray_head) {
        g_tray_events[g_tray_tail] = ev;
        g_tray_tail = next;
    }
}

@interface NpwTrayTarget : NSObject
- (void)onShow:(id)sender;
- (void)onMute:(id)sender;
- (void)onQuit:(id)sender;
@end

@implementation NpwTrayTarget
- (void)onShow:(id)sender { (void)sender; npw_tray_push(1); }
- (void)onMute:(id)sender { (void)sender; npw_tray_push(3); }
- (void)onQuit:(id)sender { (void)sender; npw_tray_push(2); }
@end

static NpwTrayTarget* g_tray_target = nil;

int npw_tray_init(const uint8_t* title, size_t title_len, const uint8_t* tooltip, size_t tooltip_len) {
    @autoreleasepool {
        (void)title; (void)title_len;
        if (g_status_item != nil) return 1;
        g_tray_target = [[NpwTrayTarget alloc] init];
        g_status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        if (g_status_item == nil) return 0;
        g_status_item.button.title = @"🕌";
        g_status_item.button.toolTip = npw_nsstring(tooltip, tooltip_len);
        NSMenu* menu = [[NSMenu alloc] init];
        NSMenuItem* showItem = [[NSMenuItem alloc] initWithTitle:@"Open NanoPrayer" action:@selector(onShow:) keyEquivalent:@""];
        showItem.target = g_tray_target;
        [menu addItem:showItem];
        g_mute_item = [[NSMenuItem alloc] initWithTitle:@"Mute" action:@selector(onMute:) keyEquivalent:@""];
        g_mute_item.target = g_tray_target;
        [menu addItem:g_mute_item];
        [menu addItem:[NSMenuItem separatorItem]];
        NSMenuItem* quitItem = [[NSMenuItem alloc] initWithTitle:@"Quit" action:@selector(onQuit:) keyEquivalent:@""];
        quitItem.target = g_tray_target;
        [menu addItem:quitItem];
        g_status_item.menu = menu;
        return 1;
    }
}

int npw_tray_set_tooltip(const uint8_t* tooltip, size_t tooltip_len) {
    @autoreleasepool {
        if (g_status_item == nil) return 0;
        g_status_item.button.toolTip = npw_nsstring(tooltip, tooltip_len);
        return 1;
    }
}

int npw_tray_poll(void) {
    if (g_tray_head == g_tray_tail) return 0;
    int ev = g_tray_events[g_tray_head];
    g_tray_head = (g_tray_head + 1) % 16;
    return ev;
}

int npw_tray_remove(void) {
    @autoreleasepool {
        if (g_status_item != nil) {
            [[NSStatusBar systemStatusBar] removeStatusItem:g_status_item];
            g_status_item = nil;
            g_mute_item = nil;
        }
        return 1;
    }
}

int npw_tray_set_muted(int32_t muted) {
    @autoreleasepool {
        if (g_mute_item != nil) {
            g_mute_item.title = muted ? @"Unmute" : @"Mute";
        }
        return 1;
    }
}

int npw_tray_active(void) {
    return g_status_item != nil ? 1 : 0;
}

int npw_notify(const uint8_t* title, size_t title_len, const uint8_t* body, size_t body_len) {
    @autoreleasepool {
        NSString* t = npw_nsstring(title, title_len);
        NSString* b = npw_nsstring(body, body_len);
        NSString* escT = [t stringByReplacingOccurrencesOfString:@"\"" withString:@"\\\""];
        NSString* escB = [b stringByReplacingOccurrencesOfString:@"\"" withString:@"\\\""];
        NSString* script = [NSString stringWithFormat:@"display notification \"%@\" with title \"%@\"", escB, escT];
        NSTask* task = [[NSTask alloc] init];
        task.executableURL = [NSURL fileURLWithPath:@"/usr/bin/osascript"];
        task.arguments = @[@"-e", script];
        NSError* err = nil;
        return [task launchAndReturnError:&err] ? 1 : 0;
    }
}

// ---------------------------------------------------------------------------
// Autostart & CLI flags
// ---------------------------------------------------------------------------

int npw_set_autostart(const uint8_t* exe_path, size_t exe_len, int32_t enable) {
    @autoreleasepool {
        NSString* plistPath = [NSHomeDirectory() stringByAppendingPathComponent:@"Library/LaunchAgents/com.mozayed.nanoprayer.plist"];
        NSFileManager* fm = [NSFileManager defaultManager];
        if (!enable) {
            [fm removeItemAtPath:plistPath error:nil];
            return 1;
        }
        NSString* exe = npw_nsstring(exe_path, exe_len);
        if (exe.length == 0) return 0;
        [fm createDirectoryAtPath:[plistPath stringByDeletingLastPathComponent] withIntermediateDirectories:YES attributes:nil error:nil];
        NSDictionary* dict = @{
            @"Label": @"com.mozayed.nanoprayer",
            @"ProgramArguments": @[exe],
            @"RunAtLoad": @YES
        };
        return [dict writeToFile:plistPath atomically:YES] ? 1 : 0;
    }
}

int npw_set_autostart_self(int32_t enable) {
    char buf[4096];
    uint32_t sz = sizeof(buf);
    if (_NSGetExecutablePath(buf, &sz) != 0) return 0;
    return npw_set_autostart((const uint8_t*)buf, strlen(buf), enable);
}

int npw_has_arg(const uint8_t* arg, size_t arg_len) {
    @autoreleasepool {
        NSString* needle = npw_nsstring(arg, arg_len);
        for (NSString* a in [[NSProcessInfo processInfo] arguments]) {
            if ([a isEqualToString:needle]) return 1;
        }
        return 0;
    }
}

// ---------------------------------------------------------------------------
// Async HTTPS GET (NSURLSession)
// ---------------------------------------------------------------------------

typedef struct {
    pthread_mutex_t mu;
    int inited;
    int state;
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

int npw_http_start(int32_t kind, const uint8_t* url, size_t url_len) {
    @autoreleasepool {
        if (kind < 0 || kind >= NPW_HTTP_SLOTS) return 0;
        npw_http_ensure_init();
        NSString* urlStr = npw_nsstring(url, url_len);
        NSURL* nsurl = [NSURL URLWithString:urlStr];
        if (nsurl == nil) return 0;

        NpwHttpSlot* slot = &g_http[kind];
        pthread_mutex_lock(&slot->mu);
        slot->gen++;
        uint64_t gen = slot->gen;
        free(slot->body);
        slot->body = NULL;
        slot->len = 0;
        slot->status = 0;
        slot->state = 1;
        pthread_mutex_unlock(&slot->mu);

        NSMutableURLRequest* req = [NSMutableURLRequest requestWithURL:nsurl];
        [req setValue:@"NanoPrayer" forHTTPHeaderField:@"User-Agent"];
        req.timeoutInterval = 15.0;

        NSURLSessionDataTask* task = [[NSURLSession sharedSession] dataTaskWithRequest:req completionHandler:^(NSData* data, NSURLResponse* response, NSError* error) {
            int code = 0;
            if ([response isKindOfClass:[NSHTTPURLResponse class]]) {
                code = (int)[(NSHTTPURLResponse*)response statusCode];
            }
            pthread_mutex_lock(&slot->mu);
            if (slot->gen == gen) {
                free(slot->body);
                if (error == nil && data != nil) {
                    size_t n = data.length;
                    if (n > NPW_HTTP_MAX_BODY) n = NPW_HTTP_MAX_BODY;
                    slot->body = (uint8_t*)malloc(n + 1);
                    if (slot->body != NULL) {
                        memcpy(slot->body, data.bytes, n);
                        slot->body[n] = 0;
                        slot->len = n;
                        slot->status = code;
                        slot->state = 2;
                    } else {
                        slot->len = 0;
                        slot->status = 0;
                        slot->state = 3;
                    }
                } else {
                    slot->body = NULL;
                    slot->len = 0;
                    slot->status = code;
                    slot->state = 3;
                }
            }
            pthread_mutex_unlock(&slot->mu);
        }];
        [task resume];
        return 1;
    }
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
    @autoreleasepool {
        NSString* s = npw_nsstring(url, url_len);
        NSURL* u = [NSURL URLWithString:s];
        if (u == nil) return 0;
        NSString* scheme = u.scheme.lowercaseString;
        if (![scheme isEqualToString:@"http"] && ![scheme isEqualToString:@"https"]) return 0;
        return [[NSWorkspace sharedWorkspace] openURL:u] ? 1 : 0;
    }
}

int npw_pick_audio_file(uint8_t* out, size_t cap) {
    @autoreleasepool {
        if (out == NULL || cap == 0) return 0;
        NSOpenPanel* panel = [NSOpenPanel openPanel];
        panel.canChooseFiles = YES;
        panel.canChooseDirectories = NO;
        panel.allowsMultipleSelection = NO;
        panel.allowedContentTypes = @[UTTypeMP3, UTTypeWAV];
        if ([panel runModal] != NSModalResponseOK) return 0;
        NSString* path = panel.URL.path;
        if (path == nil) return 0;
        const char* utf8 = path.UTF8String;
        if (utf8 == NULL) return 0;
        size_t n = strlen(utf8);
        if (n > cap) n = cap;
        memcpy(out, utf8, n);
        return (int)n;
    }
}

int npw_prefers_light(void) {
    @autoreleasepool {
        NSAppearance* app = NSApp.effectiveAppearance;
        NSAppearanceName best = [app bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
        return [best isEqualToString:NSAppearanceNameAqua] ? 1 : 0;
    }
}

int npw_apply_window_icons(void) {
    return 1;
}

// ---------------------------------------------------------------------------
// Image decoding (ImageIO + CoreGraphics) & Asset resolution
// ---------------------------------------------------------------------------

uint64_t npw_image_info(const uint8_t* path, size_t path_len) {
    @autoreleasepool {
        NSString* fpath = npw_nsstring(path, path_len);
        if (fpath.length == 0) return 0;
        NSURL* url = [NSURL fileURLWithPath:fpath];
        CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (src == NULL) return 0;
        CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, NULL);
        CFRelease(src);
        if (img == NULL) return 0;
        uint64_t w = (uint64_t)CGImageGetWidth(img);
        uint64_t h = (uint64_t)CGImageGetHeight(img);
        CGImageRelease(img);
        return (w << 32) | (h & 0xffffffffull);
    }
}

int npw_image_pixels(const uint8_t* path, size_t path_len, uint8_t* out, size_t cap) {
    @autoreleasepool {
        if (out == NULL || cap == 0) return 0;
        NSString* fpath = npw_nsstring(path, path_len);
        if (fpath.length == 0) return 0;
        NSURL* url = [NSURL fileURLWithPath:fpath];
        CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (src == NULL) return 0;
        CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, NULL);
        CFRelease(src);
        if (img == NULL) return 0;
        size_t w = CGImageGetWidth(img);
        size_t h = CGImageGetHeight(img);
        size_t need = w * h * 4;
        if (need == 0 || need > cap) {
            CGImageRelease(img);
            return 0;
        }
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(out, w, h, 8, w * 4, cs, kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(cs);
        if (ctx == NULL) {
            CGImageRelease(img);
            return 0;
        }
        CGContextDrawImage(ctx, CGRectMake(0, 0, (CGFloat)w, (CGFloat)h), img);
        CGContextRelease(ctx);
        CGImageRelease(img);
        return 1;
    }
}

int npw_asset_resolve(const uint8_t* name, size_t name_len, uint8_t* out, size_t cap) {
    @autoreleasepool {
        if (name == NULL || name_len == 0 || out == NULL || cap == 0) return 0;
        NSString* fname = npw_nsstring(name, name_len);
        NSFileManager* fm = [NSFileManager defaultManager];
        NSMutableArray<NSString*>* cands = [NSMutableArray array];

        NSString* resPath = [[NSBundle mainBundle] resourcePath];
        if (resPath != nil) {
            [cands addObject:[resPath stringByAppendingPathComponent:fname]];
            [cands addObject:[[resPath stringByAppendingPathComponent:@"assets"] stringByAppendingPathComponent:fname]];
        }
        char exeBuf[4096];
        uint32_t sz = sizeof(exeBuf);
        if (_NSGetExecutablePath(exeBuf, &sz) == 0) {
            NSString* exeDir = [[NSString stringWithUTF8String:exeBuf] stringByDeletingLastPathComponent];
            [cands addObject:[[exeDir stringByAppendingPathComponent:@"../Resources"] stringByAppendingPathComponent:fname]];
            [cands addObject:[[exeDir stringByAppendingPathComponent:@"assets"] stringByAppendingPathComponent:fname]];
            [cands addObject:[[exeDir stringByAppendingPathComponent:@"../assets"] stringByAppendingPathComponent:fname]];
        }
        [cands addObject:[@"assets" stringByAppendingPathComponent:fname]];

        for (NSString* p in cands) {
            if ([fm fileExistsAtPath:p]) {
                const char* utf8 = p.UTF8String;
                if (utf8 != NULL) {
                    size_t n = strlen(utf8);
                    if (n > cap) n = cap;
                    memcpy(out, utf8, n);
                    return (int)n;
                }
            }
        }
        return 0;
    }
}

int npw_trim_memory(void) {
    return 1;
}

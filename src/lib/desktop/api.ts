export type UnlistenFn = () => void;

interface VisibilityEvent {
  visible: boolean;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invoke<T = unknown>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/api/core");
    return mod.invoke<T>(command, args);
  }

  throw new Error(`Desktop runtime not available for invoke(${command})`);
}

export async function listen<T = unknown>(
  event: string,
  handler: (event: { payload: T }) => void,
): Promise<UnlistenFn> {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/api/event");
    return mod.listen<T>(event, handler);
  }

  return () => {};
}

interface DesktopWindow {
  hide: () => Promise<void>;
  show: () => Promise<void>;
  isVisible: () => Promise<boolean>;
  onVisibilityChanged: (cb: (event: VisibilityEvent) => void) => Promise<UnlistenFn>;
}

export function getCurrentWindow(): DesktopWindow {
  if (isTauriRuntime()) {
    return {
      hide: async () => {
        await invoke("hide_main_window");
      },
      show: async () => {
        await invoke("show_main_window");
      },
      isVisible: async () => {
        const window = (await import("@tauri-apps/api/window")).getCurrentWindow();
        return (await window.isVisible()) && !(await window.isMinimized());
      },
      onVisibilityChanged: async (cb: (event: VisibilityEvent) => void): Promise<UnlistenFn> => {
        return listen<VisibilityEvent>("np-window-visibility", (event) => {
          cb(event.payload);
        });
      },
    };
  }

  return {
    hide: async () => {},
    show: async () => {},
    isVisible: async () => true,
    onVisibilityChanged: async () => () => {},
  };
}

export async function checkForUpdates() {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/plugin-updater");
    return mod.check();
  }

  return null;
}

export async function openDialog() {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/plugin-dialog");
    return mod.open({
      multiple: false,
      filters: [{ name: "Audio Files", extensions: ["mp3", "wav", "ogg"] }],
    });
  }

  return null;
}

export async function setAutostart(enabled: boolean): Promise<void> {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/plugin-autostart");
    if (enabled) {
      await mod.enable();
    } else {
      await mod.disable();
    }
    return;
  }
}

export async function getAppVersion(): Promise<string> {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/api/app");
    return mod.getVersion();
  }

  return "0.0.0";
}

export async function openExternal(url: string): Promise<void> {
  if (isTauriRuntime()) {
    const mod = await import("@tauri-apps/plugin-shell");
    await mod.open(url);
    return;
  }

  window.open(url, "_blank", "noopener,noreferrer");
}

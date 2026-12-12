<script lang="ts">
  import "../app.css";
  import { page } from "$app/stores";
  import { onMount } from "svelte";
  import { language, palette, syncDesktopConfig, t, theme, visualMode } from "$lib/stores";
  import { languageDirection } from "$lib/locales";
  import type { Message } from "$lib/messages";
  import type { AppConfig } from "$lib/types";
  import {
    invoke,
    checkForUpdates,
    isTauriRuntime,
    getCurrentWindow,
  } from "$lib/desktop/api";
  import PrayerAlert from "$lib/components/PrayerAlert.svelte";

  let { children } = $props();
  let globalError = $state<string | null>(null);
  let themeSaving = $state(false);

  const navItems: { href: string; label: Message; icon: string }[] = [
    {
      href: "/",
      label: "today",
      icon: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z M12 7v5l3 2",
    },
    {
      href: "/schedule",
      label: "calendar",
      icon: "M6 5h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z M8 3v4 M16 3v4 M4 11h16",
    },
    {
      href: "/agenda",
      label: "agenda",
      icon: "M7 3h10v4H7z M7 5H4v16h16V5h-3 M8 11h8 M8 16h8",
    },
    {
      href: "/statistics",
      label: "stats",
      icon: "M5 20v-6 M12 20V8 M19 20V10 M3 20h18",
    },
    {
      href: "/settings",
      label: "settings",
      icon: "M4 8h7 M15 8h5 M4 16h1 M9 16h11 M15 8a2 2 0 1 0-4 0 2 2 0 0 0 4 0Z M9 16a2 2 0 1 0-4 0 2 2 0 0 0 4 0Z",
    },
    {
      href: "/about",
      label: "about",
      icon: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z M12 11v5 M12 8h.01",
    },
  ];

  function isActive(href: string, pathname: string): boolean {
    return href === "/" ? pathname === "/" : pathname.startsWith(href);
  }

  const themeIcons: Record<"system" | "light" | "dark", string> = {
    system: "M4 4h16v11H4Z M9 19h6 M12 15v4",
    light: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z M12 2v2 M12 20v2 M4.9 4.9l1.4 1.4 M17.7 17.7l1.4 1.4 M2 12h2 M20 12h2 M4.9 19.1l1.4-1.4 M17.7 6.3l1.4-1.4",
    dark: "M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8Z",
  };
  const themeOrder: Array<"system" | "light" | "dark"> = [
    "system",
    "light",
    "dark",
  ];

  async function cycleTheme() {
    if (themeSaving) return;
    const next = themeOrder[(themeOrder.indexOf($theme) + 1) % themeOrder.length];
    themeSaving = true;
    try {
      const cfg = await invoke<AppConfig>("get_config");
      const config = { ...cfg, appearance: { ...cfg.appearance, theme: next } };
      const saved = await invoke<AppConfig>("save_config", { config, baseline: cfg });
      theme.set(saved.appearance.theme);
    } catch (e) {
      console.error("Failed to persist theme:", e);
    } finally {
      themeSaving = false;
    }
  }

  function applyIdle(idle: boolean) {
    if (typeof document === "undefined") return;
    document.documentElement.dataset.idle = idle ? "true" : "false";
  }

  async function loadConfig() {
    try {
      const cfg = await invoke<AppConfig>("get_config");
      syncDesktopConfig(cfg);
      if (cfg.advanced.auto_update_check) {
        void checkForUpdates().catch((e) => console.warn("Update check failed:", e));
      }
    } catch (e) {
      console.error("Failed to load config:", e);
    }
  }

  onMount(() => {
    const handleError = (event: ErrorEvent) => {
      globalError = event.message + "\n" + (event.error?.stack || "");
    };
    const handleRejection = (event: PromiseRejectionEvent) => {
      globalError = "Unhandled Promise Rejection: " + String(event.reason);
    };

    window.addEventListener("error", handleError);
    window.addEventListener("unhandledrejection", handleRejection);

    const isDesktop = isTauriRuntime();

    let unlistenVisibility: (() => void) | undefined;
    let isWindowVisible = true;
    let disposed = false;

    const handleDocumentVisibility = () => {
      const pageVisible = document.visibilityState === "visible";
      applyIdle(!pageVisible || !isWindowVisible);
    };
    document.addEventListener("visibilitychange", handleDocumentVisibility);

    if (isDesktop) {
      void loadConfig();
      void (async () => {
        const win = getCurrentWindow();
        const unlisten = await win.onVisibilityChanged((event) => {
          isWindowVisible = event.visible;
          handleDocumentVisibility();
        });
        if (disposed) {
          unlisten();
          return;
        }
        unlistenVisibility = unlisten;
        isWindowVisible = await win.isVisible();
        if (!disposed) handleDocumentVisibility();
      })().catch((e) => console.warn("Window visibility unavailable:", e));
    }

    return () => {
      disposed = true;
      window.removeEventListener("error", handleError);
      window.removeEventListener("unhandledrejection", handleRejection);
      document.removeEventListener("visibilitychange", handleDocumentVisibility);
      unlistenVisibility?.();
    };
  });

  // Handle theme class on transition; system mode follows the OS live.
  $effect(() => {
    if (typeof document !== "undefined") {
      const root = document.documentElement;
      if ($theme === "light" || $theme === "dark") {
        root.classList.toggle("light", $theme === "light");
      } else {
        const media = window.matchMedia("(prefers-color-scheme: dark)");
        const applySystemTheme = () => {
          root.classList.toggle("light", !media.matches);
        };
        applySystemTheme();
        media.addEventListener("change", applySystemTheme);
        return () => media.removeEventListener("change", applySystemTheme);
      }
    }
  });

  $effect(() => {
    const root = document.documentElement;
    root.lang = $language;
    root.dir = languageDirection($language);
  });

  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty("--accent-source", $palette.accent);
    root.style.setProperty("--gradient-start", $palette.gradient.start_color);
    root.style.setProperty("--gradient-end", $palette.gradient.end_color);
    root.dataset.gradient = String($palette.gradient.enabled);
  });

  $effect(() => {
    if (typeof document === "undefined") return;
    const reduced =
      window.matchMedia("(prefers-reduced-transparency: reduce)").matches ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    document.documentElement.dataset.visual = reduced
      ? "performance"
      : $visualMode;
  });
</script>

{#if globalError}
  <div
    class="fixed inset-0 z-[9999] bg-black/95 text-red-500 p-8 overflow-auto font-mono text-sm flex flex-col items-center justify-center"
  >
    <div
      class="glass-card bg-red-900/20 border border-red-500 p-6 rounded-2xl max-w-2xl w-full"
    >
      <h1 class="text-2xl font-bold mb-4 text-red-400">Application Error</h1>
      <pre
        class="whitespace-pre-wrap break-words bg-black/50 p-4 rounded-lg mb-4 text-xs md:text-sm">{globalError}</pre>
      <button
        onclick={() => window.location.reload()}
        class="bg-red-600 hover:bg-red-500 text-white px-6 py-2 rounded-lg font-medium transition shadow-lg shadow-red-900/20 w-full"
      >
        Reload App
      </button>
    </div>
  </div>
{:else}
  <div class="app-shell">
    <a class="skip-link" href="#app-content">Skip to content</a>
    <header class="app-chrome">
      <a class="app-brand" href="/" aria-label="NanoPrayer home">
        <svg width="29" height="32" viewBox="0 0 30 34" fill="currentColor" aria-hidden="true">
          <path d="M2 31V17Q2 10 15 2q13 8 13 15v14h-7v-9q0-4-6-8-6 4-6 8v9Z" />
          <path d="M12 31v-8q0-2 3-5 3 3 3 5v8Z" opacity=".62" />
        </svg>
        <span>NanoPrayer</span>
      </a>

      <nav class="app-nav" aria-label="Main navigation">
        {#each navItems as item (item.href)}
          {@const active = isActive(item.href, $page.url.pathname)}
          <a href={item.href} class="nav-link" aria-current={active ? "page" : undefined} aria-label={$t(item.label)} title={$t(item.label)}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d={item.icon} />
            </svg>
            <span>{$t(item.label)}</span>
          </a>
        {/each}
      </nav>

      <button type="button" class="nav-link theme-button" onclick={cycleTheme} disabled={themeSaving} title={$t("theme") + ": " + $t($theme)} aria-label={$t("theme") + ": " + $t($theme)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d={themeIcons[$theme]} />
        </svg>
        <span>{$t("theme")} · {$t($theme)}</span>
      </button>
    </header>

    <main id="app-content" class="app-content" tabindex="-1">
      {@render children()}
    </main>

    <PrayerAlert />
  </div>
{/if}

<style>
  .app-shell {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
    min-width: 0;
    overflow: hidden;
  }

  .app-chrome {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-width: 0;
    padding: 0.5rem 0.75rem;
    background: var(--surface-bg);
    border-bottom: 1px solid var(--hairline);
  }

  .app-brand {
    display: none;
    align-items: center;
    gap: 0.625rem;
    font-weight: 700;
    font-size: 1.12rem;
    letter-spacing: -.025em;
    padding: 0.625rem;
  }

  .app-brand svg {
    color: var(--accent);
    flex-shrink: 0;
  }

  .app-nav {
    display: flex;
    flex: 1;
    gap: 0.25rem;
    justify-content: center;
    flex-wrap: wrap;
  }

  .app-content {
    min-width: 0;
    min-height: 0;
    overflow: auto;
    padding: clamp(0.75rem, 2vw, 1.75rem);
  }

  .nav-link {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: 2.75rem;
    padding: 0.375rem 0.625rem;
    border-radius: 0.625rem;
    color: var(--text-muted);
    font-size: 0.875rem;
    white-space: nowrap;
    transition: color 150ms ease, background-color 150ms ease;
  }

  .nav-link svg { flex-shrink: 0; }
  .nav-link:hover { color: var(--text-main); background: var(--surface-raised); }

  .nav-link[aria-current="page"] {
    color: var(--accent);
    background: var(--accent-soft);
    font-weight: 650;
  }

  .theme-button { cursor: pointer; }
  .theme-button:disabled { cursor: wait; }

  .skip-link {
    position: absolute;
    z-index: 100;
    inset-block-start: 0.5rem;
    inset-inline-start: 0.5rem;
    padding: 0.5rem 0.75rem;
    background: var(--accent);
    color: var(--on-accent);
    transform: translateY(-150%);
  }

  .skip-link:focus { transform: none; }

  @media (max-width: 49rem) {
    .nav-link span { display: none; }
    .app-chrome, .app-nav { gap: .125rem; }
    .nav-link { padding-inline: .55rem; }
  }

  @media (min-width: 60rem) {
    .app-shell {
      grid-template-columns: clamp(11.75rem, 17vw, 14rem) minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr);
    }

    .app-chrome {
      flex-direction: column;
      align-items: stretch;
      padding: 1.125rem 0.75rem;
      border-bottom: 0;
      border-inline-end: 1px solid var(--hairline);
      overflow: auto;
    }

    .app-brand { display: flex; margin-bottom: 1.375rem; }
    .app-nav a:nth-child(5) { margin-block-start: 1rem; }
    .nav-link span { white-space: normal; overflow-wrap: anywhere; }
    .theme-button { border: 1px solid var(--hairline); }
    .app-content {
      padding-inline: clamp(1.5rem, 3.2vw, 3.5rem);
      padding-block: clamp(1rem, 10vh - 2.75rem, 3.5rem);
    }
    .app-nav { flex-direction: column; justify-content: start; flex-wrap: nowrap; }
    .nav-link { padding-inline: 0.75rem; }
  }
</style>

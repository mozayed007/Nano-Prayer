<script lang="ts">
  import { invoke, listen, type UnlistenFn } from "$lib/desktop/api";
  import { onMount } from "svelte";

  interface PrayerAlertPayload {
    prayer: string;
    alert_type: string;
    title: string;
    body: string;
  }

  let alert = $state<PrayerAlertPayload | null>(null);
  let visible = $state(false);
  let dismissing = $state(false);

  // Non-reactive state for cleanup functions and timers
  let unlistenAlert: UnlistenFn | undefined;
  let unlistenDismissed: UnlistenFn | undefined;
  let autoDismissTimer: ReturnType<typeof setTimeout> | undefined;
  let visibilityHandler: (() => void) | undefined;

  function clearAutoDismissTimer() {
    if (autoDismissTimer) {
      clearTimeout(autoDismissTimer);
      autoDismissTimer = undefined;
    }
  }

  function handleVisibilityChange() {
    if (document.hidden && visible && alert?.alert_type !== "on_time") {
      // Window hidden - clear the auto-dismiss timer to pause it
      clearAutoDismissTimer();
    } else if (!document.hidden && visible && alert?.alert_type !== "on_time") {
      // Window visible again - restart auto-dismiss timer
      startAutoDismissTimer();
    }
  }

  function startAutoDismissTimer() {
    clearAutoDismissTimer();
    autoDismissTimer = setTimeout(() => {
      if (!document.hidden) {
        visible = false;
      }
    }, 60000);
  }

  onMount(() => {
    void listen<PrayerAlertPayload>("prayer-alert", (event) => {
      alert = event.payload;
      visible = true;

      // Auto-dismiss after 60 seconds for non-prayer-time alerts
      if (alert.alert_type !== "on_time") {
        startAutoDismissTimer();
      }
    })
      .then((fn) => {
        unlistenAlert = fn;
      })
      .catch((e) => {
        console.error("Failed to listen for prayer alerts:", e);
      });

    void listen("prayer-alert-dismissed", () => {
      visible = false;
      alert = null;
      clearAutoDismissTimer();
    })
      .then((fn) => {
        unlistenDismissed = fn;
      })
      .catch((e) => {
        console.error("Failed to listen for dismiss events:", e);
      });

    // Add visibility change listener
    visibilityHandler = handleVisibilityChange;
    document.addEventListener("visibilitychange", visibilityHandler);

    return () => {
      if (unlistenAlert) unlistenAlert();
      if (unlistenDismissed) unlistenDismissed();
      clearAutoDismissTimer();
      if (visibilityHandler) {
        document.removeEventListener("visibilitychange", visibilityHandler);
      }
    };
  });

  async function dismiss() {
    if (dismissing) return;
    dismissing = true;
    clearAutoDismissTimer();

    // Batch state updates - Svelte 5 automatically batches these
    visible = false;
    alert = null;

    try {
      await invoke("dismiss_alert");
    } catch (e) {
      console.error("Failed to stop audio on dismiss:", e);
    } finally {
      dismissing = false;
    }
  }

  async function markPrayed() {
    if (!alert) return;
    if (dismissing) return;
    dismissing = true;
    clearAutoDismissTimer();

    try {
      await invoke("mark_prayer_completed", { prayer: alert.prayer });
    } catch (e) {
      console.error("Failed to mark prayer as completed:", e);
    } finally {
      dismissing = false;
    }
  }

  function getIconPath(type: string) {
    switch (type) {
      case "before":
        return "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9 M10.3 21a1.94 1.94 0 0 0 3.4 0";
      case "on_time":
        return "M4 11h16v10H4Z M4 15h16 M8 11Q12 4 16 11 M2 21h20";
      case "after":
        return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z M12 7v5l3 2";
      default:
        return "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9 M10.3 21a1.94 1.94 0 0 0 3.4 0";
    }
  }
</script>

{#if visible && alert}
  <div
    class="fixed bottom-6 end-4 sm:bottom-8 sm:end-8 z-[9999] max-w-sm w-[calc(100%-2rem)]"
  >
    <div
      class="glass-card bg-[var(--surface-bg)] border border-[var(--glass-border)] shadow-[0_8px_32px_var(--glass-shadow)] p-5 rounded-2xl flex flex-col gap-4 relative overflow-hidden text-[var(--text-main)]"
    >

      <div class="flex items-start gap-4 relative z-10">
        <div
          class="text-[var(--accent)] bg-[var(--accent-soft)] w-14 h-14 rounded-2xl border border-[var(--accent-border)] flex items-center justify-center shrink-0"
        >
          <svg
            xmlns="http://www.w3.org/2000/svg"
            width="26"
            height="26"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d={getIconPath(alert.alert_type)} />
          </svg>
        </div>
        <div class="flex-1 pt-1 min-w-0">
          <h3 class="font-bold text-lg leading-tight mb-1 truncate">
            {alert.title}
          </h3>
          <p class="text-sm text-[var(--text-muted)] leading-relaxed">
            {alert.body}
          </p>
        </div>
      </div>
      <button
        class="absolute top-3 end-3 z-20 p-2 hover:bg-[var(--text-main)]/10 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-main)]"
        onclick={dismiss}
        aria-label="Dismiss alert"
      >
        ✕
      </button>

      <div class="flex gap-3 relative z-10 w-full mt-2">
        <button
          onclick={markPrayed}
          disabled={dismissing}
          class="flex-1 py-2.5 px-4 rounded-xl font-medium text-sm transition-all duration-300 bg-emerald-500/15 hover:bg-emerald-500/25 text-[var(--text-main)] border border-emerald-500/40 focus:outline-none active:scale-95"
        >
          I Prayed
        </button>
        <button
          onclick={dismiss}
          disabled={dismissing}
          class="flex-1 py-2.5 px-4 rounded-xl font-medium text-sm transition-all duration-300 border focus:outline-none active:scale-95 {alert
            .alert_type === "on_time"
            ? "bg-red-500/15 hover:bg-red-500/25 text-[var(--text-main)] border-red-500/40"
            : "bg-[var(--text-main)]/10 hover:bg-[var(--text-main)]/20 text-[var(--text-main)] border-[var(--glass-border)]"}"
        >
          {alert.alert_type === "on_time" ? "Stop & Dismiss" : "Dismiss"}
        </button>
      </div>
    </div>
  </div>
{/if}

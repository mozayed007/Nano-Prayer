<script lang="ts">
  import { getCurrentWindow, invoke, isTauriRuntime, listen } from "$lib/desktop/api";
  import { onMount } from "svelte";

  interface PrayerAlertPayload {
    id: number;
    alert_type: "before" | "on_time" | "after" | "repeat";
    title: string;
    body: string;
    can_remind: boolean;
    expires_at: string | null;
  }

  type AlertAction = "remind" | "dismiss" | "prayed";

  let alert = $state<PrayerAlertPayload | null>(null);
  let pendingId = $state<number | null>(null);
  let actionError = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let request = 0;

  async function refresh() {
    const expected = ++request;
    if (document.hidden || !document.hasFocus()) {
      alert = null;
      clearTimeout(timer);
      return;
    }
    try {
      const active = await invoke<PrayerAlertPayload | null>("get_active_alert");
      if (request !== expected) return;
      if (alert?.id !== active?.id) actionError = "";
      alert = active;
      clearTimeout(timer);
      if (active?.expires_at) {
        const remaining = Date.parse(active.expires_at) - Date.now();
        timer = setTimeout(() => {
          if (alert?.id === active.id) alert = null;
        }, Math.max(0, remaining));
      }
    } catch (error) {
      console.error("Failed to read prayer alert:", error);
    }
  }

  onMount(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    const cleanup: Array<() => void> = [];
    const update = () => { void refresh(); };
    const listeners = [
      listen("prayer-alert-changed", update),
      getCurrentWindow().onVisibilityChanged(update),
    ];
    for (const listener of listeners) {
      void listener.then((unlisten) => {
        if (disposed) unlisten();
        else {
          cleanup.push(unlisten);
          update();
        }
      }).catch((error) => console.error("Failed to listen for prayer alerts:", error));
    }
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    document.addEventListener("visibilitychange", update);

    return () => {
      disposed = true;
      request++;
      clearTimeout(timer);
      cleanup.forEach((unlisten) => unlisten());
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      document.removeEventListener("visibilitychange", update);
    };
  });

  async function respond(action: AlertAction) {
    if (!alert || pendingId === alert.id) return;
    const id = alert.id;
    pendingId = id;
    actionError = "";
    try {
      await invoke("respond_to_prayer_alert", { alertId: id, action });
      await refresh();
    } catch (error) {
      if (alert?.id === id) actionError = String(error);
    } finally {
      if (pendingId === id) pendingId = null;
    }
  }

  function getIconPath(type: string) {
    switch (type) {
      case "before":
        return "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9 M10.3 21a1.94 1.94 0 0 0 3.4 0";
      case "on_time":
        return "M4 11h16v10H4Z M4 15h16 M8 11Q12 4 16 11 M2 21h20";
      case "after":
      case "repeat":
        return "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z M12 7v5l3 2";
      default:
        return "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9 M10.3 21a1.94 1.94 0 0 0 3.4 0";
    }
  }
</script>

{#if alert}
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
        <div class="flex-1 pt-1 pe-6 min-w-0" role="status">
          <h3 class="font-bold text-lg leading-tight mb-1 truncate">
            {alert.title}
          </h3>
          <p class="text-sm text-[var(--text-muted)] leading-relaxed">
            {alert.body}
          </p>
        </div>
      </div>
      <button
        type="button"
        class="absolute top-3 end-3 z-20 p-2 hover:bg-[var(--text-main)]/10 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-main)]"
        onclick={() => respond("dismiss")}
        disabled={pendingId === alert.id}
        aria-label="Dismiss alert"
      >
        ✕
      </button>

      {#if actionError}
        <p class="text-sm text-[var(--danger)]" role="alert">{actionError}</p>
      {/if}
      <div class="flex flex-wrap gap-2 relative z-10 w-full mt-2">
        <button
          type="button"
          onclick={() => respond("prayed")}
          disabled={pendingId === alert.id}
          class="flex-1 py-2.5 px-2 whitespace-nowrap rounded-xl font-medium text-sm bg-emerald-500/15 hover:bg-emerald-500/25 text-[var(--text-main)] border border-emerald-500/40"
        >
          I Prayed
        </button>
        <button
          type="button"
          onclick={() => respond("dismiss")}
          disabled={pendingId === alert.id}
          class="flex-1 py-2.5 px-2 whitespace-nowrap rounded-xl font-medium text-sm border {alert
            .alert_type === "on_time"
            ? "bg-red-500/15 hover:bg-red-500/25 text-[var(--text-main)] border-red-500/40"
            : "bg-[var(--text-main)]/10 hover:bg-[var(--text-main)]/20 text-[var(--text-main)] border-[var(--glass-border)]"}"
        >
          {alert.alert_type === "on_time" ? "Stop & Dismiss" : "Dismiss"}
        </button>
        {#if alert.can_remind}
          <button
            type="button"
            onclick={() => respond("remind")}
            disabled={pendingId === alert.id}
            class="flex-1 py-2.5 px-2 whitespace-nowrap rounded-xl font-medium text-sm border border-[var(--accent-border)] text-[var(--accent)] bg-[var(--accent-soft)] hover:bg-[var(--surface-raised)]"
          >
            Remind in 5 min
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

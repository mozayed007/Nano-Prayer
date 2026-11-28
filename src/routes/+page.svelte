<script lang="ts">
  import { onMount } from "svelte";
  import { base } from "$app/paths";
  import { getCurrentWindow, invoke } from "$lib/desktop/api";
  import { clockFormat, language, prayerDisplay, t } from "$lib/stores";
  import { calendarDayLabel } from "$lib/calendar-view";
  import { wallTimeFormatter } from "$lib/locales";
  import { prayerKeys, prayerName, type PrayerKey } from "$lib/messages";

  type PrayerTimes = Record<PrayerKey, string> & {
    date: string;
    location_name: string | null;
    current_prayer: string | null;
    next_prayer: string | null;
    next_prayer_time: string | null;
    next_prayer_is_listed: boolean;
    minutes_to_next: number | null;
  };
  type HijriDate = { formatted: string; formatted_arabic: string };

  type TodayExtras = {
    moon_phase: string;
    qiyam: { start: string; end: string; end_utc: string } | null;
  };

  let extras = $state<TodayExtras | null>(null);
  let extrasDay: string | undefined;
  let extrasRefreshAt = 0;
  let schedule = $state<PrayerTimes | null>(null);
  let hijri = $state<HijriDate | null>(null);
  let error = $state<string | null>(null);
  let now = $state(new Date());
  const timeZone = $derived($prayerDisplay?.timezone);
  let fetching = false;
  let hijriDay: string | undefined;
  let hijriPending: string | undefined;

  const civilDate = $derived(new Intl.DateTimeFormat($language, {
    weekday: "long",
    month: "long",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
    calendar: "gregory",
  }));
  const displayedDate = $derived(
    schedule ? civilDate.format(new Date(schedule.date + "T00:00:00Z")) : "",
  );
  const currentTime = $derived(
    now.toLocaleTimeString($language, {
      hour: "numeric",
      minute: "2-digit",
      hour12: $clockFormat !== "hour24",
      timeZone,
    }),
  );
  const next = $derived(schedule?.next_prayer_is_listed ? schedule.next_prayer?.toLowerCase() : undefined);
  const current = $derived(schedule?.current_prayer?.toLowerCase());
  const formatPrayerTime = $derived(wallTimeFormatter($language, $clockFormat));
  const hoursFormat = $derived(new Intl.NumberFormat($language, { style: "unit", unit: "hour", unitDisplay: "narrow" }));
  const minutesFormat = $derived(new Intl.NumberFormat($language, { style: "unit", unit: "minute", unitDisplay: "narrow" }));

  function formatCountdown(minutes: number) {
    if (minutes < 1) return "<" + minutesFormat.format(1);
    const hours = Math.floor(minutes / 60);
    return hours ? hoursFormat.format(hours) + " " + minutesFormat.format(minutes % 60) : minutesFormat.format(minutes);
  }

  async function refresh() {
    if (fetching) return;
    fetching = true;
    try {
      now = new Date();
      const result = await invoke<PrayerTimes>("get_prayer_times");
      schedule = result;
      error = null;
      if (extrasDay !== result.date || Date.now() >= extrasRefreshAt) {
        try {
          const update = await invoke<TodayExtras>("get_today_extras");
          const lunarRefresh = Date.now() + 60 * 60_000;
          extras = update;
          extrasDay = result.date;
          extrasRefreshAt = update.qiyam
            ? Math.min(lunarRefresh, Date.parse(update.qiyam.end_utc))
            : lunarRefresh;
        } catch (error) {
          console.warn("Day details unavailable:", error);
          extrasRefreshAt = Date.now() + 5 * 60_000;
          extrasDay = result.date;
        }
      }
    } catch (e) {
      error = String(e);
    } finally {
      fetching = false;
    }
  }

  $effect(() => {
    const day = schedule?.date;
    if (!$prayerDisplay?.showHijri || !day || day === hijriDay || day === hijriPending) return;
    hijriPending = day;
    void invoke<HijriDate>("get_hijri_date").then((date) => {
      if (schedule?.date !== day) return;
      hijri = date;
      hijriDay = day;
    }).catch(() => {}).finally(() => {
      if (hijriPending === day) hijriPending = undefined;
    });
  });

  onMount(() => {
    let disposed = false;
    let windowVisible = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();

    function scheduleRefresh() {
      clearTimeout(timer);
      if (disposed || !windowVisible || document.hidden) return;
      void refresh();
      timer = setTimeout(scheduleRefresh, 60_000 - (Date.now() % 60_000) + 50);
    }

    void (async () => {
      let visibilityChanged = false;
      const stop = await win.onVisibilityChanged(({ visible }) => {
        visibilityChanged = true;
        windowVisible = visible;
        scheduleRefresh();
      }).catch(() => undefined);
      if (disposed) {
        stop?.();
        return;
      }
      unlisten = stop;
      const visible = await win.isVisible().catch(() => true);
      if (!visibilityChanged) windowVisible = visible;
      scheduleRefresh();
    })();

    document.addEventListener("visibilitychange", scheduleRefresh);
    return () => {
      disposed = true;
      clearTimeout(timer);
      unlisten?.();
      document.removeEventListener("visibilitychange", scheduleRefresh);
    };
  });
</script>

<svelte:head>
  <title>{$t("today")} · NanoPrayer</title>
</svelte:head>

<div class="today-page">
  <header class="today-header">
    <div>
      <h1>{$t("today")}</h1>
      {#if schedule}<p>{displayedDate}</p>{/if}
    </div>
    {#if ($prayerDisplay?.showHijri && hijri) || extras}
      <div class="hijri">
        {#if $prayerDisplay?.showHijri && hijri}
          {#if $language !== "ar" || !$prayerDisplay.showArabic}<bdi lang="en" dir="ltr">{hijri.formatted}</bdi>{/if}
          {#if $prayerDisplay.showArabic}<span lang="ar" dir="rtl">{hijri.formatted_arabic}</span>{/if}
        {/if}
        {#if extras}
          <span class="moon-phase" title={$t("moonPhase")}>
            <span aria-hidden="true">◒</span>
            <bdi>{calendarDayLabel($language, extras.moon_phase)}</bdi>
          </span>
        {/if}
      </div>
    {/if}
  </header>

  {#if error}
    <div class="np-surface load-state" role="alert">
      <div><strong>{$t("unavailable")}</strong><p dir="auto">{error}</p></div>
      <button class="quiet-button" type="button" onclick={refresh}>{$t("retry")}</button>
    </div>
  {:else if !schedule}
    <p class="np-surface load-state" role="status">{$t("loadingTimes")}</p>
  {:else}
    <div class="today-grid">
      <section class="np-surface np-gradient-panel next-panel" aria-labelledby="next-prayer">
        <div class="next-content">
          <div class="next-heading">
            <p>{$t("nextPrayer")}</p>
            <h2 id="next-prayer">{schedule.next_prayer ? prayerName($language, schedule.next_prayer) : $t("unavailable")}</h2>
            {#if schedule.minutes_to_next !== null}
              <p role="timer" aria-labelledby="next-prayer" class="countdown">
                <bdi>{formatCountdown(schedule.minutes_to_next)}</bdi>
              </p>
            {/if}
            {#if !schedule.next_prayer_is_listed && schedule.next_prayer_time}
              <p class="next-exact-time"><bdi>{formatPrayerTime(schedule.next_prayer_time)}</bdi></p>
            {/if}
          </div>
          <img class="prayer-screen" src={base + "/illustrations/prayer-screen.webp"} width="288" height="432" alt="" decoding="async" fetchpriority="low" />
        </div>
        <div class="next-footer">
          <div>
            <span>{$t("prayerLocation")}</span>
            <a href="/settings"><bdi>{schedule.location_name ?? $t("chooseLocation")}</bdi></a>
          </div>
          <div>
            <span>{$t(timeZone ? "localTime" : "pcTime")}</span>
            <strong class="tabular-nums"><bdi>{currentTime}</bdi></strong>
          </div>
        </div>
      </section>

      <section class="daily-panel" aria-labelledby="daily-times">
        <header>
          <h2 id="daily-times">{$t("prayerTimetable")}</h2>
          <a href="/schedule">{$t("viewMonth")}</a>
        </header>
        <ul>
          {#each prayerKeys as key (key)}
            <li class:current={current === key} class:next={next === key}>
              <span class="prayer-name">{prayerName($language, key)}</span>
              {#if current === key}<span class="prayer-status">{$t("current")}</span>
              {:else if next === key}<span class="prayer-status">{$t("next")}</span>{/if}
              <bdi class="prayer-time">{schedule[key] ? formatPrayerTime(schedule[key]) : $t("unavailable")}</bdi>
            </li>
          {/each}
          {#if extras?.qiyam}
            <li class="qiyam-time">
              <span class="prayer-name">{$t("qiyam")}</span>
              <span class="qiyam-hours">
                <bdi class="prayer-time">{formatPrayerTime(extras.qiyam.start)}</bdi>
                <small>{$t("endsAtFajr")} <bdi>{formatPrayerTime(extras.qiyam.end)}</bdi></small>
              </span>
            </li>
          {/if}
        </ul>
      </section>
    </div>
  {/if}
</div>

<style>
  .today-page {
    container-type: inline-size;
    width: min(100%, 70rem);
    margin-inline: auto;
  }

  .today-header {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    justify-content: space-between;
    gap: 0.625rem 1.5rem;
    margin-block: 0.75rem 1.625rem;
  }

  .today-header h1 {
    font-size: clamp(1.65rem, 2.7vw, 2.125rem);
    font-weight: 700;
    line-height: 1.15;
    letter-spacing: -0.04em;
  }

  .today-header p,
  .hijri {
    color: var(--text-muted);
    margin-top: 0.375rem;
  }

  .hijri { display: grid; gap: 0.125rem; text-align: end; }
  .hijri [lang="ar"] { color: var(--text-main); }

  .today-grid {
    display: grid;
    gap: clamp(1.25rem, 3vw, 2rem);
    align-items: start;
  }

  .next-panel {
    background: var(--panel-fill);
    border-color: var(--hairline);
    border-radius: 1.25rem;
    padding: clamp(1rem, 3vw, 1.75rem);
    display: grid;
    gap: 1rem;
  }

  .next-content {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(4rem, 15vw, 9rem);
    align-items: center;
    gap: 0.625rem;
    min-height: 11rem;
  }

  .prayer-screen {
    justify-self: end;
    display: block;
    width: 100%;
    height: auto;
  }

  .next-heading > p:first-child { color: var(--text-muted); font-weight: 600; }
  .next-heading h2 {
    text-transform: capitalize;
    font-size: clamp(1.875rem, 4.8vw, 3.375rem);
    line-height: 1.12;
    overflow-wrap: anywhere;
    font-weight: 720;
  }

  .countdown {
    margin-top: 0.5rem;
    color: var(--text-main);
    font-size: clamp(1.125rem, 3vw, 1.625rem);
    font-variant-numeric: tabular-nums;
    font-weight: 650;
  }

  .next-footer {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 0.75rem;
    border-top: 1px solid var(--hairline);
    padding-top: 0.875rem;
  }

  .next-footer span { display: block; color: var(--text-muted); font-size: 0.8125rem; margin-bottom: 0.25rem; }
  .next-footer div:last-child { text-align: end; white-space: nowrap; }
  .next-footer a { font-weight: 650; overflow-wrap: anywhere; }

  .daily-panel { padding-block: 0.25rem; }
  .daily-panel header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.375rem 0.75rem;
    padding: 0.375rem 0 0.875rem;
  }
  .daily-panel h2 { font-size: 1.125rem; font-weight: 680; }
  .daily-panel a { color: var(--accent); font-size: 0.875rem; text-underline-offset: 0.2em; }
  a:hover { text-decoration: underline; }

  .daily-panel li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 0.625rem;
    align-items: center;
    padding: 0.5rem 0.625rem;
    min-height: 2.75rem;
    border-bottom: 1px solid var(--hairline);
    border-inline-start: 2px solid transparent;
  }

  .daily-panel li:last-child { border-bottom: 0; }
  .daily-panel li.current { background: var(--surface-raised); }
  .daily-panel li.next { background: var(--accent-soft); border-inline-start-color: var(--accent); color: var(--accent); font-weight: 650; }
  .next-exact-time { color: var(--text-muted); font-variant-numeric: tabular-nums; }
  .moon-phase { color: var(--text-muted); font-size: 0.8rem; }
  .moon-phase > span { color: var(--accent); margin-inline-end: 0.25rem; }
  .qiyam-time { align-items: start; }
  .qiyam-hours { grid-column: 3; text-align: end; }
  .qiyam-hours small { display: block; color: var(--text-muted); font-size: 0.72rem; padding-block-start: 0.2rem; }
  .prayer-time { grid-column: 3; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .prayer-name { text-transform: capitalize; }
  .prayer-status { color: var(--text-muted); font-size: 0.75rem; }

  .load-state {
    padding: 1rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
  }

  .load-state p { color: var(--danger); overflow-wrap: anywhere; }
  .quiet-button {
    background: var(--surface-raised);
    padding: 0.375rem 0.875rem;
    border: 1px solid var(--hairline);
    border-radius: 0.5rem;
    cursor: pointer;
  }

  @container (min-width: 46rem) {
    .today-grid { grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr); }
  }

  @container (max-width: 26rem) {
    .next-content { min-height: 7.5rem; }
    .today-header { margin-block: 0.375rem 1rem; }
  }
</style>

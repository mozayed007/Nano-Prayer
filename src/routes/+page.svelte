<script lang="ts">
  import { onMount, tick } from "svelte";
  import { skyAt, skyDay } from "$lib/sky";
  import PrayerSky from "$lib/components/PrayerSky.svelte";
  import SkyPreview from "$lib/components/SkyPreview.svelte";
  import { getCurrentWindow, invoke } from "$lib/desktop/api";
  import { clockFormat, language, prayerDisplay, t } from "$lib/stores";
  import { calendarDayLabel, calendarText } from "$lib/calendar-view";
  import { wallTimeFormatter } from "$lib/locales";
  import { prayerKeys, prayerName, type PrayerKey } from "$lib/messages";

  type PrayerTimes = Record<PrayerKey, string> & {
    date: string;
    location_name: string | null;
    current_prayer: string | null;
    current_prayer_is_listed: boolean;
    next_prayer: string | null;
    next_prayer_time: string | null;
    next_prayer_is_listed: boolean;
    seconds_to_next: number | null;
  };
  type HijriDate = { formatted: string; formatted_arabic: string };

  type TodayExtras = {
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
  const sky = $derived($prayerDisplay ? skyAt(now, $prayerDisplay.coordinates) : null);
  let preview = $state<ReturnType<typeof skyDay> | null>(null);
  let exploreButton = $state<HTMLButtonElement>();

  function exploreSky() {
    if ($prayerDisplay) preview = skyDay(now, timeZone, $prayerDisplay.coordinates);
  }

  async function closePreview() {
    preview = null;
    await tick();
    exploreButton?.focus({ preventScroll: true });
  }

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
      hour: $clockFormat === "hour24" ? "2-digit" : "numeric",
      minute: "2-digit",
      hourCycle: $clockFormat === "hour24" ? "h23" : "h12",
      timeZone,
    }),
  );
  const next = $derived(schedule?.next_prayer_is_listed ? schedule.next_prayer?.toLowerCase() : undefined);
  const current = $derived(schedule?.current_prayer_is_listed ? schedule.current_prayer?.toLowerCase() : undefined);
  const icons = {
    fajr: "M3 17h18M6 21h12M7 14a5 5 0 0 1 10 0M12 2v3M3 7l2 2m14 0 2-2",
    sunrise: "M2 18h20M5 21h14M7 16a5 5 0 0 1 10 0M12 7V2m-3 3 3-3 3 3M3 9l2 2m14 0 2-2",
    dhuhr: "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
    asr: "M7 14a5 5 0 1 1 10 0M12 2v2M2 13h2m16 0h2M5 6l1.5 1.5m11 0L19 6M3 17h18m-15 4h12",
    maghrib: "M2 18h20M5 21h14M7 16a5 5 0 0 1 10 0M12 2v5M9 4l3 3 3-3M3 9l2 2m14 0 2-2",
    isha: "M21 13a9 9 0 1 1-10-10 8 8 0 0 0 10 10Z",
    qiyam: "M20 14A9 9 0 1 1 10 4a8 8 0 0 0 10 10ZM17 2v6m-3-3h6",
  };
  const phases: Record<string, string> = {
    "New moon": "🌑", "Waxing crescent": "🌒", "First quarter": "🌓", "Waxing gibbous": "🌔",
    "Full moon": "🌕", "Waning gibbous": "🌖", "Last quarter": "🌗", "Waning crescent": "🌘",
  };
  const formatPrayerTime = $derived(wallTimeFormatter($language, $clockFormat));
  const hoursFormat = $derived(new Intl.NumberFormat($language, { style: "unit", unit: "hour", unitDisplay: "narrow" }));
  const minutesFormat = $derived(new Intl.NumberFormat($language, { style: "unit", unit: "minute", unitDisplay: "narrow" }));

  function formatCountdown(seconds: number) {
    if (seconds < 60) return "<" + minutesFormat.format(1);
    // The minute timer runs just after the clock ticks. Truncation loses a minute.
    const minutes = Math.ceil(seconds / 60);
    const hours = Math.floor(minutes / 60);
    return hours ? hoursFormat.format(hours) + " " + minutesFormat.format(minutes % 60) : minutesFormat.format(minutes);
  }

  async function refresh() {
    if (fetching) return;
    fetching = true;
    try {
      now = new Date();
      const result = await invoke<PrayerTimes>("get_prayer_times");
      if (schedule?.date !== result.date) {
        preview = null;
        hijri = null;
        extras = null;
      }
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
          extras = null;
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
    {#if ($prayerDisplay?.showHijri && hijri) || sky}
      <div class="hijri">
        {#if $prayerDisplay?.showHijri && hijri}
          {#if $language !== "ar" || !$prayerDisplay.showArabic}<bdi lang="en" dir="ltr">{hijri.formatted}</bdi>{/if}
          {#if $prayerDisplay.showArabic}<span lang="ar" dir="rtl">{hijri.formatted_arabic}</span>{/if}
        {/if}
        {#if sky}
          <span class="moon-phase" title={$t("moonPhase")}>
            <span aria-hidden="true">{phases[sky.moon.phase]}</span>
            <bdi>{calendarDayLabel($language, sky.moon.phase)}</bdi>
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
      <section class="np-surface next-panel" aria-labelledby={preview ? "sky-preview" : "next-prayer"}>
        {#if preview && $prayerDisplay}
          <SkyPreview day={preview} coordinates={$prayerDisplay.coordinates} {timeZone}
            location={schedule.location_name ?? $t("prayerLocation")} close={closePreview} />
        {:else}
          <div class="sky">
            <div class="next-heading">
              <p>{$t("nextPrayer")}</p>
              <h2 id="next-prayer">{schedule.next_prayer ? prayerName($language, schedule.next_prayer) : $t("unavailable")}</h2>
              {#if schedule.next_prayer_time}
                <bdi class="next-time">{formatPrayerTime(schedule.next_prayer_time)}</bdi>
              {/if}
              {#if sky}
                <button type="button" class="explore" bind:this={exploreButton} onclick={exploreSky}>
                  <svg width="17" height="17" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M3 16h18M6 20h12M7 13a5 5 0 0 1 10 0M12 2v2M3 6l2 2m14 0 2-2" />
                  </svg>
                  {calendarText($language).exploreSky}
                </button>
              {/if}
              {#if schedule.seconds_to_next !== null}
                <div role="timer" aria-labelledby="next-prayer" class="countdown">
                  <svg width="17" height="17" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M21 13a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 8v5l3 2M10 1h4" />
                  </svg>
                  <bdi>{formatCountdown(schedule.seconds_to_next)}</bdi>
                </div>
              {/if}
            </div>
            {#if sky}<PrayerSky {sky} />{/if}
          </div>
          <div class="next-footer">
            <div>
              <span>{$t("prayerLocation")}</span>
              <a href="/settings/">
                <svg width="17" height="17" viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M20 10c0 5-8 12-8 12S4 15 4 10a8 8 0 0 1 16 0Zm-5 0a3 3 0 1 0-6 0 3 3 0 1 0 6 0Z" />
                </svg>
                <bdi>{schedule.location_name ?? $t("chooseLocation")}</bdi>
              </a>
            </div>
            <div>
              <span>{$t(timeZone ? "localTime" : "pcTime")}</span>
              <strong><bdi>{currentTime}</bdi></strong>
            </div>
          </div>
        {/if}
      </section>

      <section class="daily-panel np-surface" aria-labelledby="daily-times">
        <header>
          <h2 id="daily-times">{$t("prayerTimetable")}</h2>
          <a href="/schedule/">{$t("viewMonth")}
            <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 4h14q2 0 2 2v13q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM8 2v5m8-5v5M3 10h18" /></svg>
          </a>
        </header>
        <ul>
          {#each [...prayerKeys, "qiyam" as const] as key (key)}
            {#if key !== "qiyam" || extras?.qiyam}
              {@const name = key === "qiyam" ? $t("qiyam") : prayerName($language, key)}
              {@const time = key === "qiyam" ? extras?.qiyam?.start : schedule[key]}
              <li class:current={current === key} class:next={next === key}>
                <a href={"/settings/?prayer=" + key} title={name + " · " + $t("reminders")}>
                  <svg class="prayer-icon" width="21" height="21" viewBox="0 0 24 24" aria-hidden="true"><path d={icons[key]} /></svg>
                  <span class="prayer-name">{name}</span>
                  {#if current === key}<span class="status">{$t("current")}</span>
                  {:else if next === key}<span class="status">{$t("next")}</span>{/if}
                  <span class="prayer-time">
                    <bdi>{time ? formatPrayerTime(time) : $t("unavailable")}</bdi>
                    {#if key === "qiyam" && extras?.qiyam}
                      <small>{$t("endsAtFajr")} <bdi>{formatPrayerTime(extras.qiyam.end)}</bdi></small>
                    {/if}
                  </span>
                  <span class="sr-only">{$t("reminders")}</span>
                  <svg class="chevron" width="15" height="15" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
                </a>
              </li>
            {/if}
          {/each}
        </ul>
      </section>
    </div>
  {/if}
</div>

<style>
  .today-page {
    container-type: inline-size;
    width: min(100%, 70rem, 156vh);
    margin-inline: auto;
    font-variant-numeric: tabular-nums;
  }
  svg { fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; flex: none; }
  .today-header, .next-footer, .daily-panel header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: .5rem 1rem;
  }
  .today-header { flex-wrap: wrap; margin-block: clamp(.25rem, 1.6vh, 1rem) clamp(1rem, 3.6vh, 2rem); }
  .today-header h1 { font-size: 2rem; line-height: 1.2; font-weight: 700; }
  .today-header p { color: var(--text-muted); margin-top: .35rem; }
  .hijri { display: grid; justify-items: end; text-align: end; gap: .125rem; font-weight: 550; }
  .moon-phase { color: var(--text-muted); font-size: .84rem; font-weight: 400; }
  .moon-phase > span { margin-inline-end: .3rem; }
  .today-grid { display: grid; gap: clamp(1rem, 2.3cqi, 1.75rem); }
  .next-panel, .daily-panel { border-radius: 1.25rem; min-width: 0; }
  .next-panel { overflow: hidden; display: flex; flex-direction: column; }
  .sky {
    position: relative;
    flex: 1;
    display: flex;
    align-items: flex-start;
    background: #1c2b54;
    color: #fff;
    isolation: isolate;
    padding: clamp(1.5rem, 3.4cqi, 2.75rem);
    /* Reserve the full 500 × 252 skyline even when a body reaches the zenith. */
    padding-bottom: 50.4%;
  }
  .chevron:dir(rtl) { transform: scaleX(-1); }
  .next-heading { flex: 1; display: grid; grid-template-columns: 1fr auto; align-items: center; column-gap: .5rem; overflow-wrap: anywhere; }
  .next-heading h2, .next-time { grid-column: 1 / -1; }
  .explore {
    grid-area: 1 / 2;
    display: inline-flex;
    align-items: center;
    justify-self: end;
    gap: .4rem;
    font-size: .85rem;
    font-weight: 550;
    padding: .3rem .7rem;
    background: #10183755;
    border: 1px solid #ffffff52;
    border-radius: 2rem;
  }
  .explore:hover { background: #10183799; }
  .explore:focus-visible { outline-color: white; }
  .countdown { justify-self: start; }
  .next-heading > p { color: #ecedff; font-weight: 500; font-size: 1rem; }
  .next-heading h2 { text-transform: capitalize; font-size: clamp(2.4rem, 5.25cqi, 4rem); line-height: 1.15; font-weight: 680; margin: .25rem 0; }
  .next-time { display: block; font-size: clamp(1.5rem, 3.2cqi, 2.25rem); line-height: 1.3; font-weight: 500; }
  .countdown, .next-footer a, header a { display: inline-flex; gap: .5rem; align-items: center; }
  .countdown { margin-top: 1.1rem; font-size: 1rem; font-weight: 550; border-radius: 2rem; padding: .4rem .875rem; background: #131b414d; border: 1px solid #ffffff36; }
  .next-footer { padding: 1.15rem clamp(1rem, 2.5cqi, 2rem); }
  .next-footer span { display: block; color: var(--text-muted); font-size: .8rem; margin-bottom: .25rem; }
  .next-footer div:last-child { text-align: end; white-space: nowrap; }
  .next-footer a { font-weight: 600; overflow-wrap: anywhere; vertical-align: middle; }
  .next-footer svg, header a { color: var(--accent); }
  header a:hover, .next-footer a:hover { text-decoration: underline; text-underline-offset: .2em; }
  .daily-panel { display: flex; flex-direction: column; padding: .875rem; }
  .daily-panel header { padding: .6rem .75rem 1.1rem; flex-wrap: wrap; }
  .daily-panel h2 { font-size: 1.15rem; font-weight: 650; }
  .daily-panel header a { font-size: .875rem; font-weight: 550; }
  ul { flex: 1; display: flex; flex-direction: column; }
  li { flex: 1; display: flex; position: relative; }
  li + li:not(.next)::before { content: ""; height: 1px; background: var(--hairline); position: absolute; inset-inline: .875rem; }
  li.next + li::before { display: none; }
  li a {
    flex: 1; display: flex; gap: clamp(.5rem, 1.2cqi, .875rem); align-items: center;
    padding: .75rem .875rem; min-height: clamp(3.2rem, 8vh, 4.75rem); border-radius: .8rem;
  }
  li a:hover { background: var(--surface-raised); }
  .prayer-icon, .chevron { color: var(--text-muted); }
  .prayer-name { text-transform: capitalize; font-weight: 550; }
  .status { color: var(--text-muted); font-size: .75rem; }
  .prayer-time { margin-inline-start: auto; font-size: 1rem; font-weight: 600; text-align: end; white-space: nowrap; }
  .prayer-time small { display: block; font-size: .75rem; color: var(--text-muted); font-weight: 400; }
  .next a { background: var(--accent-soft); color: var(--accent); }
  .next a:hover { box-shadow: inset 0 0 0 1px var(--accent-border); }
  .next .status { border-radius: .4rem; background: var(--accent); color: var(--on-accent); padding: .1rem .5rem; font-weight: 600; }
  .next .prayer-icon, .current .prayer-icon { color: var(--accent); }
  .load-state { padding: 1rem; display: flex; align-items: center; justify-content: space-between; gap: 1rem; }
  .load-state p { color: var(--danger); overflow-wrap: anywhere; }
  .quiet-button { padding: .5rem 1rem; background: var(--surface-raised); border-radius: .5rem; cursor: pointer; }
  @container (min-width: 42rem) {
    .today-grid { grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); }
  }
  @media (max-height: 760px) {
    .next-time { grid-column: 1; }
    .explore { grid-area: 3 / 2; }
    .countdown { grid-area: 1 / 2; margin-top: 0; justify-self: end; }
  }
  @container (max-width: 27rem) {
    .hijri { justify-items: start; text-align: start; }
    li a { padding-inline: .35rem; }
    .daily-panel { padding: .55rem; }
    .chevron { display: none; }
    .status { font-size: .7rem; }
    .prayer-time { font-size: .9rem; }
  }
  @media (max-height: 680px) {
    .today-header { margin-block: 0 .8rem; }
    .today-header h1 { font-size: 1.65rem; }
    .daily-panel { padding-block: .5rem; }
    .daily-panel header { padding-block: .4rem .6rem; }
    li a { min-height: 2.75rem; padding-block: .5rem; }
    .next-footer { padding-block: .75rem; }
    .sky { padding-top: 1.25rem; }
  }
</style>

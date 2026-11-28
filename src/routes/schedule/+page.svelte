<script lang="ts">
  import { onMount, tick } from "svelte";
  import { page } from "$app/state";
  import {
    addDays, addMonths, calendarDayLabel, calendarText, dateQuery, fajrOffsetLabel, firstCalendarDate,
    firstWeekday, hijriMonthNames, lastCalendarDate,
    localISO, startOfMonth, toCivilDate, toISO,
    type AgendaItem, type CalendarMonth, type PrayerDay,
  } from "$lib/calendar-view";
  import { invoke } from "$lib/desktop/api";
  import { languageDirection, wallTimeFormatter } from "$lib/locales";
  import { prayerKeys, prayerName } from "$lib/messages";
  import { clockFormat, language, t } from "$lib/stores";

  const copy = $derived(calendarText($language));
  const locale = $derived($language);
  const rtl = $derived(languageDirection(locale) === "rtl");
  const weekStart = $derived(firstWeekday(locale));
  const dayNumber = $derived(new Intl.NumberFormat(locale, { useGrouping: false }));
  const hijriMonths = $derived(hijriMonthNames(locale));
  const formatTime = $derived(wallTimeFormatter(locale, $clockFormat));
  const formatMonth = $derived(new Intl.DateTimeFormat(locale, {
    month: "long", year: "numeric", timeZone: "UTC", calendar: "gregory",
  }));
  const formatDate = $derived(new Intl.DateTimeFormat(locale, {
    dateStyle: "full", timeZone: "UTC", calendar: "gregory",
  }));
  const weekdayShort = $derived(new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" }));
  const weekdayLong = $derived(new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }));

  const initialDate = localISO();
  let today = $state(initialDate);
  let selected = $state(initialDate);
  let month = $derived(startOfMonth(toCivilDate(selected)));
  let response = $state<CalendarMonth | null>(null);
  let detail = $state<PrayerDay | null>(null);
  let agenda = $state<AgendaItem[]>([]);
  let monthLoading = $state(true);
  let monthError = $state("");
  let detailsLoading = $state(true);
  let detailError = $state("");
  let agendaError = $state("");
  let monthRequest = 0;
  let detailRequest = 0;
  let grid = $state<HTMLTableElement>();

  const daysByDate = $derived(new Map(response?.days.map((day) => [day.date, day])));
  const activeDay = $derived(daysByDate.get(selected));
  const previousMonthAllowed = $derived(toISO(month) > firstCalendarDate);
  const nextMonthAllowed = $derived(toISO(addMonths(month, 1)) <= lastCalendarDate);
  const monthHeading = $derived.by(() => {
    if (!response?.days.length) return "";
    const first = response.days[0].hijri;
    const last = response.days[response.days.length - 1].hijri;
    const firstMonth = hijriMonths[first.month - 1] ?? first.month_name;
    const lastMonth = hijriMonths[last.month - 1] ?? last.month_name;
    if (first.year !== last.year) {
      return `${firstMonth} ${dayNumber.format(first.year)} / ${lastMonth} ${dayNumber.format(last.year)}`;
    }
    const months = first.month === last.month ? firstMonth : `${firstMonth} / ${lastMonth}`;
    return `${months} ${dayNumber.format(last.year)}`;
  });
  const weekDates = $derived(Array.from({ length: 7 }, (_, index) =>
    addDays(toCivilDate("2024-01-07"), weekStart + index)));
  const weeks = $derived.by(() => {
    const padding = (month.getUTCDay() - weekStart + 7) % 7;
    const last = addDays(addMonths(month, 1), -1).getUTCDate();
    return Array.from({ length: Math.ceil((last + padding) / 7) }, (_, row) =>
      Array.from({ length: 7 }, (_, column) => {
        const date = addDays(month, row * 7 + column - padding);
        const iso = toISO(date);
        return { date, iso, outside: date.getUTCMonth() !== month.getUTCMonth() };
      }));
  });

  function hijriLabel(hijri: NonNullable<typeof activeDay>["hijri"]) {
    const name = hijriMonths[hijri.month - 1] ?? hijri.month_name;
    return `${dayNumber.format(hijri.day)} ${name} ${dayNumber.format(hijri.year)}`;
  }

  async function loadMonth(followToday = false) {
    const request = ++monthRequest;
    monthLoading = true;
    monthError = "";
    try {
      const result = await invoke<CalendarMonth>("get_calendar_month", {
        year: month.getUTCFullYear(),
        month: month.getUTCMonth() + 1,
      });
      if (request !== monthRequest) return;
      today = result.today;
      if (followToday && selected !== today) {
        const sameMonth = today.slice(0, 7) === selected.slice(0, 7);
        selected = today;
        if (!sameMonth) {
          await loadMonth();
          return;
        }
      }
      response = result;
    } catch (error) {
      if (request === monthRequest) monthError = String(error);
    } finally {
      if (request === monthRequest) monthLoading = false;
    }
  }

  async function loadDetail() {
    const request = ++detailRequest;
    const date = selected;
    detail = null;
    agenda = [];
    detailError = "";
    agendaError = "";
    detailsLoading = true;
    const [prayers, events] = await Promise.allSettled([
      invoke<PrayerDay>("get_calendar_day", { date }),
      invoke<AgendaItem[]>("get_agenda_for_day", { date }),
    ]);
    if (request !== detailRequest) return;
    if (prayers.status === "fulfilled") detail = prayers.value;
    else detailError = String(prayers.reason);
    if (events.status === "fulfilled") agenda = events.value;
    else agendaError = String(events.reason);
    detailsLoading = false;
  }

  async function selectDate(date: string, focus = false) {
    if (date < firstCalendarDate || date > lastCalendarDate) return;
    if (date !== selected) {
      const sameMonth = date.slice(0, 7) === selected.slice(0, 7);
      selected = date;
      if (!sameMonth) {
        response = null;
        void loadMonth();
      }
      void loadDetail();
    }
    if (focus) {
      await tick();
      grid?.querySelector<HTMLButtonElement>(`[data-date="${selected}"]`)?.focus();
    }
  }

  function changeMonth(steps: number) {
    void selectDate(toISO(addMonths(toCivilDate(selected), steps)));
  }

  function navigateDays(event: KeyboardEvent, date: Date) {
    let destination: Date;
    switch (event.key) {
      case "ArrowLeft": destination = addDays(date, rtl ? 1 : -1); break;
      case "ArrowRight": destination = addDays(date, rtl ? -1 : 1); break;
      case "ArrowUp": destination = addDays(date, -7); break;
      case "ArrowDown": destination = addDays(date, 7); break;
      case "Home": destination = addDays(date, -((date.getUTCDay() - weekStart + 7) % 7)); break;
      case "End": destination = addDays(date, 6 - ((date.getUTCDay() - weekStart + 7) % 7)); break;
      case "PageUp": destination = addMonths(date, event.shiftKey ? -12 : -1); break;
      case "PageDown": destination = addMonths(date, event.shiftKey ? 12 : 1); break;
      default: return;
    }
    event.preventDefault();
    void selectDate(toISO(destination), true);
  }

  const lunarIcons: Record<string, string> = {
    "new moon": "○", "waxing crescent": "☽", "first quarter": "◐", "waxing gibbous": "◕",
    "full moon": "●", "waning gibbous": "◕", "last quarter": "◑", "third quarter": "◑",
    "waning crescent": "☾",
  };

  onMount(() => {
    const requested = dateQuery(page.url.searchParams.get("date"));
    if (requested && requested >= firstCalendarDate && requested <= lastCalendarDate) selected = requested;
    void loadMonth(selected === initialDate && !requested).then(() => {
      if (!detailRequest) void loadDetail();
    });
    return () => {
      monthRequest++;
      detailRequest++;
    };
  });
</script>

<svelte:head>
  <title>{copy.calendar} · NanoPrayer</title>
</svelte:head>

<section class="calendar">
  <header class="calendar-header">
    <div>
      <h1>{copy.calendar}</h1>
      <p class="calendars">{copy.gregorian} <span aria-hidden="true">·</span> {copy.hijri}</p>
    </div>
    <a class="outline-button" href="/agenda">{copy.agenda} <span aria-hidden="true">{rtl ? "←" : "→"}</span></a>
  </header>

  <div class="calendar-layout">
    <div class="np-surface month-panel" aria-busy={monthLoading}>
      <div class="month-header">
        <div class="month-title" aria-live="polite">
          <h2>{formatMonth.format(month)}</h2>
          <p>{monthHeading || " "}</p>
        </div>
        <div class="month-controls">
          <button type="button" class="outline-button month-arrow" disabled={!previousMonthAllowed} onclick={() => changeMonth(-1)} aria-label={$t("previousMonth")}>{rtl ? "›" : "‹"}</button>
          <button type="button" class="outline-button today-button" onclick={() => selectDate(today)}>{$t("today")}</button>
          <button type="button" class="outline-button month-arrow" disabled={!nextMonthAllowed} onclick={() => changeMonth(1)} aria-label={$t("nextMonth")}>{rtl ? "‹" : "›"}</button>
        </div>
      </div>

      {#if monthError}
        <div class="notice" role="alert">
          <span dir="auto">{monthError}</span>
          <button type="button" class="outline-button" onclick={() => loadMonth()}>{$t("retry")}</button>
        </div>
      {/if}

      <table bind:this={grid} aria-label={`${copy.calendar} · ${formatMonth.format(month)}`}>
        <thead>
          <tr>
            {#each weekDates as weekday (weekday.getTime())}
              <th scope="col" aria-label={weekdayLong.format(weekday)}>{weekdayShort.format(weekday)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each weeks as week (week[0].iso)}
            <tr>
              {#each week as cell (cell.iso)}
                {@const calendarDay = daysByDate.get(cell.iso)}
                {@const hasAgenda = Boolean(calendarDay?.agenda_count)}
                {@const hasObservance = Boolean(calendarDay?.observances.length)}
                <td>
                  <button
                    type="button"
                    class="day-cell"
                    class:outside={cell.outside}
                    aria-label={[`${formatDate.format(cell.date)}`, calendarDay && hijriLabel(calendarDay.hijri), hasObservance && calendarDay?.observances.map((label) => calendarDayLabel(locale, label)).join(", "), hasAgenda && `${dayNumber.format(calendarDay?.agenda_count ?? 0)} ${copy.events}`].filter(Boolean).join(", ")}
                    aria-current={cell.iso === today ? "date" : undefined}
                    aria-pressed={cell.iso === selected}
                    tabindex={cell.iso === selected ? 0 : -1}
                    disabled={cell.iso < firstCalendarDate || cell.iso > lastCalendarDate}
                    data-date={cell.iso}
                    onclick={() => selectDate(cell.iso, true)}
                    onkeydown={(event) => navigateDays(event, cell.date)}
                  >
                    <span class="day-numbers" aria-hidden="true">
                      <span class="gregorian-day">{dayNumber.format(cell.date.getUTCDate())}</span>
                      {#if calendarDay}<span class="hijri-day">{dayNumber.format(calendarDay.hijri.day)}</span>{/if}
                    </span>
                    <span class="day-marks" aria-hidden="true">
                      {#if hasObservance}<span class="observance-mark"></span>{/if}
                      {#if hasAgenda}<span class="agenda-mark"></span>{/if}
                    </span>
                  </button>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    <aside class="np-surface day-panel" aria-label={formatDate.format(toCivilDate(selected))}>
      <div class="day-heading">
        <div>
          <h2>{formatDate.format(toCivilDate(selected))}</h2>
          {#if activeDay}<p>{hijriLabel(activeDay.hijri)}</p>{/if}
        </div>
        {#if activeDay?.moon_phase}
          {@const phase = calendarDayLabel(locale, activeDay.moon_phase)}
          <span class="moon-icon" role="img" aria-label={`${copy.moonPhase}: ${phase}`} title={phase}>{lunarIcons[activeDay.moon_phase.toLowerCase()] ?? "☾"}</span>
        {/if}
      </div>
      {#if activeDay?.observances.length}
        <ul class="observances" aria-label={copy.events}>
          {#each activeDay.observances as observance (observance)}<li dir="auto">{calendarDayLabel(locale, observance)}</li>{/each}
        </ul>
      {/if}

      {#if detailsLoading}
        <p class="status" role="status">{copy.loading}</p>
      {:else}
        <div class="detail-group">
          <h3>{$t("prayerTimetable")}</h3>
          {#if detailError}
            <p class="notice" role="alert" dir="auto">{detailError}</p>
            <button type="button" class="outline-button" onclick={loadDetail}>{$t("retry")}</button>
          {:else if detail?.prayers}
            <dl class="day-prayers">
              {#each prayerKeys as key (key)}
                <div><dt>{prayerName(locale, key)}</dt><dd><bdi>{formatTime(detail.prayers[key])}</bdi></dd></div>
              {/each}
              {#if detail.qiyam}
                <div class="qiyam-row">
                  <dt>{copy.qiyam}<small>{copy.qiyamEnd} <bdi>{formatTime(detail.qiyam.end)}</bdi></small></dt>
                  <dd><bdi>{formatTime(detail.qiyam.start)}</bdi></dd>
                </div>
              {/if}
            </dl>
          {:else}
            <p class="status">{$t("unavailable")}</p>
          {/if}
        </div>

        <div class="detail-group">
          <div class="agenda-heading">
            <h3>{copy.agenda}</h3>
            <a class="outline-button" href={`/agenda?date=${selected}`}>{copy.add}</a>
          </div>
          {#if agendaError}
            <p class="notice" role="alert" dir="auto">{agendaError}</p>
            <button type="button" class="outline-button" onclick={loadDetail}>{$t("retry")}</button>
          {:else if agenda.length}
            <ul class="day-agenda">
              {#each agenda as item (item.id)}
                <li>
                  <a href={`/agenda?date=${selected}&edit=${encodeURIComponent(item.id ?? "")}`}><bdi>{item.title}</bdi></a>
                  {#if item.fajr_offset_minutes !== null}
                    <span class="offset">{fajrOffsetLabel(copy, dayNumber, item.fajr_offset_minutes)}</span>
                  {:else if item.time}
                    <time datetime={item.time}><bdi>{formatTime(item.time)}</bdi></time>
                  {/if}
                </li>
              {/each}
            </ul>
          {:else}
            <p class="status">{copy.noEvents}</p>
          {/if}
        </div>
      {/if}
    </aside>
  </div>
</section>

<style>
  .calendar {
    width: min(100%, 75rem);
    min-inline-size: 0;
    margin-inline: auto;
    padding-block-end: 1rem;
  }
  .calendar-header, .month-header, .day-heading, .agenda-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: .75rem;
  }
  .calendar-header { margin-block-end: 1.1rem; }
  h1, h2, h3, p, dl, dd, ul { margin: 0; }
  h1 {
    font-size: clamp(1.8rem, 1.5rem + 1.1vw, 2.4rem);
    font-weight: 720;
    letter-spacing: -.04em;
    line-height: 1.12;
  }
  h2 { font-size: 1.12rem; font-weight: 700; line-height: 1.3; }
  h3 { font-size: .83rem; font-weight: 680; }
  .calendars, .month-title p, .day-heading p, .status, .offset { color: var(--text-muted); }
  .calendars { margin-block-start: .3rem; }
  .calendar-layout {
    display: grid;
    grid-template-columns: minmax(0, 1.85fr) minmax(13.5rem, 1fr);
    gap: .9rem;
    align-items: start;
  }
  .month-panel, .day-panel { min-inline-size: 0; padding: clamp(.65rem, 1.45vw, 1.15rem); }
  .month-header { flex-wrap: wrap; margin-block-end: .75rem; }
  .month-title p, .day-heading p { margin-block-start: .22rem; font-size: .82rem; }
  .month-controls { display: flex; gap: .25rem; align-items: center; }
  .outline-button {
    border: 1px solid var(--hairline);
    border-radius: .48rem;
    color: var(--text-main);
    background: var(--surface-bg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: .4rem;
    min-block-size: 2rem;
    padding-inline: .6rem;
    font-size: .76rem;
    font-weight: 620;
    text-decoration: none;
    cursor: pointer;
  }
  .outline-button:hover, .day-cell:hover { border-color: var(--accent-border); background: var(--accent-soft); }
  button:disabled { cursor: default; opacity: .5; }
  .month-arrow { font-size: 1.3rem; min-inline-size: 2rem; line-height: 1; }
  table { table-layout: fixed; border-collapse: separate; border-spacing: .2rem; margin: -.2rem; inline-size: calc(100% + .4rem); }
  th { color: var(--text-muted); font-size: .72rem; font-weight: 570; padding-block-end: .22rem; overflow-wrap: anywhere; }
  td { padding: 0; }
  .day-cell {
    inline-size: 100%;
    min-block-size: clamp(2.8rem, 5.3vw, 4rem);
    display: flex;
    flex-direction: column;
    gap: .3rem;
    padding: .35rem clamp(.24rem, .6vw, .5rem);
    color: var(--text-main);
    background: transparent;
    border: 1px solid var(--hairline);
    border-radius: .45rem;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .day-numbers { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: baseline; gap: 0 .13rem; inline-size: 100%; line-height: 1.2; }
  .gregorian-day { font-weight: 680; }
  .hijri-day { color: var(--text-muted); font-size: .69rem; }
  .day-cell.outside { color: var(--text-muted); border-color: transparent; }
  .day-cell[aria-current="date"] .gregorian-day { color: var(--accent); text-decoration: underline; text-underline-offset: .18em; }
  .day-cell[aria-pressed="true"] { border-color: var(--accent); background: var(--accent-soft); }
  .day-marks { display: flex; gap: .2rem; align-items: center; margin-block-start: auto; min-block-size: .35rem; }
  .day-marks span { display: inline-block; inline-size: .33rem; block-size: .33rem; border-radius: 50%; }
  .observance-mark { border: 1px solid var(--accent); }
  .agenda-mark { background: var(--accent); }
  .day-heading { align-items: start; }
  .moon-icon {
    color: var(--accent);
    background: var(--accent-soft);
    border: 1px solid var(--accent-border);
    display: grid;
    place-items: center;
    inline-size: 2.2rem;
    aspect-ratio: 1;
    border-radius: 50%;
    font-size: 1.2rem;
    flex: none;
  }
  .observances, .day-agenda { list-style: none; padding: 0; }
  .observances { margin-block-start: .75rem; display: flex; flex-wrap: wrap; gap: .3rem; }
  .observances li { background: var(--accent-soft); border-radius: .32rem; padding: .18rem .42rem; font-size: .74rem; }
  .detail-group { margin-block-start: .9rem; padding-block-start: .75rem; border-block-start: 1px solid var(--hairline); }
  .day-prayers { padding-block-start: .3rem; }
  .day-prayers > div, .day-agenda li {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: .6rem;
    padding-block: .25rem;
    font-size: .8rem;
  }
  .day-prayers dt::first-letter { text-transform: uppercase; }
  .day-prayers dd, .day-agenda time { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .qiyam-row { border-block-start: 1px solid var(--hairline); margin-block-start: .3rem; padding-block-start: .45rem !important; }
  .qiyam-row small { display: block; color: var(--text-muted); font-size: .67rem; margin-block-start: .1rem; }
  .status { font-size: .8rem; padding-block-start: .38rem; }
  .notice { color: var(--danger); display: flex; flex-wrap: wrap; align-items: center; gap: .5rem; font-size: .8rem; margin-block: .45rem; overflow-wrap: anywhere; }
  .day-agenda li a { color: var(--accent); overflow-wrap: anywhere; text-decoration: underline; text-underline-offset: .15em; }
  @media (max-width: 52rem) {
    .calendar-layout { grid-template-columns: minmax(0, 1fr); }
  }
  @media (max-width: 27rem) {
    .month-panel { padding: .5rem; }
    .day-cell { min-block-size: 2.7rem; }
    .day-numbers { display: grid; justify-items: start; gap: .12rem; }
  }
</style>

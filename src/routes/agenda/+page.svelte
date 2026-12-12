<script lang="ts">
  import { onMount, tick } from "svelte";
  import { page } from "$app/state";
  import {
    calendarText, civilMonthNames, dateQuery, fajrOffsetLabel, hijriMonthNames, localISO,
    type AgendaItem, type CalendarMonth,
  } from "$lib/calendar-view";
  import { invoke } from "$lib/desktop/api";
  import { languageDirection, wallTimeFormatter } from "$lib/locales";
  import { clockFormat, language, t } from "$lib/stores";
  import type { AppConfig } from "$lib/types";

  const copy = $derived(calendarText($language));
  const rtl = $derived(languageDirection($language) === "rtl");
  const formatNumber = $derived(new Intl.NumberFormat($language, { useGrouping: false }));
  const formatTime = $derived(wallTimeFormatter($language, $clockFormat));
  const gregorianMonths = $derived(civilMonthNames($language));
  const hijriMonths = $derived(hijriMonthNames($language));
  const recurrenceOptions: AgendaItem["recurrence"][] = ["once", "daily", "weekly", "yearly"];

  const initialDate = localISO();
  let date = $state(initialDate);
  let draft = $state<AgendaItem | null>(null);
  let items = $state<AgendaItem[]>([]);
  let gregorianDate = $state(initialDate);
  let timeMode = $state<"fixed" | "fajr">("fixed");
  let fajrMinutes = $state(30);
  let titleField = $state<HTMLInputElement>();
  let form = $state<HTMLFormElement>();
  let loading = $state(true);
  let saving = $state(false);
  let updatingDate = $state(false);
  let loadError = $state("");
  let formError = $state("");
  let deleteError = $state("");
  let pendingDelete = $state<string | null>(null);
  let saved = $state(false);
  let previewing = $state<number | null>(null);
  let previewSequence = 0;
  let previewBusy = $state(false);
  let disposed = false;
  let activeMonth: CalendarMonth | undefined;

  function gregorianFields(iso: string) {
    const [year, month, day] = iso.split("-").map(Number);
    return { year, month, day };
  }

  function agendaISO(item: AgendaItem) {
    return [String(item.year).padStart(4, "0"), String(item.month).padStart(2, "0"), String(item.day).padStart(2, "0")].join("-");
  }

  function itemDate(item: AgendaItem) {
    const months = item.calendar === "hijri" ? hijriMonths : gregorianMonths;
    return `${formatNumber.format(item.day)} ${months[item.month - 1]} ${formatNumber.format(item.year)}`;
  }

  async function calendarForDate(iso: string) {
    if (activeMonth?.days.some((day) => day.date === iso)) return activeMonth;
    const { year, month } = gregorianFields(iso);
    activeMonth = await invoke<CalendarMonth>("get_calendar_month", { year, month });
    return activeMonth;
  }

  async function loadAgenda() {
    loading = true;
    loadError = "";
    try {
      const result = await invoke<AgendaItem[]>("get_agenda");
      if (!disposed) items = result;
    } catch (error) {
      if (!disposed) loadError = String(error);
    } finally {
      if (!disposed) loading = false;
    }
  }

  async function focusEditor() {
    await tick();
    form?.scrollIntoView({ block: "nearest" });
    titleField?.focus({ preventScroll: true });
  }

  function start(kind: AgendaItem["kind"], preset?: "suhoor" | "wird") {
    if (loading || saving || updatingDate || previewBusy) return;
    void stopPreview();
    saved = false;
    formError = "";
    pendingDelete = null;
    gregorianDate = date;
    timeMode = preset === "suhoor" ? "fajr" : "fixed";
    fajrMinutes = 30;
    draft = {
      title: preset ? copy[preset] : "",
      kind,
      calendar: "gregorian",
      ...gregorianFields(date),
      time: kind === "alarm" ? (preset === "wird" ? "07:00" : "09:00") : null,
      recurrence: preset ? "daily" : "once",
      enabled: true,
      play_sound: kind === "alarm",
      sound_path: null,
      fajr_offset_minutes: null,
    };
    void focusEditor();
  }

  function edit(item: AgendaItem) {
    if (saving || updatingDate || previewBusy) return;
    void stopPreview();
    saved = false;
    formError = "";
    pendingDelete = null;
    gregorianDate = item.calendar === "gregorian" ? agendaISO(item) : date;
    timeMode = item.fajr_offset_minutes === null ? "fixed" : "fajr";
    fajrMinutes = Math.abs(item.fajr_offset_minutes ?? -30);
    draft = { ...item };
    void focusEditor();
  }

  async function changeCalendar(event: Event) {
    const select = event.currentTarget as HTMLSelectElement;
    const calendar = select.value as AgendaItem["calendar"];
    if (!draft || calendar === draft.calendar) return;
    if (!dateQuery(gregorianDate)) gregorianDate = date;
    if (calendar === "gregorian") {
      draft = { ...draft, calendar, ...gregorianFields(gregorianDate) };
      return;
    }
    updatingDate = true;
    formError = "";
    try {
      const result = await calendarForDate(gregorianDate);
      const hijri = result.days.find((day) => day.date === gregorianDate)?.hijri;
      if (!hijri) throw new Error(copy.invalidDate);
      if (!disposed && draft) {
        draft = { ...draft, calendar, year: hijri.year, month: hijri.month, day: hijri.day };
      }
    } catch (error) {
      if (!disposed) {
        if (draft) select.value = draft.calendar;
        formError = String(error);
      }
    } finally {
      if (!disposed) updatingDate = false;
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft || saving || updatingDate || previewBusy) return;
    saved = false;
    formError = "";
    if (draft.calendar === "gregorian" && !dateQuery(gregorianDate)) {
      formError = copy.invalidDate;
      return;
    }
    const relative = draft.kind === "alarm" && timeMode === "fajr";
    const item: AgendaItem = {
      ...draft,
      ...(draft.calendar === "gregorian" ? gregorianFields(gregorianDate) : {}),
      title: draft.title.trim(),
      time: relative ? null : draft.time || null,
      fajr_offset_minutes: relative ? -fajrMinutes : null,
      play_sound: draft.kind === "alarm" && draft.play_sound,
      sound_path: draft.kind === "alarm" ? draft.sound_path : null,
    };
    saving = true;
    try {
      const result = await invoke<AgendaItem>("save_agenda_item", { item });
      if (disposed) return;
      const exists = items.some((entry) => entry.id === result.id);
      items = exists ? items.map((entry) => entry.id === result.id ? result : entry) : [...items, result];
      draft = null;
      saved = true;
      void stopPreview();
    } catch (error) {
      if (!disposed) formError = String(error);
    } finally {
      if (!disposed) saving = false;
    }
  }

  async function remove(id: string) {
    if (saving || updatingDate || previewBusy) return;
    saving = true;
    deleteError = "";
    saved = false;
    try {
      await invoke("delete_agenda_item", { id });
      if (disposed) return;
      items = items.filter((item) => item.id !== id);
      pendingDelete = null;
      if (draft?.id === id) closeEditor();
    } catch (error) {
      if (!disposed) deleteError = String(error);
    } finally {
      if (!disposed) saving = false;
    }
  }

  function closeEditor() {
    draft = null;
    formError = "";
    void stopPreview();
  }

  async function chooseSound() {
    if (!draft || previewBusy) return;
    formError = "";
    await stopPreview();
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({
        multiple: false,
        filters: [{ name: copy.playSound, extensions: ["wav", "mp3"] }],
      });
      if (!disposed && draft && typeof path === "string") draft.sound_path = path;
    } catch (error) {
      if (!disposed) formError = String(error);
    }
  }

  async function stopPreview() {
    if (!previewing) return;
    previewing = null;
    await invoke("stop_audio").catch(() => {});
  }

  async function preview() {
    if (!draft || previewBusy) return;
    if (previewing) {
      await stopPreview();
      return;
    }
    formError = "";
    previewBusy = true;
    const customPath = draft.sound_path;
    try {
      const config = await invoke<AppConfig>("get_config");
      if (disposed) return;
      const sequence = ++previewSequence;
      previewing = sequence;
      void invoke("play_reminder_sound", {
        customPath, volume: config.audio.global_volume, waitForEnd: true,
      }).catch((error) => {
        if (previewing === sequence) formError = String(error);
      }).finally(() => {
        if (previewing === sequence) previewing = null;
      });
    } catch (error) {
      if (!disposed) formError = String(error);
    } finally {
      if (!disposed) previewBusy = false;
    }
  }

  onMount(() => {
    const selected = dateQuery(page.url.searchParams.get("date"));
    const editID = page.url.searchParams.get("edit");
    if (selected) date = selected;
    else void calendarForDate(date).then((result) => {
      if (!disposed) date = result.today;
    }).catch(() => {});
    void loadAgenda().then(() => {
      if (disposed || draft) return;
      const item = editID && items.find((entry) => entry.id === editID);
      if (item) edit(item);
      else if (selected && !editID) start("event");
    });
    return () => {
      disposed = true;
      void stopPreview();
    };
  });
</script>

<svelte:head>
  <title>{copy.agenda} · NanoPrayer</title>
</svelte:head>

<section class="agenda">
  <header class="page-heading">
    <div>
      <h1>{copy.agenda}</h1>
      <p>{copy.locationTime}</p>
    </div>
    <a class="outline-button" href={`/schedule?date=${date}`}>{copy.calendar} <span aria-hidden="true">{rtl ? "←" : "→"}</span></a>
  </header>

  <div class="agenda-layout">
    <section class="np-surface panel agenda-panel" aria-label={copy.agenda}>
      <div class="new-actions">
        <button type="button" class="primary-button" disabled={loading || saving || updatingDate || previewBusy} onclick={() => start("event")}>{copy.newEvent}</button>
        <button type="button" class="outline-button" disabled={loading || saving || updatingDate || previewBusy} onclick={() => start("alarm")}>{copy.newAlarm}</button>
      </div>
      <div class="presets">
        <button type="button" class="preset" disabled={loading || saving || updatingDate || previewBusy} onclick={() => start("alarm", "suhoor")}>
          <span aria-hidden="true">☾</span> {copy.suhoor}
        </button>
        <button type="button" class="preset" disabled={loading || saving || updatingDate || previewBusy} onclick={() => start("alarm", "wird")}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true">
            <path d="M12 6c-2.5-2.4-5.5-2.7-9-1v13c3.5-1.7 6.5-1.4 9 1 2.5-2.4 5.5-2.7 9-1V5c-3.5-1.7-6.5-1.4-9 1v13" />
          </svg>
          {copy.wird}
        </button>
      </div>

      {#if saved}<p role="status" class="saved">{copy.saved}</p>{/if}
      {#if loadError}
        <p class="error" role="alert" dir="auto">{loadError}</p>
        <button type="button" class="outline-button" onclick={loadAgenda}>{$t("retry")}</button>
      {:else if loading}
        <p class="empty" role="status">{copy.loading}</p>
      {:else if !items.length}
        <p class="empty">{copy.empty}</p>
      {:else}
        <ul class="agenda-items">
          {#each items as item (item.id)}
            <li>
              <div class="item-summary">
                <span class="item-icon" aria-hidden="true">
                  {#if item.kind === "alarm"}
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7">
                      <circle cx="12" cy="13" r="7" /><path d="M12 9v4l3 2M3 6l3-3m12 0 3 3" />
                    </svg>
                  {:else}
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7">
                      <rect x="4" y="5" width="16" height="15" rx="2" /><path d="M8 3v4m8-4v4M4 10h16m-11 4h2" />
                    </svg>
                  {/if}
                </span>
                <div class="item-info">
                  <h3><bdi>{item.title}</bdi></h3>
                  <p>
                    {copy[item.kind]} <span aria-hidden="true">·</span> {itemDate(item)}
                    {#if item.time}<span aria-hidden="true">·</span> <bdi>{formatTime(item.time)}</bdi>{/if}
                    {#if item.fajr_offset_minutes !== null}
                      <span aria-hidden="true">·</span> {fajrOffsetLabel(copy, formatNumber, item.fajr_offset_minutes)}
                    {/if}
                  </p>
                  {#if item.recurrence !== "once" || !item.enabled}
                    <p>{item.recurrence !== "once" ? copy[item.recurrence] : ""}{item.recurrence !== "once" && !item.enabled ? " · " : ""}{item.enabled ? "" : copy.disabled}</p>
                  {/if}
                </div>
              </div>
              {#if item.id && pendingDelete === item.id}
                <div class="item-actions" aria-label={copy.confirmDelete}>
                  <span>{copy.confirmDelete}</span>
                  <button type="button" class="outline-button danger" disabled={saving} onclick={() => remove(item.id!)}>{copy.delete}</button>
                  <button type="button" class="outline-button" disabled={saving} onclick={() => { pendingDelete = null; deleteError = ""; }}>{copy.cancel}</button>
                </div>
                {#if deleteError}<p class="error" role="alert" dir="auto">{deleteError}</p>{/if}
              {:else}
                <div class="item-actions">
                  <button type="button" class="outline-button" onclick={() => edit(item)} aria-label={`${copy.edit}: ${item.title}`}>{copy.edit}</button>
                  <button type="button" class="text-button" disabled={saving} onclick={() => { pendingDelete = item.id ?? null; deleteError = ""; }} aria-label={`${copy.delete}: ${item.title}`}>{copy.delete}</button>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if draft}
      <form class="np-surface panel editor" aria-label={draft.id ? (draft.kind === "event" ? copy.editEvent : copy.editAlarm) : (draft.kind === "event" ? copy.newEvent : copy.newAlarm)} bind:this={form} onsubmit={save}>
        <div class="editor-heading">
          <h2>{draft.id ? (draft.kind === "event" ? copy.editEvent : copy.editAlarm) : (draft.kind === "event" ? copy.newEvent : copy.newAlarm)}</h2>
          <label class="switch-label"><input type="checkbox" bind:checked={draft.enabled} /> {copy.enabled}</label>
        </div>

        <fieldset disabled={saving || updatingDate || previewBusy}>
          <label>
            <span>{copy.title}</span>
            <input bind:this={titleField} bind:value={draft.title} maxlength={120} dir="auto" required />
          </label>

          <div class="field-row">
            <label>
              <span>{copy.calendar}</span>
              <select value={draft.calendar} onchange={changeCalendar}>
                <option value="gregorian">{copy.gregorian}</option>
                <option value="hijri">{copy.hijri}</option>
              </select>
            </label>
            <label>
              <span>{copy.recurrence}</span>
              <select bind:value={draft.recurrence}>
                {#each recurrenceOptions as option (option)}<option value={option}>{copy[option]}</option>{/each}
              </select>
            </label>
          </div>

          {#if draft.calendar === "gregorian"}
            <label>
              <span>{$t("day")}</span>
              <input type="date" bind:value={gregorianDate} required />
            </label>
          {:else}
            <div class="hijri-date">
              <label>
                <span>{copy.year}</span>
                <input type="number" min="1" max="9999" bind:value={draft.year} required />
              </label>
              <label>
                <span>{copy.month}</span>
                <select bind:value={draft.month}>
                  {#each hijriMonths as name, index (name)}<option value={index + 1}>{name}</option>{/each}
                </select>
              </label>
              <label>
                <span>{$t("day")}</span>
                <input type="number" min="1" max="30" bind:value={draft.day} required />
              </label>
            </div>
          {/if}

          {#if draft.kind === "alarm"}
            <label>
              <span>{copy.timing}</span>
              <select bind:value={timeMode}>
                <option value="fixed">{copy.fixedTime}</option>
                <option value="fajr">{copy.beforeFajr}</option>
              </select>
            </label>
          {/if}

          {#if draft.kind === "alarm" && timeMode === "fajr"}
            <label>
              <span>{copy.fajrMinutes}</span>
              <input type="number" min="0" max="180" bind:value={fajrMinutes} required />
            </label>
          {:else}
            <label>
              <span>{copy.time}</span>
              <input type="time" value={draft.time ?? ""} oninput={(event) => { if (draft) draft.time = event.currentTarget.value; }} required={draft.kind === "alarm"} />
            </label>
          {/if}

          {#if draft.kind === "alarm"}
            <label class="switch-label">
              <input type="checkbox" checked={draft.play_sound} onchange={(event) => {
                if (!draft) return;
                draft.play_sound = event.currentTarget.checked;
                if (!draft.play_sound) void stopPreview();
              }} /> {copy.playSound}
            </label>
            {#if draft.play_sound}
              <div class="sound-options">
                <span class="sound-name" dir="auto" title={draft.sound_path ?? undefined}>{draft.sound_path?.split(/[\\/]/).at(-1) ?? copy.builtInSound}</span>
                <div class="sound-buttons">
                  <button type="button" class="outline-button" onclick={chooseSound}>{copy.chooseSound}</button>
                  <button type="button" class="outline-button" onclick={preview}>{previewing ? copy.stopPreview : $t("preview")}</button>
                  {#if draft.sound_path}
                    <button type="button" class="text-button" onclick={() => { void stopPreview(); if (draft) draft.sound_path = null; }}>{copy.builtInSound}</button>
                  {/if}
                </div>
              </div>
            {/if}
          {/if}
        </fieldset>

        {#if formError}<p class="error" role="alert" dir="auto">{formError}</p>{/if}
        <div class="editor-actions">
          <button type="submit" class="primary-button" disabled={saving || updatingDate || previewBusy || !draft.title.trim()}>{$t("save")}</button>
          <button type="button" class="outline-button" disabled={saving || updatingDate || previewBusy} onclick={closeEditor}>{copy.cancel}</button>
        </div>
      </form>
    {/if}
  </div>
</section>

<style>
  .agenda { inline-size: min(100%, 72rem); margin-inline: auto; padding-block-end: 1rem; }
  h1, h2, h3, p, ul { margin: 0; }
  h1 { font-size: clamp(1.8rem, 1.5rem + 1.1vw, 2.4rem); font-weight: 720; letter-spacing: -.04em; line-height: 1.12; }
  h2 { font-size: 1.08rem; font-weight: 700; }
  h3 { font-size: .93rem; font-weight: 670; }
  .page-heading, .editor-heading { display: flex; justify-content: space-between; align-items: center; gap: .75rem; }
  .page-heading { margin-block-end: 1.1rem; }
  .page-heading p, .item-info p, .sound-name, .empty { color: var(--text-muted); }
  .page-heading p { margin-block-start: .3rem; }
  .agenda-layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: .85rem; align-items: start; }
  .agenda-layout:has(.editor) { grid-template-columns: minmax(0, 1.14fr) minmax(17rem, 1fr); }
  .panel { padding: clamp(.75rem, 1.45vw, 1.2rem); min-inline-size: 0; }
  .new-actions, .presets, .item-actions, .sound-buttons, .editor-actions {
    display: flex; align-items: center; flex-wrap: wrap; gap: .4rem;
  }
  .presets { margin-block-start: .6rem; }
  .outline-button, .primary-button, .text-button, .preset {
    display: inline-flex; align-items: center; justify-content: center; gap: .4rem;
    border: 1px solid var(--hairline); border-radius: .48rem; min-block-size: 2rem;
    padding-inline: .6rem; color: var(--text-main); font-size: .78rem; font-weight: 620;
    background: var(--surface-bg); text-decoration: none; cursor: pointer;
  }
  .primary-button { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  .primary-button:hover { background: var(--accent-strong); border-color: var(--accent-strong); }
  .text-button { background: transparent; border-color: transparent; }
  .outline-button:hover, .text-button:hover, .preset:hover { background: var(--accent-soft); border-color: var(--accent-border); }
  button:disabled { cursor: default; opacity: .55; }
  .preset { min-block-size: 1.8rem; color: var(--accent); font-size: .74rem; }
  .preset svg { width: .92rem; height: .92rem; }
  .preset span { font-size: 1rem; line-height: 1; }
  .empty { padding-block-start: 1.05rem; }
  .saved { margin-block-start: .75rem; color: var(--accent); font-size: .8rem; }
  .agenda-items { list-style: none; padding: 0; margin-block-start: .9rem; }
  .agenda-items li {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between;
    gap: .55rem; padding-block: .65rem; border-block-start: 1px solid var(--hairline);
  }
  .item-summary { display: flex; gap: .55rem; align-items: flex-start; min-inline-size: 0; }
  .item-info { min-inline-size: 0; overflow-wrap: anywhere; }
  .item-info p { font-size: .75rem; margin-block-start: .1rem; }
  .item-icon {
    display: grid; place-items: center; inline-size: 1.85rem; aspect-ratio: 1;
    border: 1px solid var(--accent-border); background: var(--accent-soft);
    color: var(--accent); border-radius: .44rem; flex: none;
  }
  .item-icon svg { inline-size: 1.05rem; block-size: 1.05rem; }
  .item-actions .outline-button, .item-actions .text-button { min-block-size: 1.75rem; font-size: .74rem; }
  .item-actions span { color: var(--text-muted); font-size: .78rem; }
  .editor { display: grid; gap: .85rem; }
  .editor fieldset { padding: 0; margin: 0; border: 0; min-inline-size: 0; display: grid; gap: .6rem; }
  .editor label { display: grid; gap: .18rem; min-inline-size: 0; font-size: .8rem; }
  .editor label:not(.switch-label) span { font-weight: 600; }
  .editor .switch-label { display: flex; align-items: center; gap: .33rem; }
  .editor input:not([type="checkbox"]), .editor select {
    inline-size: 100%; min-inline-size: 0; color: var(--text-main); font: inherit;
    padding: .42rem  .45rem; min-block-size: 2.1rem;
    background: var(--canvas); border: 1px solid var(--hairline); border-radius: .4rem;
  }
  .editor input[type="checkbox"] { accent-color: var(--accent); }
  .field-row, .hijri-date { display: grid; gap: .42rem; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .hijri-date { grid-template-columns: minmax(0, .66fr) minmax(0, 1.45fr) minmax(0, .58fr); }
  .sound-options { display: grid; gap: .36rem; border: 1px solid var(--hairline); border-radius: .45rem; padding: .45rem; }
  .sound-name { font-size: .75rem; overflow: hidden; text-overflow: ellipsis; }
  .danger, .error { color: var(--danger); }
  .error { margin-block: .35rem; font-size: .8rem; overflow-wrap: anywhere; }
  @media (max-width: 54rem) {
    .agenda-layout:has(.editor) { grid-template-columns: minmax(0, 1fr); }
    .editor { grid-row: 1; }
  }
  @media (max-width: 27rem) {
    .page-heading { flex-wrap: wrap; }
  }
</style>

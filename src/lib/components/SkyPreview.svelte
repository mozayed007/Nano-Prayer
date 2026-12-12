<script lang="ts">
  import { onMount } from "svelte";
  import { calendarDayLabel, calendarText } from "$lib/calendar-view";
  import { skyAt, type skyDay } from "$lib/sky";
  import { clockFormat, language } from "$lib/stores";
  import type { Coordinates } from "$lib/types";
  import PrayerSky from "./PrayerSky.svelte";

  let { day, coordinates, timeZone, location, close }: {
    day: ReturnType<typeof skyDay>;
    coordinates: Coordinates;
    timeZone?: string;
    location: string;
    close: () => void;
  } = $props();

  let selected = $state<number>();
  let slider = $state<HTMLInputElement>();
  const minute = $derived(selected ?? day.current);
  const sky = $derived(skyAt(new Date(minute * 60_000), coordinates));
  const copy = $derived(calendarText($language));
  const clock = $derived(new Intl.DateTimeFormat($language, {
    timeZone,
    hourCycle: $clockFormat === "hour24" ? "h23" : "h12",
    hour: $clockFormat === "hour24" ? "2-digit" : "numeric",
    minute: "2-digit",
    timeZoneName: day.last - day.first >= 1440 ? "shortOffset" : undefined,
  }));
  const percent = $derived(new Intl.NumberFormat($language, { style: "percent" }));
  const time = $derived(clock.format(minute * 60_000));

  onMount(() => slider?.focus({ preventScroll: true }));
</script>

<svelte:window onkeydown={(event) => {
  if (event.key === "Escape" && !event.defaultPrevented) close();
}} />

<div class="scene">
  <div class="heading">
    <h2 id="sky-preview">{copy.skyPreview}</h2>
    <button type="button" onclick={close}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M4 10a8 8 0 1 1 2 8M4 4v6h6" />
      </svg>
      {copy.live}
    </button>
  </div>
  <bdi class="time">{time}</bdi>
  <div class="details">
    <bdi class="city" title={location}>{location}</bdi>
    <span>{calendarDayLabel($language, sky.moon.phase)} <bdi>{percent.format(sky.moon.fraction)}</bdi></span>
  </div>
  <PrayerSky {sky} />
</div>

<div class="controls">
  <input
    bind:this={slider}
    type="range"
    min={day.first}
    max={day.last}
    step="1"
    value={minute}
    style:--colors={day.track}
    aria-label={copy.skyPreview}
    aria-valuetext={time}
    oninput={(event) => selected = event.currentTarget.valueAsNumber}
  />
  <div class="events">
    {#each day.shortcuts as event (event.name)}
      {@const eventTime = clock.format(event.minute * 60_000)}
      <button
        type="button"
        title={eventTime}
        aria-pressed={event.minute === minute}
        onclick={() => selected = event.minute}
      >
        {copy[event.name]}
        <bdi>{eventTime}</bdi>
      </button>
    {/each}
  </div>
</div>

<style>
  .scene {
    flex: 1;
    position: relative;
    isolation: isolate;
    color: white;
    padding: clamp(1rem, 2.6cqi, 2rem);
    padding-bottom: 50.4%;
  }
  .heading, .details, .heading button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: .5rem;
  }
  h2 { font-weight: 550; font-size: 1rem; }
  .heading button {
    border-radius: 2rem;
    border: 1px solid #ffffff52;
    padding: .35rem .75rem;
    background: #10183755;
    font-size: .85rem;
    font-weight: 550;
  }
  .heading button:hover { background: #10183799; }
  .heading button:focus-visible { outline-color: white; }
  .time { display: block; font-size: clamp(2rem, 4.8cqi, 3.4rem); line-height: 1.2; margin-block: .4rem; font-weight: 650; }
  .details { font-size: .875rem; margin-bottom: .6rem; }
  .city { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .details span { flex: none; }
  .controls { padding: .75rem .875rem .875rem; container-type: inline-size; }
  input { display: block; width: 100%; height: 1.5rem; accent-color: var(--accent); cursor: pointer; }
  @media (forced-colors: none) {
    input { appearance: none; background: transparent; --direction: to right; }
    input:dir(rtl) { --direction: to left; }
    input::-webkit-slider-runnable-track {
      height: .625rem;
      border-radius: 1rem;
      background: linear-gradient(var(--direction), var(--colors));
      box-shadow: inset 0 0 0 1px var(--accent-border);
    }
    input::-webkit-slider-thumb {
      appearance: none;
      width: 1.25rem;
      height: 1.25rem;
      margin-top: -.3125rem;
      border-radius: 50%;
      background: white;
      border: 3px solid #233455;
      box-shadow: 0 0 0 1px #fff, 0 1px 4px #10193670;
    }
  }
  .events { display: flex; gap: .15rem; margin-block-start: .375rem; flex-wrap: wrap; }
  .events button {
    flex: 1 1 auto;
    font-size: .78rem;
    font-weight: 600;
    border-radius: .5rem;
    padding: .35rem .15rem;
  }
  .events button:hover { background: var(--surface-raised); }
  .events button[aria-pressed="true"] { color: var(--accent); background: var(--accent-soft); }
  .events bdi { display: block; font-size: .72rem; color: var(--text-muted); font-weight: 400; white-space: nowrap; }
  @container (max-width: 24rem) {
    .events bdi { display: none; }
    .events button { min-height: 2rem; }
  }
  @media (max-height: 680px) {
    .scene { padding-top: .75rem; }
    .controls { padding-block: .4rem; }
    .time { margin-block: .2rem; }
    .details { font-size: .8rem; }
  }
</style>

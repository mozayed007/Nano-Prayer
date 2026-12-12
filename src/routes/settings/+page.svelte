<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { page } from "$app/state";
  import { prayerKeys, prayerName } from "$lib/messages";
  import { invoke, openDialog, setAutostart } from "$lib/desktop/api";
  import { fade } from "svelte/transition";
  import { language, syncDesktopConfig, t, theme } from "$lib/stores";
  import { defaultAccent, defaultGradient, themeColor } from "$lib/appearance";
  import { normalizeLanguage, type Language } from "$lib/locales";
  import AppearancePalette from "$lib/components/AppearancePalette.svelte";
  import LanguagePicker from "$lib/components/LanguagePicker.svelte";
  import type { AppConfig, SavedLocation, VisualMode } from "$lib/types";

  let config = $state<AppConfig | null>(null);
  let baseline: AppConfig | null = null;
  let saving = $state(false);
  let saveFailed = $state(false);
  let retryAutostart = false;
  let saveStatusTimer: ReturnType<typeof setTimeout>;
  let selectedLanguage = $state<Language>("en");
  let activeTab = $state("location");
  let loading = $state(true);
  let saveStatus = $state("");

  // Location search state
  let searchQuery = $state("");
  type City = { name: string; country: string; latitude: number; longitude: number; timezone: string };
  let searchResults = $state<City[]>([]);
  let searchMessage = $state("");
  let searchRequest = 0;
  let searching = $state(false);
  let locating = $state(false);
  let detectionMessage = $state("");
  let detectionFailed = $state(false);

  const tabs = ["location", "calculation", "reminders", "appearance", "audio", "advanced"] as const;
  const themes = ["system", "light", "dark"] as const;

  const calculationMethods = [
    "MuslimWorldLeague",
    "Egyptian",
    "Karachi",
    "UmmAlQura",
    "Dubai",
    "MoonsightingCommittee",
    "NorthAmerica",
    "Kuwait",
    "Qatar",
    "Singapore",
    "Tehran",
    "Turkey",
  ];

  const asrMadhabs = ["Shafi", "Hanafi"];
  const highLatitudeRules = [
    "MiddleOfTheNight",
    "SeventhOfTheNight",
    "TwilightAngle",
  ];
  const prayerOrder: readonly string[] = [...prayerKeys, "qiyam"];
  let selectedPrayer = $state("fajr");
  let content = $state<HTMLDivElement>();

  function selectTab(tab: string) {
    activeTab = tab;
    content?.scrollTo(0, 0);
  }

  function prayerLabel(prayer: string) {
    return prayer === "qiyam" ? $t("qiyam") : prayerName($language, prayer);
  }

  function revealInvalidOffset(prayer: string, phase: string) {
    selectTab("reminders");
    selectedPrayer = prayer;
    void tick().then(() => document.getElementById("reminder-" + phase + "-" + prayer)?.focus());
  }

  function editConfig(saved: AppConfig) {
    config = saved;
    if (!saved.reminders[selectedPrayer]) {
      selectedPrayer = prayerOrder.find((prayer) => saved.reminders[prayer]) ?? "fajr";
    }
    selectedLanguage = normalizeLanguage(saved.appearance.language);
    config.appearance.accent_color = themeColor(saved.appearance.accent_color, defaultAccent);
    const gradient = saved.appearance.panel_gradient;
    config.appearance.panel_gradient = {
      enabled: gradient?.enabled === true,
      start_color: themeColor(gradient?.start_color, defaultGradient.start_color),
      end_color: themeColor(gradient?.end_color, defaultGradient.end_color),
    };
    baseline = $state.snapshot(config);
    syncDesktopConfig(saved);
  }

  async function loadConfig() {
    try {
      editConfig(await invoke<AppConfig>("get_config"));
    } catch (error) {
      saveStatus = "Could not load settings: " + error;
      saveFailed = true;
    } finally {
      loading = false;
    }
  }

  function togglePhase(prayer: string, phase: "before" | "after", enabled: boolean) {
    if (!config) return;
    const settings = config.reminders[prayer];
    const minutes = phase === "before" ? "minutes_before" : "minutes_after";
    settings[phase === "before" ? "before_enabled" : "after_enabled"] = enabled;
    const saved = baseline?.reminders[prayer]?.[minutes] ?? 0;
    if (!Number.isInteger(settings[minutes]) || settings[minutes] <= 0 ||
        (settings[minutes] > 60 && settings[minutes] !== saved)) {
      settings[minutes] = saved > 0 ? saved : phase === "before" ? 15 : 5;
    }
  }

  async function saveConfig() {
    if (!config || !baseline || saving) return;
    clearTimeout(saveStatusTimer);
    saving = true;
    saveFailed = false;
    try {
      for (const [prayer, reminder] of Object.entries(config.reminders)) {
        for (const phase of ["before", "after"] as const) {
          const minutes = reminder[`minutes_${phase}`];
          if (!reminder.enabled && (!Number.isInteger(minutes) || minutes < 1 || minutes > 60)) {
            // A hidden invalid input must not block saving a disabled prayer.
            const field = phase === "before" ? "minutes_before" : "minutes_after";
            reminder[field] = baseline.reminders[prayer][field];
            continue;
          }
          if (!Number.isInteger(minutes) || (reminder[`${phase}_enabled`] && minutes <= 0)) {
            revealInvalidOffset(prayer, phase);
            throw new Error(`Enter a positive whole number of minutes for the ${prayer} ${phase} reminder.`);
          }
          if (minutes > 60 && minutes !== baseline.reminders[prayer]?.[`minutes_${phase}`]) {
            revealInvalidOffset(prayer, phase);
            throw new Error(`Choose up to 60 minutes for the ${prayer} ${phase} reminder.`);
          }
        }
      }
      config.appearance.language = selectedLanguage;
      const applyAutostart = retryAutostart || config.advanced.auto_start !== baseline.advanced.auto_start;
      const saved = await invoke<AppConfig>("save_config", {
        config: $state.snapshot(config),
        baseline,
      });
      editConfig(saved);
      try {
        if (applyAutostart) await setAutostart(saved.advanced.auto_start);
        retryAutostart = false;
        saveStatus = $t("saved");
        saveStatusTimer = setTimeout(() => (saveStatus = ""), 3000);
      } catch (error) {
        retryAutostart = true;
        saveFailed = true;
        saveStatus = "Settings saved. Could not update Windows autostart: " + error;
      }
    } catch (error) {
      saveFailed = true;
      saveStatus = "Error saving: " + error;
    } finally {
      saving = false;
    }
  }

  async function detectLocation() {
    if (!config || locating) return;
    locating = true;
    detectionMessage = "";
    detectionFailed = false;
    try {
      const saved = await invoke<AppConfig>("detect_location");
      const location = saved.locations[saved.current_location_index];
      const index = config.locations.findIndex((entry) => entry.id === location.id);
      if (index < 0) config.locations.push(location);
      else config.locations[index] = location;
      config.current_location_index = index < 0 ? config.locations.length - 1 : index;
      syncDesktopConfig(saved);
      detectionMessage = location.name + " · " + location.timezone;
    } catch (error) {
      detectionMessage = String(error);
      detectionFailed = true;
    } finally {
      locating = false;
    }
  }

  function resetSearch() {
    searchRequest++;
    searching = false;
    searchResults = [];
    searchMessage = "";
  }

  async function searchCity() {
    const query = searchQuery.trim();
    if (query.length < 3 || searching) return;
    resetSearch();
    const request = searchRequest;
    searching = true;
    try {
      const cities = await invoke<City[]>("search_cities", { query });
      if (request !== searchRequest) return;
      searchResults = cities;
      if (!cities.length) searchMessage = "No cities found. Try a different spelling.";
    } catch (error) {
      if (request === searchRequest) searchMessage = "City search failed. " + error;
    } finally {
      if (request === searchRequest) searching = false;
    }
  }

  function addLocation(city: City) {
    if (!config) return;
    const newLoc: SavedLocation = {
      id: `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`,
      name: `${city.name}, ${city.country}`,
      coordinates: { latitude: city.latitude, longitude: city.longitude },
      timezone: city.timezone,
      is_favorite: false,
      is_default: config.locations.length === 0,
      calculation_method: null,
      notes: null,
      hijri_offset: null,
      hijri_auto_align: false,
    };
    config.locations = [...config.locations, newLoc];
    config.current_location_index = config.locations.length - 1;
    searchResults = [];
    searchQuery = "";
  }

  let alignBusy = $state(false);
  let alignStatus = $state("");

  async function autoAlignHijriForCurrentCity() {
    if (!config) return;
    alignBusy = true;
    alignStatus = "";
    try {
      const location = config.locations[config.current_location_index];
      if (!location || !baseline?.locations.some((city) => city.id === location.id)) {
        throw new Error("Save this city before aligning its Hijri date.");
      }
      const now = new Date();
      const parts = new Intl.DateTimeFormat("en-GB", {
        timeZone: location.timezone, day: "2-digit", month: "2-digit", year: "numeric",
      }).formatToParts(now);
      const date = ["day", "month", "year"].map((key) => parts.find((p) => p.type === key)?.value).join("-");
      const response = await fetch(`https://api.aladhan.com/v1/gToH/${date}`);
      if (!response.ok) throw new Error(`Aladhan HTTP ${response.status}`);
      const h = (await response.json()).data.hijri;
      const result = await invoke<{ offset: number; observed: string; location_name: string }>(
        "align_hijri_for_location", {
          locationId: location.id, observedYear: Number(h.year),
          observedMonth: h.month.number, observedDay: Number(h.day), autoAlign: true,
        },
      );
      location.hijri_offset = result.offset;
      location.hijri_auto_align = true;
      if (config.locations[config.current_location_index]?.id === location.id) {
        config.hijri_offset = result.offset;
      }
      alignStatus = `Aligned ${result.location_name}: offset ${result.offset}, observed ${result.observed}.`;
    } catch (error) {
      alignStatus = "Align failed: " + error;
    } finally {
      alignBusy = false;
    }
  }

  function removeLocation(index: number) {
    if (!config) return;
    const active = config.current_location_index;
    config.locations = config.locations.filter((_, i) => i !== index);
    config.current_location_index = index < active
      ? active - 1
      : Math.min(active, Math.max(0, config.locations.length - 1));
  }

  let bundledFajrNotice = $state<string | null>(null);

  type Track = "adhan" | "reminder";
  const tracks: Track[] = ["adhan", "reminder"];
  const isArabic = $derived($language === "ar");
  const copy = $derived(isArabic ? {
    before: "قبل الموعد", after: "بعد الموعد", minutes: "دقيقة", sound: "الصوت", adhan: "الأذان",
    master: "الصوت العام", volume: "صوت الصلاة", output: "مستوى التشغيل", alert: "صوت التذكير",
    resume: "متابعة", pause: "إيقاف مؤقت", stop: "إيقاف", browse: "اختيار ملف", reset: "إعادة الضبط",
  } : {
    before: "Before", after: "After", minutes: "min", sound: "Sound", adhan: "Adhan",
    master: "Global volume", volume: "Prayer volume", output: "Playback level", alert: "Before and after",
    resume: "Resume", pause: "Pause", stop: "Stop", browse: "Browse…", reset: "Reset",
  });
  const percent = $derived(new Intl.NumberFormat($language, { style: "percent", maximumFractionDigits: 2 }).format);
  let preview = $state<{ prayer: string; track: Track; paused: boolean } | null>(null);
  let previewError = $state("");
  let disposed = false;

  function defaultSoundLabel(prayer: string) {
    if (isArabic) {
      if (prayer === "qiyam") return "المنبّه الافتراضي";
      return prayer === "fajr" ? "أذان الفجر الافتراضي" : "الأذان الافتراضي";
    }
    if (prayer === "qiyam") return "Default Classic Alarm";
    return prayer === "fajr" ? "Default Fajr Adhan" : "Default Standard Adhan";
  }

  async function chooseSound(prayer: string, track: Track) {
    if (!config) return;
    previewError = "";
    try {
      const path = await openDialog();
      if (!path || disposed) return;
      const custom = track === "adhan"
        ? await invoke<string | null>("resolve_adhan_file", { prayer, path })
        : path;
      if (disposed) return;
      setSound(prayer, track, custom);
      if (track === "adhan" && custom === null) bundledFajrNotice = prayer;
    } catch (error) {
      previewError = "Could not select audio. " + error;
    }
  }

  function setSound(prayer: string, track: Track, path: string | null) {
    if (!config) return;
    if (preview?.prayer === prayer && preview.track === track) void stopPreview();
    if (track === "adhan") bundledFajrNotice = null;
    config.reminders[prayer][track === "adhan" ? "custom_sound" : "custom_reminder_sound"] = path;
  }

  async function stopPreview() {
    if (!preview) return;
    preview = null;
    try {
      await invoke("stop_audio");
    } catch (error) {
      previewError = "Could not stop audio. " + error;
    }
  }

  async function togglePreview(prayer: string, track: Track) {
    if (!config) return;
    previewError = "";
    if (preview?.prayer === prayer && preview.track === track) {
      const playing = preview;
      try {
        await invoke(playing.paused ? "resume_audio" : "pause_audio");
        playing.paused = !playing.paused;
      } catch (error) {
        previewError = "Could not control audio. " + error;
      }
      return;
    }
    const settings = config.reminders[prayer];
    const adhan = track === "adhan" && prayer !== "qiyam";
    preview = { prayer, track, paused: false };
    const playing = preview;
    try {
      await invoke(adhan ? "play_adhan" : "play_reminder_sound", {
        customPath: track === "adhan" ? settings.custom_sound : settings.custom_reminder_sound,
        isFajr: prayer === "fajr",
        volume: config.audio.global_volume,
        prayerVolume: settings.volume,
        waitForEnd: true,
      });
    } catch (error) {
      if (preview === playing) previewError = "Audio preview failed. " + error;
    } finally {
      // A replaced clip may finish after the new preview has started.
      if (preview === playing) preview = null;
    }
  }

  $effect(() => {
    if (!preview) return;
    const settings = config?.reminders[preview.prayer];
    if (activeTab !== "reminders" || selectedPrayer !== preview.prayer ||
        !settings?.enabled || (preview.track === "adhan" && !settings.play_adhan)) {
      void stopPreview();
    }
  });

  onMount(() => {
    const prayer = page.url.searchParams.get("prayer");
    if (prayer && prayerOrder.includes(prayer)) {
      selectedPrayer = prayer;
      activeTab = "reminders";
    }
    void loadConfig();
    return theme.subscribe((current) => {
      if (config && baseline && config.appearance.theme === baseline.appearance.theme) {
        config.appearance.theme = current;
        baseline.appearance.theme = current;
      }
    });
  });
  onDestroy(() => {
    clearTimeout(saveStatusTimer);
    disposed = true;
    void stopPreview();
  });
</script>

<svelte:head>
  <title>{$t("settings")} · NanoPrayer</title>
</svelte:head>

<div
  class="settings-shell h-full min-h-0 text-[var(--text-main)] flex flex-col overflow-hidden"
  in:fade={{ duration: 400 }}
>
  <div class="settings-frame mx-auto w-full h-full flex flex-col overflow-hidden">
    <header
      class="flex flex-col md:flex-row md:items-center justify-between gap-2 md:gap-4 mb-3 md:mb-6 relative flex-shrink-0"
    >
      <div>
        <h1
          class="text-2xl sm:text-3xl font-bold tracking-tight text-[var(--text-main)]"
        >
          {$t("settings")}
        </h1>
      </div>

      <div class="flex items-center gap-3 w-full md:w-auto justify-end z-10">
        {#if saveStatus}
          <span
            role="status"
            class="save-status" class:failed={saveFailed}
            transition:fade>{saveStatus}</span
          >
        {/if}
        <button
          type="button"
          onclick={saveConfig}
          disabled={!config || saving || alignBusy || locating}
          class="bg-[var(--accent)] hover:bg-[var(--accent-strong)] text-[var(--on-accent)] px-6 py-2.5 rounded-xl font-medium transition flex items-center gap-2 w-full sm:w-auto justify-center"
        >
          <svg
            xmlns="http://www.w3.org/2000/svg"
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            ><path
              d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"
            /><polyline points="17 21 17 13 7 13 7 21" /><polyline
              points="7 3 7 8 15 8"
            /></svg
          >
          {$t("save")}
        </button>
      </div>
    </header>

    {#if loading}
      <div
        class="flex items-center justify-center min-h-[260px] h-[40vh] glass-card rounded-3xl"
      >
        <p role="status" class="text-[var(--text-muted)]">Loading settings…</p>
      </div>
    {:else if !config}
      <button type="button" class="action-btn self-start" onclick={() => {
        loading = true;
        saveStatus = "";
        void loadConfig();
      }}>{$t("retry")}</button>
    {:else}
      <div
        inert={saving}
        class="glass-card overflow-hidden flex flex-col md:flex-row flex-1 min-h-0"
      >
        <!-- Sidebar Tabs -->
        <div
          class="settings-tabs md:w-44 bg-[var(--surface-raised)] p-2 sm:p-3 md:p-4 flex md:flex-col gap-1 md:gap-2 border-b md:border-b-0 md:border-e border-[var(--hairline)] relative z-10 overflow-x-auto md:overflow-x-visible flex-shrink-0"
        >
          {#each tabs as tab}
            <button
              type="button"
              class="text-start px-4 py-2.5 md:py-3 rounded-lg transition-colors flex items-center gap-2.5 whitespace-nowrap {activeTab ===
              tab
                ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-semibold border border-[var(--accent-border)]'
                : 'text-[var(--text-muted)] hover:text-[var(--text-main)] hover:bg-[var(--text-main)]/5 border border-transparent'}"
              aria-pressed={activeTab === tab}
              onclick={() => selectTab(tab)}
            >
              <div
                class="w-1.5 h-1.5 rounded-full transition-colors {activeTab ===
                tab
                  ? 'bg-[var(--accent)]'
                  : 'bg-transparent'}"
              ></div>
              {$t(tab)}
            </button>
          {/each}
        </div>

        <!-- Content Area -->
        <div
          bind:this={content}
          class="flex-1 min-w-0 min-h-0 p-3 sm:p-4 md:p-6 bg-transparent overflow-y-auto"
        >
          {#if activeTab === "location"}
            <div in:fade={{ duration: 200 }}>
              <h2 class="text-xl font-bold mb-4">{$t("location")}</h2>
              <div class="mb-6 flex flex-wrap items-center gap-3">
                <button type="button" class="action-btn min-h-10 text-sm" onclick={detectLocation} disabled={locating}>
                  {locating ? $t("detectingLocation") : $t("detectLocation")}
                </button>
                <p role="status" class="text-sm {detectionFailed ? 'text-red-400' : 'text-[var(--text-muted)]'}" dir="auto">{detectionMessage}</p>
              </div>
              <p class="mb-4 text-sm text-[var(--text-muted)]">
                Your location’s time zone applies summer-time changes automatically.
              </p>

              <div class="mb-8 space-y-4">
                {#if config.locations.length === 0}
                  <div
                    class="text-[var(--text-muted)] italic p-8 border border-dashed border-[var(--hairline)] rounded-xl text-center bg-[var(--surface-raised)]"
                  >
                    No locations added yet. Search below to add one.
                  </div>
                {:else}
                  {#each config.locations as loc, i}
                    <div
                      class="flex items-center justify-between p-4 rounded-xl transition border group {config.current_location_index ===
                      i
                        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)]'
                        : 'bg-[var(--surface-raised)] border-[var(--hairline)] hover:border-[var(--text-main)]/20'}"
                    >
                      <button
                        type="button"
                        class="flex-1 text-start"
                        onclick={() => (config!.current_location_index = i)}
                      >
                        <div class="flex items-center gap-2">
                          <span class="font-medium text-lg">{loc.name}</span>
                          {#if config.current_location_index === i}
                            <span
                              class="text-xs bg-[var(--accent-soft)] text-[var(--accent)] px-2 py-0.5 rounded-full border border-[var(--accent-border)]"
                              >Active</span
                            >
                          {/if}
                        </div>
                        <div
                          class="text-[var(--text-muted)] text-sm font-mono mt-1 flex gap-4"
                        >
                          <span>Lat: {loc.coordinates.latitude.toFixed(4)}</span
                          >
                          <span
                            >Lng: {loc.coordinates.longitude.toFixed(4)}</span
                          >
                        </div>
                      </button>
                      <button
                        type="button"
                        class="text-[var(--text-main)]/30 hover:text-red-500 p-2 transition opacity-70 md:opacity-0 md:group-hover:opacity-100 focus-visible:opacity-100"
                        onclick={() => removeLocation(i)}
                        aria-label="Remove location"
                        title="Remove Location"
                      >
                        <svg
                          xmlns="http://www.w3.org/2000/svg"
                          width="20"
                          height="20"
                          viewBox="0 0 24 24"
                          fill="none"
                          stroke="currentColor"
                          stroke-width="2"
                          stroke-linecap="round"
                          stroke-linejoin="round"
                          ><path d="M18 6 6 18" /><path d="m6 6 18 12" /></svg
                        >
                      </button>
                    </div>
                  {/each}
                {/if}
              </div>

              <h3 class="text-lg font-semibold mb-4">Add New Location</h3>
              <div class="flex flex-col sm:flex-row gap-2 mb-4 relative">
                <label for="city-search" class="sr-only">Search city</label>
                <input
                  id="city-search"
                  type="text"
                  bind:value={searchQuery}
                  oninput={resetSearch}
                  placeholder="Search city (e.g. London, Mecca)..."
                  class="flex-1 bg-[var(--glass-bg)] border border-[var(--glass-border)] rounded-lg px-4 py-3 text-[var(--text-main)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent)] transition focus:bg-[var(--text-main)]/5"
                  onkeydown={(e) => e.key === "Enter" && searchCity()}
                />
                <button
                  type="button"
                  onclick={searchCity}
                  disabled={searching || searchQuery.trim().length < 3}
                  class="bg-[var(--accent)] hover:bg-[var(--accent-strong)] text-[var(--on-accent)] disabled:opacity-50 px-6 py-2 rounded-lg transition font-medium min-w-[100px] w-full sm:w-auto"
                >
                  {searching ? "..." : "Search"}
                </button>
              </div>

              {#if searchMessage}<p role="status">{searchMessage}</p>{/if}
              {#if searchResults.length > 0}
                <div
                  class="bg-[var(--surface-bg)] rounded-xl overflow-hidden border border-[var(--glass-border)] max-h-60 overflow-y-auto shadow-xl"
                >
                  {#each searchResults as city}
                    <button
                      type="button"
                      class="w-full text-start px-4 py-3 hover:bg-[var(--text-main)]/10 transition border-b border-[var(--hairline)] last:border-0 flex justify-between items-center group"
                      onclick={() => addLocation(city)}
                    >
                      <span>{city.name}, {city.country}</span>
                      <span
                        class="text-[var(--accent)] opacity-0 group-hover:opacity-100 transition text-sm font-medium bg-[var(--accent-soft)] px-2 py-1 rounded"
                        >Add +</span
                      >
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {:else if activeTab === "calculation"}
            <div in:fade={{ duration: 200 }} class="space-y-8">
              <div>
                <h2 class="text-xl font-bold mb-4">Calculation Method</h2>
                <div class="relative">
                  <select
                    bind:value={config.calculation_method}
                    class="w-full bg-[var(--glass-bg)] border border-[var(--glass-border)] rounded-lg px-4 py-3 text-[var(--text-main)] focus:outline-none focus:border-[var(--accent)] transition appearance-none cursor-pointer hover:bg-[var(--text-main)]/5"
                  >
                    {#each calculationMethods as method}
                      <option
                        value={method}
                        class={$theme === "light"
                          ? "bg-white text-slate-900"
                          : "bg-slate-800 text-white"}>{method}</option
                      >
                    {/each}
                  </select>
                  <div
                    class="absolute end-4 top-1/2 -translate-y-1/2 pointer-events-none text-[var(--text-muted)]"
                  >
                    ▼
                  </div>
                </div>
              </div>

              <div>
                <h2 class="text-xl font-bold mb-4">Asr Madhab</h2>
                <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                  {#each asrMadhabs as madhab}
                    <label
                      class="flex items-center gap-3 p-4 bg-[var(--glass-bg)] rounded-xl border border-[var(--glass-border)] cursor-pointer hover:bg-[var(--text-main)]/5 transition {config.asr_madhab ===
                      madhab
                        ? 'border-[var(--accent-border)] bg-[var(--accent-soft)]'
                        : ''}"
                    >
                      <div class="relative flex items-center">
                        <input
                          type="radio"
                          bind:group={config.asr_madhab}
                          value={madhab}
                          class="peer appearance-none w-5 h-5 border-2 border-[var(--text-main)]/30 rounded-full checked:border-[var(--accent)] checked:bg-[var(--accent)] transition-colors"
                        />
                        <div
                          class="absolute inset-0 m-auto w-2 h-2 rounded-full bg-white transform scale-0 peer-checked:scale-100 transition-transform"
                        ></div>
                      </div>
                      <span class="font-medium"
                        >{madhab === "Shafi"
                          ? "Standard (Shafi/Maliki/Hanbali)"
                          : "Hanafi"}</span
                      >
                    </label>
                  {/each}
                </div>
              </div>

              <div>
                <h2 class="text-xl font-bold mb-4">High Latitude Rule</h2>
                <div class="relative">
                  <select
                    bind:value={config.high_latitude_rule}
                    class="w-full bg-[var(--glass-bg)] border border-[var(--glass-border)] rounded-lg px-4 py-3 text-[var(--text-main)] focus:outline-none focus:border-[var(--accent)] transition appearance-none cursor-pointer hover:bg-[var(--text-main)]/5"
                  >
                    {#each highLatitudeRules as rule}
                      <option
                        value={rule}
                        class={$theme === "light"
                          ? "bg-white text-slate-900"
                          : "bg-slate-800 text-white"}
                        >{rule.replace(/([A-Z])/g, " $1").trim()}</option
                      >
                    {/each}
                  </select>
                  <div
                    class="absolute end-4 top-1/2 -translate-y-1/2 pointer-events-none text-[var(--text-muted)]"
                  >
                    ▼
                  </div>
                </div>
              </div>

              <div>
                <h2 class="text-xl font-bold mb-4">
                  Manual Adjustments (minutes)
                </h2>
                <div
                  class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-4"
                >
                  {#each Object.entries(config.prayer_adjustments) as [prayer]}
                    {@const adjustmentId = `adjustment-${prayer}`}
                    <div
                      class="bg-[var(--glass-bg)] p-4 rounded-xl border border-[var(--glass-border)] hover:bg-[var(--text-main)]/5 transition"
                    >
                      <label
                        for={adjustmentId}
                        class="block text-[var(--text-muted)] text-sm mb-2 capitalize font-medium"
                        >{prayer}
                        <input
                          id={adjustmentId}
                          type="number"
                          bind:value={
                            config.prayer_adjustments[
                              prayer as keyof typeof config.prayer_adjustments
                            ]
                          }
                          class="w-full bg-[var(--text-main)]/5 border border-[var(--glass-border)] rounded-lg px-3 py-2 text-[var(--text-main)] text-center focus:border-[var(--accent)] outline-none focus:bg-[var(--text-main)]/10 transition"
                        />
                      </label>
                    </div>
                  {/each}
                  <div class="bg-[var(--glass-bg)] p-4 rounded-xl border border-[var(--glass-border)]">
                    <label for="adjustment-qiyam" class="block text-[var(--text-muted)] text-sm mb-2 font-medium">
                      {$t("qiyam")}
                      <input id="adjustment-qiyam" type="number" min="-180" max="180"
                        bind:value={config.qiyam_start_offset_minutes}
                        class="w-full bg-[var(--text-main)]/5 border border-[var(--glass-border)] rounded-lg px-3 py-2 text-[var(--text-main)] text-center"
                      />
                    </label>
                    <p class="text-xs text-[var(--text-muted)]">
                      Minutes from the start of the last third of the night.
                    </p>
                  </div>
                </div>
              </div>
            </div>
          {:else if activeTab === "reminders"}
            {@const prayer = selectedPrayer}
            {@const settings = config.reminders[prayer]}
            <section class="reminder-editor">
              <div class="prayer-picker" role="group" aria-label={$t("reminders")}>
                {#each prayerOrder.filter((key) => config!.reminders[key]) as key}
                  <button type="button" aria-pressed={prayer === key} onclick={() => {
                    selectedPrayer = key;
                    previewError = "";
                  }}>
                    {prayerLabel(key)}
                  </button>
                {/each}
              </div>
              {#if settings}
                <div class="editor-title">
                  <h2>{prayerLabel(prayer)}</h2>
                  <label class="switch">
                    <input type="checkbox" role="switch" bind:checked={settings.enabled} />
                    {$t("reminders")}
                  </label>
                </div>
                {#if settings.enabled}
                  <label class="notification-option">
                    <input type="checkbox" bind:checked={settings.show_notification} />
                    {isArabic ? "إظهار إشعار لكل تذكير مفعّل" : "Show notifications for all enabled phases"}
                  </label>
                  <div class="phases">
                    {#each ["before", "onTime", "after"] as phase}
                      {#if phase === "onTime"}
                        <div class="phase">
                          <strong>{isArabic ? "في الموعد" : "On time"}</strong>
                          <label>
                            <input type="checkbox" bind:checked={settings.play_adhan} />
                            {prayer === "qiyam" ? copy.sound : copy.adhan}
                          </label>
                        </div>
                      {:else}
                        {@const before = phase === "before"}
                        {@const enabled = before ? settings.before_enabled : settings.after_enabled}
                        {@const label = before ? copy.before : copy.after}
                        <div class="phase">
                          <label>
                            <input type="checkbox" checked={enabled}
                              onchange={(event) => togglePhase(prayer, before ? "before" : "after", event.currentTarget.checked)} />
                            <strong>{label}</strong>
                          </label>
                          <label class="minutes">
                            <input id={"reminder-" + phase + "-" + prayer} type="number" min="1" max="60"
                              aria-label={label + " (" + copy.minutes + ")"}
                              bind:value={settings[before ? "minutes_before" : "minutes_after"]} disabled={!enabled} />
                            {copy.minutes}
                          </label>
                          <label>
                            <input type="checkbox" aria-label={label + " · " + copy.sound} bind:checked={settings[before ? "play_sound_before" : "play_sound_after"]} disabled={!enabled} />
                            {copy.sound}
                          </label>
                        </div>
                      {/if}
                    {/each}
                  </div>

                  <div class="levels">
                    <label>{copy.master} <bdi>{percent(config.audio.global_volume)}</bdi>
                      <input type="range" min="0" max="1" step="0.05" bind:value={config.audio.global_volume} aria-label={copy.master} oninput={stopPreview} />
                    </label>
                    <label>{copy.volume} <bdi>{percent(settings.volume)}</bdi>
                      <input type="range" min="0" max="1" step="0.05" bind:value={settings.volume} aria-label={isArabic ? copy.volume : "Volume for " + prayer + " reminders"} oninput={stopPreview} />
                    </label>
                    <div>{copy.output}<strong>{percent(config.audio.global_volume * settings.volume)}</strong></div>
                  </div>

                  {#each tracks as track}
                    {#if track === "reminder" || settings.play_adhan}
                      {@const path = track === "adhan" ? settings.custom_sound : settings.custom_reminder_sound}
                      {@const playing = preview?.prayer === prayer && preview.track === track}
                      <div class="sound">
                        <div>
                          <strong>{track === "reminder" ? copy.alert : prayer === "qiyam" ? $t("qiyam") : copy.adhan}</strong>
                          <p title={path ?? ""}>{path?.split(/[\\/]/).pop() ||
                            defaultSoundLabel(track === "reminder" ? "qiyam" : prayer)}</p>
                        </div>
                        <div class="actions">
                          <button type="button" onclick={() => togglePreview(prayer, track)}>
                            {playing ? preview?.paused ? copy.resume : copy.pause : $t("preview")}
                          </button>
                          {#if playing}<button type="button" onclick={stopPreview}>{copy.stop}</button>{/if}
                          <button type="button" onclick={() => chooseSound(prayer, track)}>{copy.browse}</button>
                          {#if path}<button type="button" onclick={() => setSound(prayer, track, null)}>{copy.reset}</button>{/if}
                        </div>
                      </div>
                    {/if}
                  {/each}
                  {#if bundledFajrNotice === prayer}
                    <p role="status">The bundled Fajr Adhan is for Fajr. This prayer uses its default sound.</p>
                  {/if}
                {/if}
                {#if previewError}<p class="failed" role="alert">{previewError}</p>{/if}
              {/if}
            </section>
          {:else if activeTab === "appearance"}
            <div in:fade={{ duration: 200 }} class="space-y-8">
              <LanguagePicker bind:selected={selectedLanguage} />
              <div>
                <h2 class="text-xl font-bold mb-4">{$t("theme")}</h2>
                <div class="flex flex-col sm:flex-row gap-3 sm:gap-4">
                  {#each themes as theme}
                    <label
                      class="flex items-center gap-3 p-4 bg-[var(--glass-bg)] rounded-xl border border-[var(--glass-border)] cursor-pointer hover:bg-[var(--text-main)]/5 transition flex-1 {config
                        .appearance.theme === theme
                        ? 'border-[var(--accent-border)] bg-[var(--accent-soft)]'
                        : ''}"
                    >
                      <div class="relative flex items-center">
                        <input
                          type="radio"
                          bind:group={config.appearance.theme}
                          value={theme}
                          class="peer appearance-none w-5 h-5 border-2 border-[var(--text-muted)]/30 rounded-full checked:border-[var(--accent)] checked:bg-[var(--accent)] transition-colors"
                        />
                        <div
                          class="absolute inset-0 m-auto w-2 h-2 rounded-full bg-white transform scale-0 peer-checked:scale-100 transition-transform"
                        ></div>
                      </div>
                      <span
                        class="capitalize font-medium text-[var(--text-main)]"
                        >{$t(theme)}</span
                      >
                    </label>
                  {/each}
                </div>
              </div>

              {#if config.appearance.panel_gradient}
                <AppearancePalette bind:accent={config.appearance.accent_color} bind:gradient={config.appearance.panel_gradient} />
              {/if}

              <div>
                <h2 class="text-xl font-bold mb-4">Panel style</h2>
                <p class="text-sm text-[var(--text-muted)] mb-3 leading-relaxed">
                  Choose flat panels or add a subtle shadow. Both use solid surfaces.
                </p>
                <div class="flex flex-col sm:flex-row gap-3 sm:gap-4">
                  {#each [
                    {
                      id: "performance" as VisualMode,
                      label: "Performance",
                      hint: "Flat panels",
                    },
                    {
                      id: "glass" as VisualMode,
                      label: "Elevation",
                      hint: "Subtle panel shadows",
                    },
                  ] as option}
                    <label
                      class="flex items-center gap-3 p-4 bg-[var(--glass-bg)] rounded-xl border border-[var(--glass-border)] cursor-pointer hover:bg-[var(--text-main)]/5 transition flex-1 {(config
                        .appearance.visual_mode || "performance") === option.id
                        ? 'border-[var(--accent-border)] bg-[var(--accent-soft)]'
                        : ''}"
                    >
                      <div class="relative flex items-center">
                        <input
                          type="radio"
                          bind:group={config.appearance.visual_mode}
                          value={option.id}
                          class="peer appearance-none w-5 h-5 border-2 border-[var(--text-muted)]/30 rounded-full checked:border-[var(--accent)] checked:bg-[var(--accent)] transition-colors"
                        />
                        <div
                          class="absolute inset-0 m-auto w-2 h-2 rounded-full bg-white transform scale-0 peer-checked:scale-100 transition-transform"
                        ></div>
                      </div>
                      <span class="flex flex-col">
                        <span class="font-medium text-[var(--text-main)]"
                          >{option.label}</span
                        >
                        <span class="text-xs text-[var(--text-muted)]"
                          >{option.hint}</span
                        >
                      </span>
                    </label>
                  {/each}
                </div>
              </div>

              <div>
                <h2 class="text-xl font-bold mb-4">Clock Format</h2>
                <div class="flex flex-col sm:flex-row gap-3 sm:gap-4">
                  {#each ["hour12", "hour24"] as format}
                    <label
                      class="flex items-center gap-3 p-4 bg-[var(--surface-raised)] rounded-xl border border-[var(--hairline)] cursor-pointer hover:bg-[var(--text-main)]/5 transition flex-1 {config
                        .appearance.clock_format === format
                        ? 'border-[var(--accent-border)] bg-[var(--accent-soft)]'
                        : ''}"
                    >
                      <div class="relative flex items-center">
                        <input
                          type="radio"
                          bind:group={config.appearance.clock_format}
                          value={format}
                          class="peer appearance-none w-5 h-5 border-2 border-[var(--text-main)]/30 rounded-full checked:border-[var(--accent)] checked:bg-[var(--accent)] transition-colors"
                        />
                        <div
                          class="absolute inset-0 m-auto w-2 h-2 rounded-full bg-white transform scale-0 peer-checked:scale-100 transition-transform"
                        ></div>
                      </div>
                      <span class="font-medium"
                        >{format === "hour12"
                          ? "12 Hour (AM/PM)"
                          : "24 Hour"}</span
                      >
                    </label>
                  {/each}
                </div>
              </div>

              <div
                class="p-4 bg-[var(--glass-bg)] rounded-xl border border-[var(--glass-border)] hover:bg-[var(--text-main)]/5 transition"
              >
                <label
                  class="flex items-center gap-3 cursor-pointer text-[var(--text-main)]"
                >
                  <input
                    type="checkbox"
                    bind:checked={config.appearance.show_arabic}
                    class="accent-[var(--accent)] w-5 h-5 rounded"
                  />
                  <span class="font-medium">Show Arabic Names</span>
                </label>
              </div>

              <div class="space-y-3">
                <h2 class="text-xl font-bold">Hijri / Moon Sighting Alignment</h2>
                <p class="text-sm text-[var(--text-muted)] leading-relaxed">
                  Ramadan and Eid often shift by a day based on local moon
                  observation. Set a global fallback, or align the
                  <strong>current city</strong> automatically from an online
                  authority calendar (Aladhan). Per-city offset overrides the
                  global value.
                </p>
                <div
                  class="flex items-center gap-3 bg-[var(--glass-bg)] p-4 rounded-xl border border-[var(--glass-border)]"
                >
                  <button
                    type="button"
                    class="w-10 h-10 rounded-lg bg-[var(--text-main)]/10 hover:bg-[var(--text-main)]/20 text-[var(--text-main)] font-bold text-xl transition border border-[var(--glass-border)] disabled:opacity-30"
                    onclick={() => {
                      if (!config) return;
                      if (config.hijri_offset > -3) config.hijri_offset -= 1;
                      const loc = config.locations[config.current_location_index];
                      if (loc) loc.hijri_offset = config.hijri_offset;
                    }}
                    disabled={config.hijri_offset <= -3}
                    aria-label="Decrease Hijri offset">−</button
                  >
                  <div class="flex-1 text-center">
                    <span class="text-2xl font-bold text-[var(--text-main)]">
                      {config.hijri_offset > 0
                        ? `+${config.hijri_offset}`
                        : config.hijri_offset}
                    </span>
                    <p class="text-xs text-[var(--text-muted)] mt-0.5">
                      {config.hijri_offset === 0
                        ? "Tabular / astronomical baseline"
                        : config.hijri_offset < 0
                          ? `${Math.abs(config.hijri_offset)} day${Math.abs(config.hijri_offset) > 1 ? "s" : ""} earlier (local sighting)`
                          : `${config.hijri_offset} day${config.hijri_offset > 1 ? "s" : ""} later (local sighting)`}
                    </p>
                  </div>
                  <button
                    type="button"
                    class="w-10 h-10 rounded-lg bg-[var(--text-main)]/10 hover:bg-[var(--text-main)]/20 text-[var(--text-main)] font-bold text-xl transition border border-[var(--glass-border)] disabled:opacity-30"
                    onclick={() => {
                      if (!config) return;
                      if (config.hijri_offset < 3) config.hijri_offset += 1;
                      const loc = config.locations[config.current_location_index];
                      if (loc) loc.hijri_offset = config.hijri_offset;
                    }}
                    disabled={config.hijri_offset >= 3}
                    aria-label="Increase Hijri offset">+</button
                  >
                </div>
                <div class="flex flex-wrap items-center gap-3">
                  <button
                    type="button"
                    class="px-4 py-2 rounded-xl bg-emerald-600/80 hover:bg-emerald-500 text-white font-medium disabled:opacity-40"
                    disabled={alignBusy || !config.locations.length}
                    onclick={autoAlignHijriForCurrentCity}
                  >
                    {alignBusy ? "Aligning…" : "Auto-align current city"}
                  </button>
                  {#if config.locations[config.current_location_index]}
                    <label class="flex items-center gap-2 text-sm text-[var(--text-muted)]">
                      <input
                        type="checkbox"
                        checked={!!config.locations[config.current_location_index]
                          .hijri_auto_align}
                        onchange={(e) => {
                          if (!config) return;
                          const loc = config.locations[config.current_location_index];
                          if (loc)
                            loc.hijri_auto_align = (
                              e.currentTarget as HTMLInputElement
                            ).checked;
                        }}
                      />
                      Keep auto-aligning this city daily
                    </label>
                  {/if}
                </div>
                {#if alignStatus}
                  <p class="text-sm text-[var(--text-muted)]">{alignStatus}</p>
                {/if}
              </div>
            </div>
          {:else if activeTab === "audio"}
            <div in:fade={{ duration: 200 }} class="space-y-8">
              <div>
                <h2 class="text-xl font-bold mb-4">Audio Settings</h2>
                <div
                  class="bg-[var(--glass-bg)] p-6 rounded-xl border border-[var(--glass-border)]"
                >
                  <div class="flex justify-between mb-2">
                    <label
                      for="global-volume"
                      class="font-medium text-[var(--text-main)]"
                      >Global Volume</label
                    >
                    <span class="font-mono text-[var(--text-muted)]"
                      >{Math.round(config.audio.global_volume * 100)}%</span
                    >
                  </div>
                  <input
                    id="global-volume"
                    type="range"
                    min="0"
                    max="1"
                    step="0.05"
                    bind:value={config.audio.global_volume}
                    class="w-full accent-[var(--accent)] h-2 bg-[var(--text-main)]/10 rounded-lg appearance-none cursor-pointer hover:bg-[var(--text-main)]/20 transition-colors"
                  />
                  <p class="text-xs text-[var(--text-muted)] mt-3 leading-relaxed">
                    Prayer sounds and previews use this level multiplied by the
                    prayer volume in Reminders. At 50% on both sliders, playback is 25%.
                    Agenda alarms use global volume alone.
                  </p>
                </div>
              </div>
            </div>
          {:else if activeTab === "advanced"}
            <div in:fade={{ duration: 200 }} class="space-y-8">
              <div>
                <h2 class="text-xl font-bold mb-4">Startup & System</h2>
                <div
                  class="bg-[var(--glass-bg)] rounded-xl border border-[var(--glass-border)] divide-y divide-[var(--glass-border)] overflow-hidden"
                >
                  <label
                    class="flex items-center gap-3 p-4 cursor-pointer hover:bg-[var(--text-main)]/5 transition text-[var(--text-main)]"
                  >
                    <input
                      type="checkbox"
                      bind:checked={config.advanced.auto_start}
                      class="accent-[var(--accent)] w-5 h-5 rounded"
                    />
                    <span class="font-medium">Start on System Startup</span>
                  </label>
                  <label
                    class="flex items-center gap-3 p-4 cursor-pointer hover:bg-[var(--text-main)]/5 transition text-[var(--text-main)]"
                  >
                    <input
                      type="checkbox"
                      bind:checked={config.advanced.start_minimized}
                      class="accent-[var(--accent)] w-5 h-5 rounded"
                    />
                    <span class="font-medium">Start Minimized</span>
                  </label>
                  <label
                    class="flex items-center gap-3 p-4 cursor-pointer hover:bg-[var(--text-main)]/5 transition text-[var(--text-main)]"
                  >
                    <input
                      type="checkbox"
                      bind:checked={config.advanced.minimize_to_tray}
                      class="accent-[var(--accent)] w-5 h-5 rounded"
                    />
                    <span class="font-medium"
                      >Minimize to Tray instead of Exit</span
                    >
                  </label>
                  <label
                    class="flex items-center gap-3 p-4 cursor-pointer hover:bg-[var(--text-main)]/5 transition text-[var(--text-main)]"
                  >
                    <input
                      type="checkbox"
                      bind:checked={config.advanced.auto_update_check}
                      class="accent-[var(--accent)] w-5 h-5 rounded"
                    />
                    <span class="font-medium"
                      >Check for Updates Automatically</span
                    >
                  </label>
                </div>
              </div>
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .settings-frame {
    max-width: min(1100px, 100%);
  }

  .settings-tabs {
    scrollbar-width: none;
  }

  .settings-tabs::-webkit-scrollbar {
    display: none;
  }

  .save-status { font-size: .9rem; color: var(--accent); overflow-wrap: anywhere; }
  .failed { color: var(--danger); }
  .reminder-editor { container-type: inline-size; font-size: .9rem; }
  .reminder-editor label, .editor-title, .actions, .sound, .prayer-picker {
    display: flex; align-items: center; gap: .625rem;
  }
  .editor-title, .sound { justify-content: space-between; gap: 1rem; }
  .editor-title { margin: 1.25rem 0 .65rem; }
  .editor-title h2 { text-transform: capitalize; font-size: 1.5rem; font-weight: 650; }
  .reminder-editor input, .reminder-editor button, .reminder-editor label { cursor: pointer; }
  .reminder-editor input { accent-color: var(--accent); }
  .reminder-editor input[type="checkbox"] { width: 1.05rem; height: 1.05rem; }
  .reminder-editor .switch input {
    appearance: none; width: 2.4rem; height: 1.375rem; border-radius: 1rem; padding: .1875rem;
    background: var(--text-muted); transition: background-color 120ms ease;
  }
  .switch input::before {
    content: ""; display: block; background: var(--surface-bg); height: 1rem; width: 1rem; border-radius: 50%;
  }
  .reminder-editor .switch input:checked { background: var(--accent); }
  .switch input:checked::before { margin-inline-start: auto; }
  .prayer-picker { flex-wrap: wrap; gap: .3rem; }
  .prayer-picker button, .actions button {
    background: var(--surface-raised); color: var(--text-main); font-weight: 550;
    border-radius: .55rem; padding: .5rem .75rem; border: 1px solid transparent;
  }
  .prayer-picker button { flex: auto; text-transform: capitalize; padding-inline: .55rem; }
  .prayer-picker button[aria-pressed="true"] { background: var(--accent); color: var(--on-accent); }
  .actions button:first-child { color: var(--accent); background: var(--accent-soft); }
  .reminder-editor button:hover { border-color: var(--accent); }
  .notification-option { margin-bottom: 1rem; }
  .phases { padding: .25rem 1rem; background: var(--surface-raised); border-radius: .875rem; }
  .phase { display: grid; grid-template-columns: 1fr 1fr minmax(6rem, auto); align-items: center; gap: .5rem; min-height: 3.35rem; }
  .phase + .phase, .sound { border-top: 1px solid var(--hairline); }
  .phase > label:last-child { grid-column: 3; }
  .phase > strong { padding-inline-start: 1.675rem; }
  .minutes, .phase label:has(:disabled), .sound p, .levels div { color: var(--text-muted); }
  .minutes input {
    width: 4.5rem; background: var(--surface-bg); padding: .35rem .6rem; border-radius: .5rem;
    color: var(--text-main); border: 1px solid var(--glass-border); cursor: text;
  }
  .minutes input:disabled { color: var(--text-muted); cursor: default; }
  .levels { display: grid; grid-template-columns: 1fr 1fr auto; gap: 1.5rem; margin-block: 1.3rem; font-variant-numeric: tabular-nums; }
  .levels label { display: grid; grid-template-columns: 1fr auto; font-weight: 550; }
  .levels input { grid-column: 1/-1; width: 100%; min-width: 0; }
  .levels div { text-align: end; }
  .levels strong { display: block; font-size: 1.25rem; color: var(--accent); }
  .sound { padding: .875rem 0; flex-wrap: wrap; }
  .sound > div:first-child { min-width: 0; flex: 1 1 10rem; }
  .sound p { margin-top: .125rem; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; font-size: .85rem; }
  .actions { flex-wrap: wrap; gap: .4rem; }
  @container (max-width: 32rem) {
    .levels { grid-template-columns: 1fr 1fr; gap: .7rem; }
    .levels div { grid-column: 1/-1; display: flex; justify-content: space-between; align-items: center; }
    .phase { grid-template-columns: 1fr auto auto; }
    .phases { padding-inline: .6rem; }
    .phase > strong { padding: 0; }
  }
  @container (max-width: 23rem) {
    .phase { grid-template-columns: 1fr auto; padding-block: .5rem; }
    .phase > label:last-child { grid-column: 2; }
    .minutes { grid-column: 1; grid-row: 2; }
    .levels { grid-template-columns: 1fr; }
  }
</style>

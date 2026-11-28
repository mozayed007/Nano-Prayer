<script lang="ts">
  import { languages, type Language } from "$lib/locales";
  import { t } from "$lib/stores";

  let { selected = $bindable() }: { selected: Language } = $props();
  let query = $state("");
  let expanded = $state(false);
  let active = $state(0);

  const selectedLabel = $derived(languages.find(({ code }) => code === selected)?.label ?? selected);
  const filtered = $derived(languages.filter(({ code, english, label }) => {
    const input = query.trim().toLowerCase();
    return [code, english, label].some((value) => value.toLowerCase().includes(input));
  }));

  function open() {
    if (expanded) return;
    query = "";
    active = Math.max(0, languages.findIndex(({ code }) => code === selected));
    expanded = true;
  }

  function choose(code: Language) {
    selected = code;
    expanded = false;
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key === "Escape" && expanded) {
      event.preventDefault();
      expanded = false;
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!expanded) open();
      else {
        const offset = event.key === "ArrowDown" ? 1 : -1;
        active = Math.max(0, Math.min(filtered.length - 1, active + offset));
      }
      document.getElementById("ui-language-" + filtered[active]?.code)?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter" && expanded && filtered[active]) {
      event.preventDefault();
      choose(filtered[active].code);
    }
  }
</script>

<div class="language-picker">
  <label for="ui-language">{$t("language")}</label>
  <div class="language-field">
    <input
      id="ui-language"
      type="text"
      role="combobox"
      dir="auto"
      autocomplete="off"
      aria-autocomplete="list"
      aria-expanded={expanded}
      aria-controls={expanded ? "ui-language-list" : undefined}
      aria-activedescendant={expanded && filtered[active] ? "ui-language-" + filtered[active].code : undefined}
      placeholder={$t("searchLanguage")}
      value={expanded ? query : selectedLabel}
      onfocus={open}
      onclick={open}
      oninput={(event) => { query = event.currentTarget.value; active = 0; expanded = true; }}
      onkeydown={handleKey}
      onblur={() => (expanded = false)}
    />
    <span aria-hidden="true">⌄</span>
    {#if expanded}
      <div id="ui-language-list" class="language-list" role="listbox" aria-label={$t("language")}>
        {#each filtered as item, index (item.code)}
          <button
            type="button"
            id={"ui-language-" + item.code}
            role="option"
            tabindex="-1"
            aria-selected={selected === item.code}
            class:active={index === active}
            onpointerdown={(event) => event.preventDefault()}
            onclick={() => choose(item.code)}
          >
            <bdi lang={item.code}>{item.label}</bdi>
            {#if item.label !== item.english}<bdi lang="en" class="english">{item.english}</bdi>{/if}
          </button>
        {:else}
          <span class="no-results" role="status">{$t("noLanguages")}</span>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .language-picker { display: grid; gap: 0.5rem; max-width: 28rem; }
  label { font-weight: 650; }
  .language-field { position: relative; }
  input {
    width: 100%;
    min-height: 2.75rem;
    padding: 0.5rem 0.75rem;
    padding-inline-end: 2rem;
    background: var(--glass-bg);
    color: var(--text-main);
    border: 1px solid var(--hairline);
    border-radius: 0.5rem;
  }
  .language-field > span {
    position: absolute;
    inset-block-start: 0.55rem;
    inset-inline-end: 0.75rem;
    pointer-events: none;
    color: var(--text-muted);
  }
  .language-list {
    position: absolute;
    z-index: 5;
    inset: calc(100% + 0.25rem) 0 auto;
    max-height: 14rem;
    overflow: auto;
    padding: 0.25rem;
    background: var(--surface-bg);
    border: 1px solid var(--hairline);
    border-radius: 0.5rem;
  }
  button {
    display: flex;
    width: 100%;
    justify-content: space-between;
    padding: 0.5rem 0.625rem;
    gap: 0.625rem;
    text-align: start;
    border-radius: 0.375rem;
    cursor: pointer;
  }
  button.active, button:hover { background: var(--accent-soft); }
  .english, .no-results { color: var(--text-muted); }
  .no-results { display: block; padding: 0.625rem; }
</style>

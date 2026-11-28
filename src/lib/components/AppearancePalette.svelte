<script lang="ts">
  import { accentPresets, defaultAccent, defaultGradient, themeColor } from "$lib/appearance";
  import type { PanelGradient } from "$lib/types";
  import { t } from "$lib/stores";

  let { accent = $bindable(), gradient = $bindable() }: {
    accent: string;
    gradient: PanelGradient;
  } = $props();

  const previewColor = $derived(themeColor(accent, defaultAccent));
</script>

<section class="palette" aria-labelledby="palette-heading">
  <h2 id="palette-heading">{$t("colors")}</h2>
  <div class="palette-controls">
    <div class="swatches" role="group" aria-label="Accent colors">
      {#each accentPresets as preset (preset.color)}
        <button
          type="button"
          class="swatch"
          aria-pressed={previewColor === preset.color}
          onclick={() => (accent = preset.color)}
        >
          <span class="color-chip" aria-hidden="true" style:background={preset.color}></span>
          {preset.label}
        </button>
      {/each}
    </div>
    <label class="color-input">
      <input aria-label={$t("customAccent")} type="color" value={previewColor} oninput={(event) => (accent = event.currentTarget.value)} />
      {$t("customAccent")}
    </label>
  </div>

  <label class="gradient-toggle">
    <input type="checkbox" bind:checked={gradient.enabled} />
    {$t("panelGradient")}
  </label>
  {#if gradient.enabled}
    <div class="palette-controls">
      <label class="color-input">
        <input type="color" bind:value={gradient.start_color} />
        {$t("gradientStart")}
      </label>
      <label class="color-input">
        <input type="color" bind:value={gradient.end_color} />
        {$t("gradientEnd")}
      </label>
    </div>
  {/if}

  <div
    class:palette-preview={gradient.enabled}
    style:--accent-source={previewColor}
    style:--gradient-start={themeColor(gradient.start_color, defaultGradient.start_color)}
    style:--gradient-end={themeColor(gradient.end_color, defaultGradient.end_color)}
  >
    <div class="np-gradient-panel preview">
      <span class="color-chip" style:background={previewColor} aria-hidden="true"></span>
      <span>{$t("preview")}</span>
    </div>
  </div>
</section>

<style>
  .palette { display: grid; gap: 0.75rem; }
  h2 { font-size: 1.25rem; font-weight: 650; }
  .palette-controls, .swatches { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .swatch, .color-input {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 2.5rem;
    padding: 0.375rem 0.625rem;
    border: 1px solid var(--hairline);
    border-radius: 0.5rem;
    color: var(--text-main);
    cursor: pointer;
  }
  .swatch[aria-pressed="true"] { background: var(--accent-soft); border-color: var(--accent-border); }
  .swatch:hover, .color-input:hover { border-color: var(--accent); }
  .color-chip { width: 0.875rem; height: 0.875rem; border-radius: 50%; border: 1px solid var(--accent-border); }
  input[type="color"] { width: 1.5rem; height: 1.5rem; padding: 0; cursor: pointer; }
  input[type="checkbox"] { accent-color: var(--accent); }
  .gradient-toggle { display: flex; align-items: center; cursor: pointer; gap: 0.625rem; }
  .preview {
    --accent-soft: color-mix(in srgb, var(--accent-source) 14%, var(--surface-bg));
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-height: 3rem;
    padding: 0.625rem 0.75rem;
    border: 1px solid var(--accent-border);
    border-radius: 0.625rem;
    background: var(--panel-fill);
  }
</style>

<script lang="ts">
  import type { skyAt } from "$lib/sky";
  let { sky }: { sky: ReturnType<typeof skyAt> } = $props();
  const moon = $derived(sky.moon);
  const terminator = $derived(Math.abs(1 - 2 * moon.fraction) * 20);
</script>

<div class="landscape" aria-hidden="true"
  style:--top={sky.top} style:--base={sky.base} style:--glow={sky.glow}
  style:--ridge={sky.ridge} style:--far={sky.far} style:--near={sky.near} style:--lights={sky.lights}>
<svg viewBox="0 0 500 252">
  <defs>
    <linearGradient id="sky" x2="0" y2="1">
      <stop stop-color="var(--glow)" stop-opacity="0" />
      <stop offset=".60" stop-color="var(--glow)" stop-opacity=".95" />
      <stop offset="1" stop-color="var(--glow)" />
    </linearGradient>
    <radialGradient id="halo">
      <stop stop-color="#ffedbf" stop-opacity=".56" />
      <stop offset="1" stop-color="#ffedbf" stop-opacity="0" />
    </radialGradient>
    <g id="minaret">
      <path d="M-8 0h16L5-98l4-6v-3H4v-21l3-5v-3H4l-1-15-3-16-3 16-1 15h-3v3l3 5v21h-5v3l4 6Z" />
      <path d="M0-166v-9" stroke="currentColor" />
      <path d="M-5-101h10m-8-29h6" stroke="#ffdc9b" stroke-width="1.6" />
      <path d="M-1-111v-9q1-3 2 0v9Z" fill="#ffdc9b" />
    </g>
    <g id="dome">
      <path d="M-44 0v-26h4C-46-57-14-62 0-80c14 18 46 23 40 54h4V0Z" />
      <path d="M0-79v-12" stroke="currentColor" stroke-width="1.5" />
      <circle cy="-86" r="2.3" />
      <path d="M-39-27h78M0-79q30 29 24 52M0-79q-30 29-24 52M0-79v52" fill="none" stroke="var(--ridge)" stroke-width="1.5" opacity=".45" />
    </g>
    <pattern id="arches" width="13" height="24" patternUnits="userSpaceOnUse">
      <path d="M3 23V10q0-4 3.5-6Q10 6 10 10v13Z" fill="var(--lights)" />
    </pattern>
  </defs>

  <path fill="url(#sky)" d="M0 0h500v252H0z" />
  {#if sky.stars > 0}
    <g opacity={sky.stars} fill="#fff5d5">
      {#each [[40,92],[65,20],[103,74],[134,36],[168,109],[190,65],[238,29],[228,103],[304,38],[337,15],[362,50],[412,30],[457,78],[477,16],[13,35],[61,110],[278,59],[111,117],[207,123],[399,74],[313,97],[254,8],[178,25],[378,17]] as star, i}
        <circle cx={star[0]} cy={star[1]} r={i % 3 ? .9 : 1.45} />
      {/each}
      <path d="M80 50l1 4 4 1-4 1-1 4-1-4-4-1 4-1ZM352 67l1 3 3 1-3 1-1 3-1-3-3-1 3-1Z" />
    </g>
  {/if}
  {#if sky.sun.visible}
    <circle cx={sky.sun.x} cy={sky.sun.y} r="86" fill="url(#halo)" />
    <circle cx={sky.sun.x} cy={sky.sun.y} r="23" fill="#fff4c7" />
  {/if}
  {#if moon.visible && moon.fraction > .003}
    <g transform={"translate(" + moon.x + " " + moon.y + ") rotate(" + moon.rotation + ")"} opacity={moon.opacity}>
      <circle r="20" fill="#182444" opacity={sky.stars * .6} />
      <path fill="#fff2cf" d={"M0 -20 A20 20 0 0 1 0 20 A" + terminator + " 20 0 0 " + (moon.fraction > .5 ? 1 : 0) + " 0 -20Z"} />
    </g>
  {/if}
  {#if sky.birds > 0}
    <g opacity={sky.birds}>
      <path d="M32 81q7-1 10 4 4-7 11-7m9-17q5 0 7 3 3-5 8-5m8 25q4 0 6 3 2-4 7-4" stroke="var(--far)" stroke-width="2" fill="none" stroke-linecap="round" />
      <path d="M352 64h71q-7-7-21-6-13-17-31 0-12 0-19 6ZM2 105h83q-14-7-31-5-17-15-29 0-14-1-23 5Z" fill="#fff5da" opacity=".37" />
    </g>
  {/if}
  <path fill="var(--ridge)" opacity=".55" d="M0 112q58 30 102 28t104 24q40 12 97-15t120-11l77-30v144H0Z" />
  <path fill="var(--ridge)" d="M0 154q54 10 103 1t95 20q42 16 98-3t110-7l94-28v115H0Z" />
  <g fill="var(--far)" color="var(--far)">
    <use href="#minaret" transform="translate(66 215) scale(.61)" />
    <use href="#dome" transform="translate(111 203) scale(.68)" />
    <use href="#minaret" transform="translate(159 211) scale(.47)" />
    <path d="M0 173h33v10h20v-10h24v11h94v13h47v-8h18v12h41v-16h20v-8h27v46H0Z" />
    <use href="#dome" transform="translate(488 175) scale(.65)" />
  </g>
  <g color="var(--near)" fill="var(--near)">
    <use href="#minaret" transform="translate(322 219) scale(.83)" />
    <use href="#minaret" transform="translate(451 216) scale(1.19)" />
    <use href="#dome" transform="translate(384 195) scale(1.22)" />
    <use href="#dome" transform="translate(333 214) scale(.56)" />
    <use href="#dome" transform="translate(435 214) scale(.56)" />
    <path d="M0 181h19v10h35v-5h15v19h64v-14h27v14h14v-7h64v10h32v-24h17v15h24v-10h30v-12h86v12h40v10h33v53H0Z" />
    <path d="M342 192h85v24h-85zm-169 8h63v13h-63zm-153-3h28v12H20z" fill="url(#arches)" />
  </g>
</svg>

</div>

<style>
  .landscape {
    position: absolute;
    z-index: -1;
    inset: 0;
    display: flex;
    align-items: end;
    overflow: hidden;
    background: linear-gradient(165deg, var(--top), var(--base));
  }
  :global(html[data-gradient="true"]) .landscape {
    background: linear-gradient(165deg,
      color-mix(in srgb, var(--top), var(--gradient-start) 25%),
      color-mix(in srgb, var(--base), var(--gradient-end) 30%));
  }
  svg { width: 100%; display: block; overflow: visible; }
</style>

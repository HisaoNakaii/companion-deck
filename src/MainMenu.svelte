<script lang="ts">
  import { ArrowRight, Power } from "@lucide/svelte";
  let { choose, busy, quit }: {
    choose: (role: "Client" | "Host") => void;
    busy: boolean;
    quit?: () => void;
  } = $props();
</script>

<main class="role-menu">
  <div class="chooser">
    <div class="wordmark"><i class="deck-logo"></i>Companion Deck</div>
    <h1>How will you use this device?</h1>
    <div class="roles">
      {#each ["Client", "Host"] as role, i}
        <button
          class="role"
          aria-label={role}
          aria-describedby={"description-" + i}
          disabled={busy}
          onclick={() => choose(i ? "Host" : "Client")}
        >
          <svg viewBox="0 0 320 150" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <g opacity=".16" stroke-width="1.25">
              <ellipse cx="160" cy="117" rx="142" ry="24"/>
              <ellipse cx="160" cy="117" rx="111" ry="16"/>
            </g>
            {#if i}
              <rect x="79" y="15" width="162" height="94" rx="7" class="shell"/>
              <path d="M80 93H240M147 110L144 122H176L173 110M132 123H188"/>
              <path d="M157 101H163M143 52Q160 36 177 52M150 59Q160 50 170 59M158 67H162" stroke-width="4"/>
            {:else}
              <rect x="53" y="33" width="214" height="88" rx="24" class="shell"/>
              <rect x="94" y="41" width="132" height="72" rx="4"/>
              <circle cx="75" cy="60" r="9"/><circle cx="245" cy="93" r="9"/>
              <path d="M68 92H82M75 85V99M245 51V52M245 67V68M237 59V60M253 59V60" stroke-width="4"/>
              {#each [0,1,2] as row}
                {#each [0,1,2,3,4,5,6] as key}
                  <path d={`M${116 + key * 14 + row * 2} ${57 + row * 12}h5`} stroke-width="5"/>
                {/each}
              {/each}
              <path d="M139 95H181" stroke-width="5"/>
            {/if}
          </svg>
          <span class="title">{role}<ArrowRight /></span>
          <span class="description" id={"description-" + i}>
            {i ? "Let another device control this computer." : "Use this device to control a computer."}
          </span>
        </button>
      {/each}
    </div>
    {#if quit}
      <button class="quit" onclick={quit}><Power size={17}/>Quit</button>
    {/if}
  </div>
</main>

<style>
  .role-menu {
    display: grid;
    place-items: center;
    overflow: auto;
    padding: 2rem;
  }
  .chooser { width: min(58rem, 91vw); text-align: center; }
  .wordmark, .title { display: flex; align-items: center; }
  .wordmark { justify-content: center; gap: .65rem; font-size: 1.45rem; font-weight: 720; letter-spacing: -.045em; }
  .wordmark i { width: 3rem; }
  h1 { font-size: clamp(1.8rem, 3.35vw, 2.8rem); margin: 1.5rem 0 2rem; font-weight: 650; letter-spacing: -.045em; }
  .roles { display: grid; grid-template-columns: 1fr 1fr; gap: 1.4rem; }
  .role {
    --light: #65dcff;
    --base: #112535;
    --halo: #00799a52;
    display: block;
    text-align: left;
    padding: 1.4rem 1.8rem 2rem;
    white-space: normal;
    color: #f7fbff;
    border-radius: 1.35rem;
    background: radial-gradient(ellipse at 50% 20%, var(--halo), transparent 72%), var(--base);
    border: 1px solid color-mix(in srgb, var(--light) 34%, transparent);
    box-shadow: 0 1.1rem 2rem #020b1733;
    transition: transform .16s, box-shadow .16s;
  }
  .role + .role { --light: #aeb8ff; --base: #1a213d; --halo: #5465db50; }
  .role > svg { width: 100%; height: min(12.5rem, 25vh); color: var(--light); }
  .shell { fill: var(--base); }
  .title { justify-content: space-between; font-weight: 700; font-size: 2rem; letter-spacing: -.04em; margin: .9rem 0 .25rem; }
  .title :global(svg) { color: var(--light); }
  .description { font-size: 1.04rem; font-weight: 470; opacity: .82; }
  .role:is(:hover,:focus-visible):enabled { transform: translateY(-.3rem); box-shadow: 0 0 0 2px var(--light), 0 1rem 3rem var(--halo); }
  .role:active:enabled { transform: scale(.99); }
  .quit { margin: 1.8rem auto 0; background: transparent; color: inherit; border-color: transparent; }
  :global([data-theme="xbox"]) .role-menu .role {
    --light: #247705;
    --base: #f4f8f1;
    --halo: #aeed6655;
    color: var(--ink);
    background: radial-gradient(ellipse at 50% 15%, var(--halo), transparent 76%), var(--glass);
  }
  @media (max-height: 530px) {
    .role-menu { padding: .8rem; }
    h1, .quit { margin: .7rem auto; }
    .role { padding: .6rem 1.45rem 1.2rem; }
  }
  @media (prefers-reduced-motion: reduce) { .role { transition: none; } }
</style>

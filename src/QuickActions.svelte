<script lang="ts">
  import { onDestroy } from "svelte";
  import { Copy, Scissors, ClipboardPaste, Menu } from "@lucide/svelte";
  let {
    clipboardEnabled,
    gamepadEnabled,
    shortcut,
    buttons,
  }: {
    clipboardEnabled: boolean;
    gamepadEnabled: boolean;
    shortcut: (keys: string) => void;
    buttons: (mask: number) => void;
  } = $props();
  const clipboard = [
    { label: "Copy", keys: "Ctrl+C", Icon: Copy },
    { label: "Cut", keys: "Ctrl+X", Icon: Scissors },
    { label: "Paste", keys: "Ctrl+V", Icon: ClipboardPaste },
  ];
  const controls = [
    { label: "Select", bit: 0x20 },
    { label: "Xbox Home", bit: 0x400 },
    { label: "Start", bit: 0x10 },
  ];
  const held = new Map<number, number>();
  let mask = $state(0);
  function update() {
    let next = 0;
    for (const bit of held.values()) next |= bit;
    mask = next;
    buttons(mask);
  }
  function press(e: PointerEvent, bit: number) {
    if (!gamepadEnabled || e.button !== 0) return;
    (e.currentTarget as HTMLButtonElement).setPointerCapture(e.pointerId);
    held.set(e.pointerId, bit);
    update();
  }
  function release(e: PointerEvent) {
    if (held.delete(e.pointerId)) update();
  }
  function clear() {
    held.clear();
    update();
  }
  function activate(e: MouseEvent, bit: number) {
    // Keyboard and assistive activation have no preceding pointer press.
    if (e.detail === 0 && gamepadEnabled) {
      buttons(mask | bit);
      buttons(mask);
    }
  }
  $effect(() => {
    if (!gamepadEnabled) clear();
  });
  onDestroy(clear);
</script>

<svelte:window onblur={clear} />
<svelte:document
  onvisibilitychange={() => {
    if (document.hidden) clear();
  }}
/>
<section class="panel" aria-label="Clipboard">
  <h2>Clipboard</h2>
  <div class="actions">
    {#each clipboard as { label, keys, Icon }}
      <button
        disabled={!clipboardEnabled}
        title={keys}
        onclick={() => shortcut(keys)}
      >
        <Icon aria-hidden="true" /><span>{label}</span>
      </button>
    {/each}
  </div>
</section>
<section class="panel" aria-label="Controller">
  <h2>Controller</h2>
  <div class="actions">
    {#each controls as { label, bit }}
      <button
        class:home={bit === 0x400}
        class:held={!!(mask & bit)}
        disabled={!gamepadEnabled}
        aria-label={label}
        title={label}
        onpointerdown={(e) => press(e, bit)}
        onpointerup={release}
        onpointercancel={release}
        onlostpointercapture={release}
        oncontextmenu={(e) => e.preventDefault()}
        onclick={(e) => activate(e, bit)}
      >
        {#if bit === 0x400}
          <svg viewBox="0 0 24 24" aria-hidden="true" fill="currentColor">
            <circle cx="12" cy="12" r="11" />
            <path
              fill="#103420"
              d="M4 4.5Q7 3 12 6.8Q17 3 20 4.5Q17.5 5 14.1 8.6Q21 16 20 19Q18 15.5 12 11Q6 15.5 4 19Q3 16 9.9 8.6Q6.5 5 4 4.5Z"
            />
          </svg>
        {:else if bit === 0x20}
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M6 15H2V4H16V7" /><rect
              x="8"
              y="9"
              width="14"
              height="11"
              rx="1"
            />
          </svg>
        {:else}<Menu aria-hidden="true" />{/if}
        <span>{bit === 0x400 ? "Home" : label}</span>
      </button>
    {/each}
  </div>
</section>

<style>
  .actions {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap);
    min-height: 44px;
    flex: 1;
  }
  .actions button {
    touch-action: none;
    user-select: none;
    -webkit-touch-callout: none;
    min-height: 44px;
    padding: 0;
    gap: 0.4em;
    flex-direction: column;
    line-height: 1.1;
    font-size: 0.95em;
  }
  .actions :global(svg) {
    height: 1.55em;
    width: 1.55em;
  }
  .actions button.home {
    background: linear-gradient(145deg, #1b513e, #16382e);
    border-color: #49c68e66;
    color: #9cf5b6;
  }
  .actions button.home:hover:enabled {
    background: #236046;
  }
  .actions button.held:enabled {
    color: #042430;
    background: var(--accent);
  }
  .actions button.home.held:enabled {
    background: #89f3a9;
    color: #103420;
  }
  .actions button.home.held svg {
    color: white;
  }
  @media (max-height: 650px), (min-aspect-ratio: 2/1) {
    .actions button {
      flex-direction: row;
      font-size: min(1em, 2.5vh);
    }
    .actions :global(svg) {
      height: 1.3em;
      width: 1.3em;
    }
  }
</style>

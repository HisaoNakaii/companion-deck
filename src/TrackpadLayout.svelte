<script lang="ts">
  import { Check } from "@lucide/svelte";
  let { position = $bindable() }: { position: string } = $props();
</script>

<fieldset>
  <legend>Trackpad position</legend>
  <div class="layouts">
    {#each ["Above", "Right", "Below"] as label}
      {@const value = label.toLowerCase()}
      <button
        aria-pressed={value === position}
        onclick={() => (position = value)}
      >
        <span class="diagram" data-position={value} aria-hidden="true">
          <i></i><b></b>
        </span>
        {label}
        {#if position === value}<Check size={14} strokeWidth={3} />{/if}
      </button>
    {/each}
  </div>
</fieldset>

<style>
  legend {
    color: var(--label, #c8d9ee);
    margin-bottom: 0.75rem;
  }
  .layouts {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.65rem;
  }
  button {
    position: relative;
    flex-direction: column;
    padding: 0.85rem 0.25rem;
    color: #afc1d8;
    background: #121e2e;
    border: 1px solid #35465a;
  }
  button[aria-pressed="true"] {
    color: var(--accent);
    background: #12334a;
    border-color: var(--accent);
    box-shadow: inset 0 0 18px #4cdcff09;
  }
  button :global(svg) {
    position: absolute;
    right: 0.45rem;
    top: 0.45rem;
  }
  .diagram {
    width: 3.5rem;
    height: 2.25rem;
    display: flex;
    gap: 3px;
    flex-direction: column;
  }
  .diagram[data-position="right"] {
    flex-direction: row-reverse;
  }
  .diagram[data-position="below"] {
    flex-direction: column-reverse;
  }
  i,
  b {
    display: block;
    border-radius: 3px;
  }
  i {
    background: currentColor;
    flex: 1;
  }
  b {
    flex: 2;
    background:
      repeating-linear-gradient(to right, transparent 0 5px, #172538 5px 7px),
      repeating-linear-gradient(to bottom, #849bb4 0 4px, transparent 4px 6px);
  }
</style>

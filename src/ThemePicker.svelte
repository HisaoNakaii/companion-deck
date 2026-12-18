<script lang="ts">
  import { Check } from "@lucide/svelte";
  let { theme = $bindable() }: { theme: string } = $props();
  const options = [
    { id: "steam", name: "Steam" },
    { id: "xbox", name: "Xbox 360 NXE" },
  ];
</script>

<fieldset>
  <legend>Theme</legend>
  <div class="themes">
    {#each options as choice}
      <button
        aria-pressed={theme === choice.id}
        onclick={() => (theme = choice.id)}
      >
        <span class="sample" data-skin={choice.id} aria-hidden="true">
          <i></i><i></i><i></i><i></i>
        </span>
        <span class="caption">
          {choice.name}
          {#if theme === choice.id}<Check size={17} strokeWidth={3} />{/if}
        </span>
      </button>
    {/each}
  </div>
</fieldset>

<style>
  legend {
    color: var(--label, #c8d9ee);
    margin-bottom: 0.65rem;
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.75rem;
  }
  .themes button {
    display: block;
    padding: 0.3rem;
    overflow: hidden;
    text-align: left;
    border: 1px solid #75869175;
  }
  .themes button[aria-pressed="true"] {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .caption {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.25rem;
    padding: 0.38rem 0.5rem 0.08rem;
    font-weight: 600;
    font-size: 0.94rem;
  }
  .caption :global(svg) {
    color: var(--accent);
  }
  .sample {
    display: grid;
    height: clamp(36px, 6.6vh, 66px);
    grid-template-columns: 1.7fr 1fr 1fr;
    gap: 4px;
    align-content: center;
    overflow: hidden;
    background: radial-gradient(ellipse at 20% 0%, #244d76, #081629);
    padding: 0 12%;
    border-radius: 0.4rem;
  }
  .sample i {
    height: 2em;
    background: linear-gradient(#46617b, #233852);
    border-radius: 3px;
    box-shadow: 0 2px 4px #0003;
    border-top: 1px solid #ffffff70;
  }
  .sample i:first-child {
    background: linear-gradient(120deg, #84efff, #27a3f1);
  }
  .sample i:last-child {
    display: none;
  }
  .sample[data-skin="xbox"] {
    background: url(./horizon.svg) center/100% 100%;
    grid-template-columns: 1.55fr repeat(3, 1fr);
    padding-inline: 15%;
    gap: 3px;
  }
  .sample[data-skin="xbox"] i {
    display: block;
    background: linear-gradient(130deg, #fff, #afb7b6);
    transform: perspective(5em) rotateY(-20deg);
  }
  .sample[data-skin="xbox"] i:first-child {
    background: linear-gradient(135deg, #ccff59, #3eb100 65%, #218900);
    transform: scale(1.18);
    z-index: 1;
  }
</style>

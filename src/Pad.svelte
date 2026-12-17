<script lang="ts">
  import { onDestroy } from "svelte";
  import { ChevronsLeft, ChevronsRight, Pointer } from "@lucide/svelte";
  let {
    frame,
    sensitivity,
    scrollSpeed,
    touch,
    enabled,
  }: {
    frame: (x: number, y: number, w: number, m: number) => void;
    sensitivity: number;
    scrollSpeed: number;
    touch: (active: boolean) => void;
    enabled: boolean;
  } = $props();
  let contacts = $state<
      Record<
        number,
        { x: number; y: number; bit: number; t: number; travel: number }
      >
    >({}),
    mask = $state(0),
    rx = 0,
    ry = 0,
    scroll = 0,
    multi = false;
  let fingers = $derived(Object.values(contacts).filter((p) => !p.bit));
  let marker = $state({ x: 0, y: 0, show: false });
  function buttons() {
    let next = Object.values(contacts).reduce((n, c) => n | c.bit, 0);
    if (next !== mask) {
      mask = next;
      frame(0, 0, 0, mask);
    }
  }
  function down(e: PointerEvent, bit: number) {
    if (e.button !== 0) return;
    e.preventDefault();
    let el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    touch(true);
    contacts[e.pointerId] = {
      x: e.clientX,
      y: e.clientY,
      bit,
      t: performance.now(),
      travel: 0,
    };
    if (bit) {
      multi = true;
      buttons();
    } else {
      if (fingers.length > 1 || mask) multi = true;
      mark(el, e);
    }
  }
  function mark(el: HTMLElement, e: PointerEvent) {
    let b = el.getBoundingClientRect();
    marker = { x: e.clientX - b.left, y: e.clientY - b.top, show: true };
  }
  function move(e: PointerEvent) {
    let c = contacts[e.pointerId];
    if (!c || c.bit) return;
    mark(e.currentTarget as HTMLElement, e);
    let x = e.clientX - c.x,
      y = e.clientY - c.y;
    c.x = e.clientX;
    c.y = e.clientY;
    c.travel += Math.hypot(x, y);
    if (fingers.length > 1) scroll += (y * scrollSpeed) / (36 * fingers.length);
    else {
      rx += x * sensitivity;
      ry += y * sensitivity;
    }
    let dx = Math.trunc(rx),
      dy = Math.trunc(ry),
      w = Math.trunc(scroll);
    if (dx || dy || w) {
      frame(dx, dy, w, mask);
      rx -= dx;
      ry -= dy;
      scroll -= w;
    }
  }
  function up(e: PointerEvent) {
    let c = contacts[e.pointerId];
    if (!c) return;
    delete contacts[e.pointerId];
    if (!Object.keys(contacts).length) touch(false);
    buttons();
    if (
      e.type === "pointerup" &&
      !c.bit &&
      !multi &&
      c.travel < 7 &&
      performance.now() - c.t < 260
    ) {
      frame(0, 0, 0, 1);
      frame(0, 0, 0, 0);
    }
    if (!fingers.length) {
      marker.show = false;
      rx = ry = scroll = 0;
      multi = false;
    }
  }
  function reset() {
    contacts = {};
    touch(false);
    buttons();
    multi = false;
    marker.show = false;
    rx = ry = scroll = 0;
  }
  onDestroy(reset);
</script>

<svelte:window onblur={reset} />
<div class="padrow" class:offline={!enabled}>
  <button
    class="track"
    aria-label="Trackpad"
    onpointerdown={(e) => down(e, 0)}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onlostpointercapture={up}
  >
    <span class="corners"></span>
    {#if marker.show}<span
        class="contact"
        style:left={marker.x + "px"}
        style:top={marker.y + "px"}
      ></span>{:else}
      <span class="flex flex-col items-center gap-1.5">
        <Pointer size="1.65em" strokeWidth={1.6} />
        <strong>Trackpad</strong><span class="hint">
          Tap to click <b>·</b> Two fingers to scroll
        </span>
      </span>{/if}
  </button>
  <div class="mousegrid">
    {#each ["Left", "Middle", "Right", "M4", "M5"] as label, i}
      <button
        class="mousekey"
        class:active={!!(mask & (1 << i))}
        class:side={i > 2}
        onpointerdown={(e) => down(e, 1 << i)}
        onpointerup={up}
        onpointercancel={up}
        onlostpointercapture={up}
        onclick={(e) => {
          if (e.detail === 0) {
            frame(0, 0, 0, 1 << i);
            frame(0, 0, 0, 0);
          }
        }}
      >
        {#if i < 3}
          <svg
            width="22"
            height="28"
            viewBox="0 0 24 30"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
          >
            <rect x="3" y="2" width="18" height="26" rx="9" /><path
              d="M3 13H21M12 2V13"
            /><path
              stroke="none"
              fill="var(--accent)"
              d={[
                "M5 11Q5 5 10.5 4.2V11Z",
                "M10 5h4v6h-4Z",
                "M19 11Q19 5 13.5 4.2V11Z",
              ][i]}
            />
          </svg>
        {:else if i === 3}<ChevronsLeft size="1.25em" />{/if}
        {label}
        {#if i === 4}<ChevronsRight size="1.25em" />{/if}
      </button>
    {/each}
  </div>
</div>

<script lang="ts">
  import {
    ArrowBigUp,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Delete,
    CornerDownLeft,
    ArrowRightToLine,
    Clipboard,
    ChevronsUp,
    Space,
  } from "@lucide/svelte";
  import { onDestroy } from "svelte";
  let {
    send,
    scale,
    caps = $bindable(false),
  }: {
    send: (keys: string, text: string) => void;
    scale: number;
    caps: boolean;
  } = $props();
  const rows = [
    ["\x60", ..."1234567890-=", "Backspace"],
    ["Tab", ..."QWERTYUIOP[]\\"],
    ["Caps", ..."ASDFGHJKL;'", "Enter"],
    ["Shift", ..."ZXCVBNM,./", "Shift"],
    ["Esc", "Ctrl", "Alt", "Space", "Left", "Up", "Down", "Right", "Paste"],
  ];
  const shiftMap = Object.fromEntries(
    [..."\x601234567890-=[]\\;',./"].map((v, i) => [
      v,
      [...'~!@#$%^&*()_+{}|:"<>?'][i],
    ]),
  );
  const icons: Record<string, typeof Delete> = {
    Shift: ArrowBigUp,
    Backspace: Delete,
    Enter: CornerDownLeft,
    Tab: ArrowRightToLine,
    Caps: ChevronsUp,
    Paste: Clipboard,
    Left: ArrowLeft,
    Right: ArrowRight,
    Up: ArrowUp,
    Down: ArrowDown,
    Space,
  };
  const widths: Record<string, number> = {
    Backspace: 1.8,
    Tab: 1.8,
    Caps: 2,
    Enter: 1.8,
    Shift: 2.4,
    Esc: 1.2,
    Ctrl: 1.25,
    Alt: 1.15,
    Space: 5.1,
    Paste: 1.65,
  };
  let mods = $state<string[]>([]),
    held = $state<Record<number, string>>({}),
    used = new Set<number>(),
    timers = new Map<number, number>();
  let shifted = $derived(mods.includes("Shift"));
  function glyph(k: string) {
    return shiftMap[k] && shifted ? shiftMap[k] : k;
  }
  function press(k: string) {
    if (k === "Caps") caps = !caps;
    let key =
      ({ Paste: "Ctrl+V", Caps: "Caps Lock" } as Record<string, string>)[k] ??
      (k.length === 1 ? k.toLowerCase() : k);
    let char =
      k.length === 1
        ? shiftMap[k]
          ? glyph(k)
          : caps !== shifted
            ? k
            : k.toLowerCase()
        : k === "Space"
          ? " "
          : k;
    send(
      [...mods, key].join("+"),
      mods.some((m) => m !== "Shift") ? [...mods, k].join("+") : char,
    );
    for (let id in held) used.add(+id);
    mods = mods.filter((m) => Object.values(held).includes(m));
  }
  function down(e: PointerEvent, k: string) {
    if (e.button !== 0) return;
    if (
      e.pointerType === "touch" &&
      !matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      (e.currentTarget as HTMLElement).animate(
        [
          {
            background: "var(--key-flash, #65d5ff)",
            color: "var(--key-ink, #072338)",
            transform: "translateY(2px)",
          },
          {
            offset: 0.55,
            background: "var(--key-flash, #65d5ff)",
            color: "var(--key-ink, #072338)",
            transform: "translateY(2px)",
          },
          {},
        ],
        135,
      );
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    let id = e.pointerId;
    if (["Shift", "Ctrl", "Alt"].includes(k)) {
      held[id] = k;
      mods = mods.includes(k) ? mods.filter((m) => m !== k) : [...mods, k];
      return;
    }
    press(k);
    if (["Backspace", "Left", "Right", "Up", "Down", "Space"].includes(k))
      timers.set(
        id,
        window.setTimeout(() => {
          timers.set(
            id,
            window.setInterval(() => press(k), 75),
          );
        }, 395),
      );
  }
  function up(e: PointerEvent) {
    let id = e.pointerId;
    clearTimeout(timers.get(id));
    timers.delete(id);
    if (used.delete(id) || e.type === "pointercancel")
      mods = mods.filter((m) => m !== held[id]);
    delete held[id];
  }
  function reset() {
    timers.forEach((t) => clearTimeout(t));
    timers.clear();
    used.clear();
    held = {};
    mods = [];
  }
  onDestroy(reset);
</script>

<svelte:window onblur={reset} />
<div class="keys" style:--scale={scale}>
  {#each rows as row}
    <div class="flex min-h-0 gap-[var(--gap)]">
      {#each row as k}
        {@const Icon = icons[k]}
        {@const active = mods.includes(k) || (k === "Caps" && caps)}
        <button
          class="key"
          class:small={k.length > 1}
          class:letter={k.length === 1}
          class:enter={k === "Enter"}
          class:active
          aria-label={k}
          title={k}
          style:flex-grow={widths[k] ?? 1}
          onpointerdown={(e) => down(e, k)}
          onpointerup={up}
          onpointercancel={up}
          onlostpointercapture={up}
          onclick={(e) => {
            if (e.detail === 0) {
              if (["Shift", "Ctrl", "Alt"].includes(k))
                mods = mods.includes(k)
                  ? mods.filter((m) => m !== k)
                  : [...mods, k];
              else press(k);
            }
          }}
        >
          {#if shiftMap[k]}<span class="secondary">
              {shifted ? k : shiftMap[k]}
            </span>{/if}
          {#if Icon}<Icon size="1.42em" strokeWidth={1.9} />{/if}
          {#if !Icon || ["Tab", "Caps", "Shift", "Enter", "Paste"].includes(k)}<span
              class:optional={!!Icon}
            >
              {glyph(k)}
            </span>{/if}
          {#if k === "F" || k === "J"}<i></i>{/if}
        </button>
      {/each}
    </div>
  {/each}
</div>

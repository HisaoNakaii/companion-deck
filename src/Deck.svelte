<script lang="ts">
  import {
    Plus,
    Pencil,
    Copy,
    ChevronLeft,
    ChevronRight,
    Trash2,
    Check,
    X,
    Grip,
    Keyboard,
    AppWindow,
    Layers,
  } from "@lucide/svelte";
  type Tile = { label: string; type: string; app: string; keys: string };
  type Page = { name: string; tiles: (Tile | null)[] };
  let {
    action,
    notify,
  }: { action: (v: any) => void; notify: (v: any) => void } = $props();
  let pages = $state<Page[]>(JSON.parse(localStorage.decks || "[]")),
    index = $state(Number(localStorage.page || 0)),
    editing = $state(false),
    target = $state(-1),
    move = $state(-1),
    record = $state(false),
    title = $state(""),
    dialog = $state(""),
    tile = $state<Tile>({ label: "", keys: "", type: "key", app: "" });
  let page = $derived(pages[index]);
  $effect(() => {
    localStorage.decks = JSON.stringify(pages);
    localStorage.page = String(index);
  });
  function add() {
    title = "Page " + (pages.length + 1);
    dialog = "New page";
  }
  function swap(i: number, j: number) {
    if (j < 0 || j >= pages.length) return;
    [pages[i], pages[j]] = [pages[j], pages[i]];
    index = j;
  }
  function select(i: number) {
    let t = page.tiles[i];
    if (editing && move !== -1) {
      [page.tiles[i], page.tiles[move]] = [page.tiles[move], page.tiles[i]];
      move = -1;
      return;
    }
    if (!t || editing) {
      target = i;
      tile = t ? { ...t } : { label: "", keys: "", type: "key", app: "" };
      dialog = t ? "Edit button" : "Add button";
      record = false;
      return;
    }
    action(
      t.type === "macro"
        ? {
            type: "macro",
            app: t.app,
            steps: t.keys.split(",").map((k) => k.trim()),
          }
        : t,
    );
  }
  function save() {
    if (dialog.endsWith("page")) {
      if (!title.trim()) return notify("Enter a page name");
      if (dialog === "New page") {
        pages.push({ name: title.trim(), tiles: Array(12).fill(null) });
        index = pages.length - 1;
      } else page.name = title.trim();
    } else {
      if (
        !tile.label.trim() ||
        !(tile.type === "launch" ? tile.app : tile.keys).trim()
      )
        return notify("Fill in the label and action");
      if (
        tile.type === "macro" &&
        (tile.keys.split(",").length > 12 ||
          tile.keys.split(",").some((k) => !k.trim()))
      )
        return notify("Enter 1–12 steps separated by commas");
      page.tiles[target] = {
        ...tile,
        app: tile.app.trim(),
        keys: tile.keys.trim(),
      };
    }
    dialog = "";
    record = false;
  }
  function capture(e: KeyboardEvent) {
    if (!dialog) return;
    if (e.key === "Escape") {
      dialog = "";
      record = false;
      return;
    }
    if (!record) return;
    e.preventDefault();
    if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
    tile.keys = [
      e.ctrlKey && "Ctrl",
      e.altKey && "Alt",
      e.shiftKey && "Shift",
      e.metaKey && "Win",
      e.key === " " ? "Space" : e.key.replace("Arrow", ""),
    ]
      .filter(Boolean)
      .join("+");
    record = false;
  }
</script>

<svelte:window onkeydown={capture} />
{#if !page}
  <div class="m-auto flex flex-col items-center gap-4">
    <Layers size={44} color="var(--accent)" />
    <h2>Shortcut decks</h2>
    <p>Build a page of shortcuts, apps and macros.</p>
    <button class="primary" onclick={add}><Plus />Create page</button>
  </div>
{:else}
  <div class="flex items-center gap-2 overflow-x-auto shrink-0">
    {#each pages as p, i}<button
        class:primary={index === i}
        onclick={() => {
          index = i;
          move = -1;
        }}
      >
        {p.name}
      </button>{/each}
    <button aria-label="New page" disabled={pages.length >= 6} onclick={add}>
      <Plus />
    </button>
    <button
      class="ml-auto"
      onclick={() => {
        editing = !editing;
        move = -1;
      }}
    >
      {#if editing}<Check />Done{:else}<Pencil />Edit{/if}
    </button>
  </div>
  {#if editing}<div class="flex gap-2 items-center">
      {#if move >= 0}Choose a destination{:else}
        <button
          aria-label="Earlier"
          disabled={!index}
          onclick={() => swap(index, index - 1)}
        >
          <ChevronLeft />
        </button>
        <button
          onclick={() => {
            title = page.name;
            dialog = "Rename page";
          }}
        >
          Rename
        </button>
        <button
          aria-label="Later"
          disabled={index === pages.length - 1}
          onclick={() => swap(index, index + 1)}
        >
          <ChevronRight />
        </button>
        <button
          disabled={pages.length >= 6}
          onclick={() => {
            pages.push(JSON.parse(JSON.stringify(page)));
            index = pages.length - 1;
            page.name = (page.name + " copy").slice(0, 24);
          }}
        >
          <Copy />Duplicate
        </button>
        <button
          onclick={() => {
            if (confirm("Delete this page?")) {
              pages.splice(index, 1);
              index = 0;
            }
          }}
        >
          <Trash2 />Delete
        </button>{/if}
    </div>{/if}
  <div class="grid grid-cols-4 grid-rows-3 gap-3 min-h-0 grow">
    {#each page.tiles as t, i}
      <button
        class="tile"
        class:active={i === move}
        aria-label={t?.label || "Add button " + (i + 1)}
        draggable={editing && !!t}
        ondragstart={(e) => e.dataTransfer?.setData("text/plain", String(i))}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
          e.preventDefault();
          let j = Number(e.dataTransfer?.getData("text/plain"));
          if (editing && Number.isInteger(j) && j >= 0 && j < 12) {
            move = j;
            select(i);
          }
        }}
        onclick={() => select(i)}
      >
        {#if t}{@const Icon =
            t.type === "key"
              ? Keyboard
              : t.type === "launch"
                ? AppWindow
                : Layers}<Icon />{t.label}{:else}<Plus opacity={0.5} />{/if}
      </button>{/each}
  </div>{/if}
{#if dialog}<div class="overlay">
    <div role="dialog" aria-label={dialog} class="dialog">
      <div class="flex items-center justify-between">
        <h2>{dialog}</h2>
        <button aria-label="Close editor" onclick={() => (dialog = "")}>
          <X />
        </button>
      </div>
      {#if dialog.endsWith("page")}<label>
          Page name<input maxlength="24" bind:value={title} />
        </label>
      {:else}
        <label>Label<input maxlength="24" bind:value={tile.label} /></label>
        <select aria-label="Action" bind:value={tile.type}>
          <option value="key">Keystrokes</option><option value="launch">
            Launch app
          </option><option value="macro">Macro</option>
        </select>
        <label>
          App alias {tile.type === "launch" ? "" : "(optional)"}<input
            maxlength="40"
            bind:value={tile.app}
          />
        </label>
        {#if tile.type !== "launch"}<label>
            {tile.type === "key" ? "Shortcut" : "Macro steps"}<input
              maxlength="64"
              placeholder={tile.type === "key"
                ? "Ctrl+C"
                : "Ctrl+T, Ctrl+V, Enter"}
              bind:value={tile.keys}
            />
          </label>
          {#if tile.type === "key"}<button onclick={() => (record = !record)}>
              {record ? "Press a shortcut…" : "Record shortcut"}
            </button>{/if}{/if}
        {#if page.tiles[target]}<div class="flex gap-3">
            <button
              onclick={() => {
                move = target;
                dialog = "";
              }}
            >
              <Grip />Move
            </button><button
              onclick={() => {
                page.tiles[target] = null;
                dialog = "";
              }}
            >
              <Trash2 />Remove
            </button>
          </div>{/if}
      {/if}
      <button class="primary" onclick={save}>Save</button>
    </div>
  </div>{/if}

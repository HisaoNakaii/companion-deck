<script lang="ts">
  import { createSlider } from "./slider";
  import { untrack } from "svelte";
  import MainMenu from "./MainMenu.svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    Keyboard as Keys,
    SlidersHorizontal,
    LayoutGrid,
    Settings,
    Maximize,
    Minimize,
    Monitor,
    Wifi,
    Touchpad,
    Gamepad2,
    Mouse,
    X,
    Search,
    ArrowLeft,
    Sun,
    Volume2,
    VolumeX,
    SkipBack,
    SkipForward,
    Play,
    Plus,
    Minus,
    ChevronDown,
    ArrowRight,
  } from "@lucide/svelte";
  import Keyboard from "./Keyboard.svelte";
  import Pad from "./Pad.svelte";
  import Deck from "./Deck.svelte";
  import { listen } from "@tauri-apps/api/event";
  import {
    controller,
    gamepads,
    choose,
    receive,
    diagnostic,
    type NativeSnapshot,
    type Device,
  } from "./controller";
  import QuickActions from "./QuickActions.svelte";
  import ExitDialog from "./ExitDialog.svelte";
  import ThemePicker from "./ThemePicker.svelte";
  import TrackpadLayout from "./TrackpadLayout.svelte";
  let setButtons: (mask: number) => void = () => {};
  let exitDialog: ExitDialog;
  let exiting = $state(false);
  const native = isTauri();
  const tabs = ["Keyboard", "System", "Decks"],
    icons = [Keys, SlidersHorizontal, LayoutGrid];
  let inputStatus = $state("");
  let devices = $state<Device[]>([]);
  let touching = false,
    resumeStickAt = 0,
    pointerStarted = false;
  function touch(active: boolean) {
    touching = active;
    resumeStickAt = performance.now() + 120;
  }
  const defaults = {
    theme: "steam",
    touchSpeed: 3.5,
    scrollSpeed: 1.2,
    stickSpeed: 2,
    joystick: true,
    deadZone: 0.18,
    acceleration: true,
    device: "",
    axes: "auto",
  };
  let prefs = $state({
    tab: 0,
    pad: true,
    position: "above",
    scale: 100,
    ...defaults,
    host: "My PC",
    port: 7943,
    address: "",
    remember: true,
    recent: [] as string[],
    ...JSON.parse(localStorage.prefs || "{}"),
  });
  if (prefs.theme !== "xbox") prefs.theme = "steam";
  $effect.pre(() => {
    document.documentElement.dataset.theme = prefs.theme;
  });
  const selected = $derived(
    prefs.device
      ? devices.find((d) => d.key === prefs.device)
      : devices.filter((d) => d.steam).length === 1
        ? devices.find((d) => d.steam)
        : devices.filter((d) => d.standard).length === 1
          ? devices.find((d) => d.standard)
          : devices.length === 1
            ? devices[0]
            : undefined,
  );
  const axisOffset = $derived(prefs.axes === "auto" ? 0 : Number(prefs.axes));
  $effect(() => {
    localStorage.prefs = JSON.stringify(prefs);
  });
  let modal = $state(""),
    full = $state(false),
    mode = $state("Client"),
    busy = $state(false),
    code = $state(""),
    hostCode = $state(""),
    hosts = $state<any[]>([]),
    hosting = $state(""),
    remote = $state<any>(null),
    caps = $state(false),
    toast = $state(""),
    timer = 0,
    preview = $state(""),
    playing = $state(false),
    volume = $state(0),
    brightness = $state(0),
    linux = $state(false),
    windows = $state(false),
    manageFirewall = $state(true),
    networkMessage = $state(""),
    bt = $state<any>(null),
    reconnect = $state(false),
    aliases = $state("{}");
  let online = $derived(!!remote || bt?.state === "ready"),
    name = $derived(remote?.name || bt?.peer || "Connect");
  function notify(value: any) {
    toast = String(value);
    clearTimeout(timer);
    timer = window.setTimeout(() => (toast = ""), 2800);
  }
  async function call(cmd: string, args: any = {}) {
    if (!native) throw "Open the desktop app to connect a device.";
    return await invoke<any>(cmd, args);
  }
  const levels = [
    createSlider("volume", (v) => (volume = v), sendLevel, notify),
    createSlider("brightness", (v) => (brightness = v), sendLevel, notify),
  ];
  async function sendLevel(type: "volume" | "brightness", value: number) {
    const result = await call("action", { data: { type, value } });
    return result?.[type];
  }
  function resetLevels() {
    levels.forEach((slider) => slider.reset());
  }
  function sync(data: any, snapshot = levels.map((slider) => slider.snapshot())) {
    remote = data;
    reconnect = false;
    levels[0].sync(data.audio?.volume ?? 0, snapshot[0]);
    levels[1].sync(data.brightness ?? 0, snapshot[1]);
    if (data.capsLock != null) caps = data.capsLock;
  }
  async function task(run: () => Promise<any>) {
    if (busy) return;
    busy = true;
    try {
      await run();
    } catch (e) {
      notify(e);
    } finally {
      busy = false;
    }
  }
  function connect(resume = false) {
    task(async () => {
      let data = await call("connect", {
        address: prefs.address.trim(),
        code: resume ? "" : code,
        remember: prefs.remember,
      });
      resetLevels();
      sync(data);
      code = "";
      preview = "";
      modal = "";
      prefs.recent = [
        prefs.address,
        ...prefs.recent.filter((x: string) => x !== prefs.address),
      ].slice(0, 8);
    });
  }
  async function disconnect() {
    resetLevels();
    playing = false;
    pointerStarted = false;
    mask = 0;
    frames = [];
    reconnect = false;
    remote = null;
    bt = null;
    caps = false;
    await call("disconnect").catch(notify);
  }
  function open() {
    mode = bt ? "Bluetooth" : "Client";
    modal = "Connect";
  }
  async function fullscreen() {
    try {
      if (native) {
        let w = getCurrentWindow();
        await w.setFullscreen(!(await w.isFullscreen()));
        full = await w.isFullscreen();
      } else {
        if (document.fullscreenElement) await document.exitFullscreen();
        else await document.documentElement.requestFullscreen();
        full = !!document.fullscreenElement;
      }
    } catch (e) {
      notify(e);
    }
  }
  let queue = Promise.resolve(),
    pending = 0;
  function action(data: any) {
    if (!online) {
      notify("Connect a host to send commands");
      return;
    }
    if (pending >= 32) {
      notify("Input queue full");
      return;
    }
    pending++;
    queue = queue
      .then(async () => {
        let result = await call("action", { data });
        if (result?.muted != null && remote) remote.audio = result;
      })
      .catch(notify)
      .finally(() => pending--);
  }
  function send(keys: string, text: string) {
    if (!online) {
      if (keys === "Caps Lock") return;
      preview =
        text === "Backspace"
          ? preview.slice(0, -1)
          : text === "Enter"
            ? ""
            : (preview + (text.length === 1 ? text : " [" + text + "] ")).slice(
                -60,
              );
      return;
    }
    action({ type: "key", keys });
  }
  let frames: number[][] = [],
    sending = false;
  async function flush() {
    if (sending) return;
    sending = true;
    try {
      while (frames.length) {
        let batch = frames.splice(0);
        await call("pointer", { frames: batch });
      }
    } catch (e) {
      frames = [];
      pointerStarted = false;
      notify(e);
    } finally {
      sending = false;
    }
  }
  let mask = 0;
  function frame(x: number, y: number, w: number, m: number) {
    mask = m;
    if (!online) {
      if (m)
        notify(
          ["", "Left click", "Middle click", "", "Right click"][m] ||
            "Mouse " + (m === 8 ? "4" : "5"),
        );
      return;
    }
    if (remote?.pointer === false) {
      notify("Pointer unavailable on this host");
      return;
    }
    pointerStarted = true;
    let last = frames.at(-1);
    if (last && last[3] === m) {
      last[0] += x;
      last[1] += y;
      last[2] += w;
    } else frames.push([x, y, w, m]);
    void flush();
  }
  function setMode(forward: boolean) {
    if (forward === playing) return;
    if (!forward) {
      playing = false;
      return;
    }
    if (!remote?.gamepad) {
      notify("Pair with a controller-enabled host first");
      return;
    }
    if (!choose(gamepads(), prefs.device)) {
      modal = "Settings";
      showController = true;
      notify(
        gamepads().length
          ? "Choose a connected controller."
          : "No controller detected. Check input status.",
      );
      return;
    }
    playing = true;
  }
  let showController = $state(false);
  let screen = $state<"Menu" | "Client" | "Host">("Menu");
  let leaveDialog: HTMLDialogElement;
  let restore = false;
  function chooseRole(role: "Client" | "Host") {
    task(async () => {
      const data = native ? await call("config", { client: role === "Client" }) : {};
      linux = !!data.linux;
      windows = !!data.windows;
      if (role === "Client") {
        mode = "Client";
        restore = !!data.last;
        if (restore) prefs.address = data.last;
      } else {
        hostCode = data.code ?? "";
        aliases = JSON.stringify(data.aliases ?? {}, null, 2);
        networkMessage = "";
      }
      screen = role;
    });
  }
  function mainMenu() {
    if (busy) return;
    if (hosting || online || reconnect || bt) leaveDialog.showModal();
    else leaveRole();
  }
  function leaveRole() {
    task(async () => {
      leaveDialog.close();
      if (native) await call("prepare_exit");
      playing = pointerStarted = touching = reconnect = caps = false;
      mask = 0;
      frames = [];
      remote = bt = null;
      modal = hosting = code = preview = toast = "";
      hosts = [];
      screen = "Menu";
    });
  }
  $effect(() => {
    if (screen === "Client") return untrack(startClient);
  });
  function startClient() {
    let unsubscribe: (() => void) | undefined,
      disposed = false;
    let polling = false;
    if (native && linux)
      void listen<NativeSnapshot>("native-pads", (e) => receive(e.payload))
        .then((stop) => {
          if (disposed) stop();
          else unsubscribe = stop;
        })
        .catch(() => receive({ pads: [], message: "Native controller listener unavailable." }));
    if (restore) {
      reconnect = true;
      void poll(true);
    }
    async function poll(initial = false) {
      if (disposed || polling || (busy && !initial) || !native) return;
      polling = true;
      try {
        if (bt) {
          let info = await call("bluetooth", { peer: null });
          if (!disposed && bt) bt = info;
        } else if (remote || reconnect) {
          const snapshot = levels.map((slider) => slider.snapshot());
          let data = await call("status");
          if (!disposed && (remote || reconnect)) sync(data, snapshot);
        }
      } catch (e) {
        if (!disposed && (remote || reconnect)) {
          mask = 0;
          pointerStarted = false;
          frames = [];
          resetLevels();
          remote = null;
          playing = false;
          reconnect = !String(e).includes("pair again");
          if (!reconnect) notify(e);
        }
      } finally {
        polling = false;
      }
    }
    let heartbeat = setInterval(() => {
      if (
        pointerStarted &&
        online &&
        !bt &&
        remote?.pointer !== false &&
        document.hasFocus() &&
        !document.hidden
      )
        frame(0, 0, 0, mask);
    }, 900);
    let t = setInterval(poll, 3000);
    const input = controller(
      () => !!online && !exiting,
      () => playing,
      () => prefs,
      () =>
        touching ||
        performance.now() < resumeStickAt ||
        !!modal ||
        remote?.pointer === false,
      (list) => {
        if (modal === "Settings") {
          devices = list;
          inputStatus = diagnostic();
        }
      },
      (x, y) => frame(x, y, 0, mask),
      () => prefs.tab === 1 && !!remote?.gamepad && !modal && !exiting,
      (r) => call("report", { report: r }),
      (e) => {
        playing = false;
        notify(e);
      },
    );
    setButtons = input.setButtons;
    return () => {
      resetLevels();
      disposed = true;
      unsubscribe?.();
      clearInterval(t);
      clearInterval(heartbeat);
      input.stop();
    };
  }
</script>

<svelte:window
  onpointerup={(e) => levels.forEach((slider) => slider.end(e.pointerId))}
  onpointercancel={(e) => levels.forEach((slider) => slider.end(e.pointerId))}
  onblur={() => levels.forEach((slider) => slider.end())}
  onkeydown={(e) => {
    if (e.key === "Escape" && !leaveDialog.open) modal = "";
  }}
/>
{#if screen === "Menu"}
  <MainMenu choose={chooseRole} {busy} quit={native ? () => exitDialog.ask() : undefined} />
{:else if screen === "Host"}
  <main class="host-page">
    <section class="dialog host-window" aria-label="Host connection">
      <div class="flex items-center justify-between">
        <button disabled={busy} onclick={mainMenu}><ArrowLeft size={18} />Main menu</button>
        <span class="host-state" class:live={!!hosting}>{hosting ? "Hosting" : "Offline"}</span>
      </div>
      <h2><Monitor />Host connection</h2>
      <label>
        Computer name<input
          disabled={!!hosting}
          maxlength="32"
          bind:value={prefs.host}
        />
      </label>
      <div class="flex gap-4">
        <label>
          LAN port<input
            type="number"
            disabled={!!hosting}
            bind:value={prefs.port}
          />
        </label><label>
          Pairing code<input
            disabled={!!hosting}
            maxlength="24"
            bind:value={hostCode}
          />
        </label>
      </div>
      {#if windows && !hosting}
        <label class="flex items-center gap-2">
          <input type="checkbox" bind:checked={manageFirewall} disabled={busy} />
          Set up Windows Firewall automatically
        </label>
        <p>
          {manageFirewall
            ? "Allow nearby devices on private networks and Mobile Hotspot. Windows may ask for approval."
            : "Use existing firewall rules for this session."}
        </p>
        {#if networkMessage}<p role="status">{networkMessage}</p>{/if}
      {/if}
      {#if hosting}<p>{hosting}</p>{:else}
        <details>
          <summary>Application aliases</summary>
          <p>Map names to absolute executable paths in JSON.</p>
          <textarea aria-label="Aliases" rows="4" bind:value={aliases}
          ></textarea>
        </details>{/if}
      <button
        class="primary"
        disabled={busy}
        onclick={() =>
          task(async () => {
            networkMessage = "";
            try {
              hosting = await call("host", {
                start: !hosting,
                name: prefs.host,
                code: hostCode,
                port: prefs.port,
                manageFirewall,
                aliases: JSON.parse(aliases),
              });
            } catch (error) {
              if (!windows || hosting) throw error;
              networkMessage = String(error);
            }
          })}
      >
        {hosting ? "Stop host" : busy ? "Please wait…" : "Start host"}
      </button>
      {#if windows && !hosting}
        <button
          disabled={busy}
          onclick={() =>
            task(async () => {
              if (!confirm("Remove Companion Deck’s managed firewall rules? Starting a host with automatic setup will restore them.")) return;
              try {
                await call("remove_firewall");
                networkMessage = "Companion Deck firewall rules removed.";
              } catch (error) {
                networkMessage = String(error);
              }
            })}
        >Remove firewall rules</button>
      {/if}
      {#if !hosting}<button
          onclick={() =>
            task(async () => {
              if (confirm("Revoke access for all remembered devices?")) {
                await call("forget");
                notify("Devices forgotten");
              }
            })}
        >
          Forget paired devices
        </button>{/if}
      <p>Use a trusted network. Traffic is unencrypted.</p>
    </section>
  </main>
{:else}
<main oncontextmenu={(e) => e.preventDefault()}>
  <header>
    <button class="brand menu-return" aria-label="Main menu" title="Main menu" disabled={busy} onclick={mainMenu}>
      <i class="deck-logo" role="img" aria-label="Companion Deck"></i><span
        aria-hidden="true"
      >
        Companion <b>Deck</b>
      </span>
    </button>
    <nav>
      {#each tabs as tab, i}{@const Icon = icons[i]}<button
          class:chosen={prefs.tab === i}
          onclick={() => (prefs.tab = i)}
        >
          <Icon />{tab}
        </button>{/each}
    </nav>
    <div class="tools">
      <button class="connect" class:linked={online} onclick={open}>
        <Monitor /><span>
          {reconnect ? "Retrying" : name}
        </span><ChevronDown size={15} />
      </button>
      <button
        aria-label="Settings"
        title="Settings"
        onclick={() => (modal = "Settings")}
      >
        <Settings />
      </button>
      <button aria-label="Full screen" title="Full screen" onclick={fullscreen}>
        {#if full}<Minimize />{:else}<Maximize />{/if}
      </button>
    </div>
  </header>
  <section
    class="surface"
    data-position={prefs.tab === 0 && prefs.pad ? prefs.position : "hidden"}
  >
    {#if prefs.tab === 0}
      {#if prefs.pad}{#key online}<Pad
            {frame}
            sensitivity={prefs.touchSpeed}
            scrollSpeed={prefs.scrollSpeed}
            {touch}
            enabled={!!online}
          />{/key}{/if}
      <Keyboard {send} scale={prefs.scale / 100} bind:caps />
    {:else if prefs.tab === 1}
      <div class="system">
        {#each ["Volume", "Brightness"] as type, i}
          {@const level = i ? brightness : volume}
          {@const disabled = !(
            bt?.state === "ready" ||
            (i ? remote?.brightness != null : remote?.audio)
          )}
          <div class="panel">
            <h2>
              {#if i}<Sun />{:else}<Volume2 />{/if}{type}
            </h2>
            <div class="value">{disabled || bt ? "—" : level + "%"}</div>
            <div class="flex items-center gap-4">
              {#each [-1, 1] as dir}
                <button
                  {disabled}
                  aria-label={type + (dir < 0 ? " down" : " up")}
                  onclick={() => {
                    let value = Math.min(100, Math.max(0, level + dir * 5));
                    if (bt) {
                      action({
                        type: "media",
                        command: type + (dir < 0 ? " down" : " up"),
                      });
                    } else levels[i].set(value);
                  }}
                >
                  {#if dir < 0}<Minus />{:else}<Plus />{/if}
                </button>
                {#if dir === -1 && !bt}<input
                    type="range"
                    aria-label={type}
                    {disabled}
                    value={level}
                    min="0"
                    max="100"
                    step="1"
                    onpointerdown={(e) => levels[i].begin(e.pointerId)}
                    oninput={(e) => levels[i].set(e.currentTarget.valueAsNumber)}
                    onchange={(e) => {
                      const value = e.currentTarget.valueAsNumber;
                      if (value !== (i ? brightness : volume)) levels[i].set(value);
                    }}
                  />{/if}
              {/each}
            </div>
            {#if disabled}<p>
                {online ? "Unavailable on this host" : "No host connected"}
              </p>{/if}
          </div>
        {/each}
        <div class="panel media">
          <h2>Playback</h2>
          <button
            disabled={!online}
            onclick={() =>
              action(
                bt ? { type: "media", command: "Mute" } : { type: "mute" },
              )}
          >
            {#if remote?.audio?.muted}<Volume2 />Unmute{:else}<VolumeX
              />Mute{/if}
          </button>
          {#each ["Previous track", "Play / pause", "Next track"] as command, i}{@const Icon =
              [SkipBack, Play, SkipForward][i]}<button
              class:primary={i === 1}
              aria-label={command}
              disabled={!online}
              onclick={() => action({ type: "media", command })}
            >
              <Icon />
            </button>{/each}
        </div>
        <QuickActions
          clipboardEnabled={online && !exiting && !modal}
          gamepadEnabled={playing && !!remote?.gamepad && !exiting && !modal}
          shortcut={(keys) => action({ type: "key", keys })}
          buttons={(mask) => setButtons(mask)}
        />
      </div>
    {:else}<Deck {action} {notify} />{/if}
  </section>
  <footer>
    <button
      class:lit={prefs.pad}
      onclick={() => {
        if (prefs.tab === 0) prefs.pad = !prefs.pad;
        else {
          prefs.tab = 0;
          prefs.pad = true;
        }
      }}
    >
      <Touchpad />Trackpad <span class="switch" class:on={prefs.pad}></span>
    </button>
    <div class="preview" aria-live="polite">
      {#if preview && !online}<span>{preview}</span><button
          aria-label="Clear preview"
          onclick={() => (preview = "")}
        >
          <X size={16} />
        </button>
      {:else if online}<Wifi size={16} />{name}
      {:else}<span class="status"></span>{reconnect
          ? "Reconnecting…"
          : "Offline"}<span class="footnote">
          · {prefs.tab === 0 ? "Type to preview" : "Connect to a host"}
        </span>{/if}
    </div>
    <div class="mode-choice" role="group" aria-label="Input mode">
      <button aria-pressed={!playing} onclick={() => setMode(false)}>
        <Mouse />Mouse
      </button>
      <button aria-pressed={playing} onclick={() => setMode(true)}>
        <Gamepad2 />Controller
      </button>
    </div>
  </footer>
</main>
{#if modal}
  <div
    class="overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) modal = "";
    }}
  >
    <div class="dialog" role="dialog" aria-modal="true" aria-label={modal}>
      <div class="flex items-center justify-between">
        <h2>{modal === "Settings" ? "Preferences" : "Connection"}</h2>
        <button aria-label="Close" onclick={() => (modal = "")}><X /></button>
      </div>
      {#if modal === "Settings"}
        <button disabled={busy} onclick={mainMenu}><ArrowLeft size={18} />Main menu</button>
        <ThemePicker bind:theme={prefs.theme} />
        <TrackpadLayout bind:position={prefs.position} />
        <label>
          Key label size · {prefs.scale}%<input
            type="range"
            min="75"
            max="125"
            step="5"
            bind:value={prefs.scale}
          />
        </label>
        <div class="pointer-settings">
          <label>
            Trackpad speed <b>{prefs.touchSpeed.toFixed(1)}×</b>
            <input
              aria-label="Trackpad speed"
              type="range"
              min="0.5"
              max="8"
              step="0.1"
              bind:value={prefs.touchSpeed}
            />
          </label>
          <label>
            Scroll speed <b>{prefs.scrollSpeed.toFixed(1)}×</b>
            <input
              aria-label="Scroll speed"
              type="range"
              min="0.3"
              max="3"
              step="0.1"
              bind:value={prefs.scrollSpeed}
            />
          </label>
        </div>
        <label>
          <input type="checkbox" bind:checked={prefs.pad} /> Show trackpad
        </label>
        <section class="stick-settings">
          <label>
            <input type="checkbox" bind:checked={prefs.joystick} /> Joystick mouse
          </label>
          {#if prefs.joystick}
            <label>
              Stick speed <b>{prefs.stickSpeed.toFixed(1)}×</b>
              <input
                aria-label="Stick speed"
                type="range"
                min="0.5"
                max="5"
                step="0.1"
                bind:value={prefs.stickSpeed}
              />
            </label>
          {/if}
          <details bind:open={showController}>
            <summary>Controller and calibration</summary>
            <div class="stick-details">
              <p>{inputStatus || "Scanning for controllers…"}</p>
              <label>
                Controller
                <select
                  disabled={playing}
                  value={prefs.device}
                  onchange={(e) => {
                    prefs.device = e.currentTarget.value;
                    prefs.axes = "auto";
                  }}
                >
                  <option value="">Automatic</option>
                  {#if prefs.device && !selected}<option value={prefs.device}>
                      Saved controller offline
                    </option>{/if}
                  {#each devices as device}<option value={device.key}>
                      {device.label}
                    </option>{/each}
                </select>
              </label>
              {#if selected}
                <p>
                  {selected.label} · {selected.standard
                    ? "Standard"
                    : "Unmapped"}
                </p>
                <p>
                  Buttons · {selected.pressed.join(" + ") || "None pressed"}
                </p>
                <label>
                  Mouse axes
                  <select bind:value={prefs.axes}>
                    <option value="auto">
                      Automatic · standard left stick
                    </option>
                    {#each [0, 2, 4, 6] as i}
                      {#if selected.axes.length > i + 1}<option
                          value={String(i)}
                        >
                          X {i} · Y {i + 1}
                        </option>{/if}
                    {/each}
                  </select>
                </label>
                <div class="readings">
                  {#each ["X", "Y"] as label, i}
                    {@const v = selected.axes[axisOffset + i]}
                    <span>
                      {label}
                      {Number.isFinite(v) ? v.toFixed(2) : "—"}
                    </span>
                  {/each}
                </div>
                {#if !selected.standard && prefs.axes === "auto"}
                  <p>
                    Stick movement is paused. Use Steam’s Gamepad layout or
                    choose the axes that center near zero.
                  </p>
                {:else}
                  <p>
                    Release the stick as you close Settings to center it. If one
                    value stays at −1 or +1, change axes or turn off Joystick
                    mouse.
                  </p>
                {/if}
              {:else}
                <p>
                  {devices.length
                    ? "Choose a controller above."
                    : "Press a gamepad button while Companion Deck is focused. The trackpad works independently."}
                </p>
              {/if}
              <label>
                Dead zone <b>{Math.round(prefs.deadZone * 100)}%</b>
                <input
                  aria-label="Dead zone"
                  type="range"
                  min="0.08"
                  max="0.4"
                  step="0.01"
                  bind:value={prefs.deadZone}
                />
              </label>
              <label>
                <input type="checkbox" bind:checked={prefs.acceleration} /> Precision
                at low stick speeds
              </label>
            </div>
          </details>
        </section>
        <p>
          Hold Left and slide on the pad to drag. Hold or tap Shift, Ctrl and
          Alt for shortcuts. Hold Backspace or arrows to repeat.
        </p>
        <button
          onclick={() => {
            prefs.scale = 100;
            Object.assign(prefs, defaults);
            prefs.position = "above";
            prefs.pad = true;
          }}
        >
          Reset preferences
        </button>
        {#if native}<button onclick={() => exitDialog.ask()}>
            Quit Companion Deck
          </button>{/if}
      {:else}
        {#if linux}
          <div class="segments">
            {#each ["Client", "Bluetooth"] as item}
              <button
                class:primary={mode === item}
                disabled={((remote || reconnect) && item !== "Client") || (!!bt && item !== "Bluetooth")}
                onclick={() => (mode = item)}
              >{item}</button>
            {/each}
          </div>
        {/if}
        {#if mode === "Bluetooth"}
          <p>
            {bt?.text ||
              "Experimental Linux HID mode. Pair in Bluetooth settings after starting."}
          </p>
          {#if bt?.state === "confirm"}<button
              onclick={() => call("bluetooth", { peer: bt.peer }).catch(notify)}
            >
              Use {bt.peer}
            </button>{/if}
          <button
            class="primary"
            onclick={() =>
              task(async () => {
                if (bt) await disconnect();
                else bt = await call("bluetooth", { peer: "" });
              })}
          >
            {bt ? "Stop" : "Start Bluetooth"}
          </button>
        {:else if remote || reconnect}
          <p>{remote?.name || "Reconnecting…"} · {prefs.address}</p>
          <button onclick={disconnect}>Disconnect</button>
        {:else}
          <button
            disabled={busy}
            onclick={() =>
              task(async () => {
                hosts = await call("discover");
                if (!hosts.length)
                  notify("No hosts found. Enter an address below.");
              })}
          >
            <Search />{busy ? "Working…" : "Find hosts"}
          </button>
          {#each hosts as h}<button onclick={() => (prefs.address = h.address)}>
              {h.name} · {h.address}
            </button>{/each}
          <label>
            Host address<input
              list="recent"
              placeholder="192.168.1.20:7943"
              bind:value={prefs.address}
            />
          </label>
          <datalist id="recent">
            {#each prefs.recent as url}<option value={url}></option>{/each}
          </datalist>
          <label>
            Pairing code<input
              type="password"
              maxlength="24"
              placeholder="6–24 characters"
              bind:value={code}
              onkeydown={(e) => {
                if (e.key === "Enter") connect(!code);
              }}
            />
          </label>
          <label>
            <input type="checkbox" bind:checked={prefs.remember} /> Remember this
            device
          </label>
          <button
            class="primary"
            disabled={busy || !prefs.address}
            onclick={() => connect(!code)}
          >
            {code || !prefs.recent.includes(prefs.address)
              ? "Pair device"
              : "Reconnect"}<ArrowRight />
          </button>
        {/if}
        {#if mode !== "Bluetooth"}<p>
            Use a trusted LAN. Godot-compatible traffic is unencrypted.
          </p>{/if}
      {/if}
    </div>
  </div>
{/if}
{/if}
<dialog bind:this={leaveDialog} aria-label="Return to main menu">
  <div class="dialog">
    <h2>Return to the main menu?</h2>
    <p>{hosting ? "Hosting will stop and connected devices will disconnect." : "Your current connection will end. Saved pairings will be kept."}</p>
    <div class="flex gap-3">
      <button class="flex-1" onclick={() => leaveDialog.close()}>Cancel</button>
      <button class="primary flex-1" onclick={leaveRole}>{hosting ? "Stop host" : "Disconnect"}</button>
    </div>
  </div>
</dialog>
{#if toast}<div class="toast" role="status">{toast}</div>{/if}

<ExitDialog
  bind:this={exitDialog}
  bind:visible={exiting}
  hosting={!!hosting}
  connected={!!online || reconnect || !!bt}
  {notify}
/>

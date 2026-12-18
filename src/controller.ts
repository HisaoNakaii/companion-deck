// Standard Web Gamepad mapping to little-endian XUSB reports.
export type PadInput = Pick<Gamepad, "index" | "id" | "mapping" | "axes"> & {
  buttons: readonly Pick<GamepadButton, "value" | "pressed">[];
  nativeKey?: string;
  instance?: number;
  steam?: boolean;
};
export type NativeSnapshot = {
  message: string;
  pads: {
    instance: number;
    name: string;
    axes: number[];
    buttons: number[];
    steam: boolean;
  }[];
};
let nativePads: PadInput[] = [];
let received = -Infinity,
  status = "",
  webStatus = "";
export function receive(snapshot: NativeSnapshot) {
  received = performance.now();
  status = snapshot.message;
  const seen = new Map<string, number>();
  nativePads = snapshot.pads.map((p, index) => {
    const ordinal = seen.get(p.name) ?? 0;
    seen.set(p.name, ordinal + 1);
    return {
      index,
      id: p.name,
      instance: p.instance,
      steam: p.steam,
      nativeKey: JSON.stringify(["SDL", p.name, ordinal]),
      mapping: "standard",
      axes: p.axes,
      buttons: p.buttons.map((value) => ({ value, pressed: value >= 0.5 })),
    };
  });
}
function fresh() {
  return performance.now() - received < 1500;
}
export function diagnostic() {
  if (fresh() && nativePads.length) return status;
  return [
    fresh() ? status : status ? "Native input stopped responding." : "",
    webStatus,
  ]
    .filter(Boolean)
    .join(" ");
}
export function encode(p: PadInput) {
  const bytes = new Uint8Array(12),
    v = new DataView(bytes.buffer);
  const bits = [
    4096, 8192, 16384, 32768, 256, 512, 0, 0, 32, 16, 64, 128, 1, 2, 4, 8,
  ];
  v.setUint16(
    0,
    bits.reduce((b, m, i) => b | (p.buttons[i]?.pressed ? m : 0), 0),
    true,
  );
  for (let i = 0; i < 2; i++)
    bytes[2 + i] = Math.round((p.buttons[6 + i]?.value || 0) * 255);
  for (let i = 0; i < 4; i++) {
    let f = (p.axes[i] || 0) * (i % 2 ? -1 : 1);
    v.setInt16(4 + 2 * i, Math.round(f * (f < 0 ? 32768 : 32767)), true);
  }
  return Array.from(bytes);
}
export type MouseSettings = {
  joystick: boolean;
  device: string;
  axes: string;
  stickSpeed: number;
  deadZone: number;
  acceleration: boolean;
};
export type Device = {
  key: string;
  label: string;
  standard: boolean;
  axes: number[];
  steam?: boolean;
  pressed: string[];
};
export function gamepads(): PadInput[] {
  if (fresh() && nativePads.length) return nativePads;
  try {
    if (!navigator.getGamepads) {
      webStatus = "Web gamepad support unavailable.";
      return [];
    }
    const web = Array.from(navigator.getGamepads()).filter(
      (p): p is Gamepad => !!p && p.connected !== false,
    );
    webStatus = web.length
      ? "Web gamepad input active."
      : "No Web gamepad detected.";
    return web;
  } catch {
    webStatus = "Web gamepad access failed.";
    return [];
  }
}
export function keyOf(p: PadInput) {
  if (p.nativeKey) return p.nativeKey;
  return p.index + "|" + p.id;
}
function session(p: PadInput) {
  return JSON.stringify([keyOf(p), p.instance]);
}
export function choose(pads: PadInput[], key: string) {
  if (key) return pads.find((p) => keyOf(p) === key);
  const steam = pads.filter((p) => p.steam);
  if (steam.length === 1) return steam[0];
  const standard = pads.filter((p) => p.mapping === "standard");
  return standard.length === 1
    ? standard[0]
    : pads.length === 1
      ? pads[0]
      : undefined;
}

// Require a stable, near-zero rest position before accepting motion. A trigger
// at -1 must never be learned as a valid centre, even on a manual mapping.
export class StickMouse {
  private key = "";
  private start = -1;
  private center = [0, 0];
  private armed = false;
  private carry = [0, 0];
  reset() {
    this.start = -1;
    this.armed = false;
    this.carry = [0, 0];
    this.center = [0, 0];
  }
  sample(
    p: PadInput,
    settings: MouseSettings,
    now: number,
    dt: number,
  ): [number, number] {
    const key = JSON.stringify([
      session(p),
      p.mapping,
      settings.axes,
      settings.deadZone,
    ]);
    if (key !== this.key || dt > 100) {
      this.reset();
      this.key = key;
    }
    const manual = settings.axes !== "auto";
    const offset = manual ? Number(settings.axes) : 0;
    const values = [p.axes[offset], p.axes[offset + 1]];
    if (
      (!manual && p.mapping !== "standard") ||
      ![0, 2, 4, 6].includes(offset) ||
      values.some((v) => !Number.isFinite(v) || Math.abs(v) > 1.001)
    ) {
      this.reset();
      return [0, 0];
    }
    if (!this.armed) {
      if (values.some((v) => Math.abs(v) > Math.min(0.16, settings.deadZone))) {
        this.reset();
        return [0, 0];
      }
      if (
        this.start < 0 ||
        values.some((v, i) => Math.abs(v - this.center[i]) > 0.04)
      ) {
        this.start = now;
        this.center = values;
        return [0, 0];
      }
      this.armed = now - this.start >= 180;
      return [0, 0];
    }
    // Filter each axis before combining them. Horizontal movement cannot
    // pull a small Y offset across the dead zone.
    let [x, y] = values.map((v, i) => {
      const delta = v - this.center[i];
      const amount = Math.max(0, Math.abs(delta) - settings.deadZone);
      if (!amount) {
        this.carry[i] = 0;
        return 0;
      }
      return (
        Math.sign(delta) *
        Math.min(
          1,
          amount / (1 - Math.sign(delta) * this.center[i] - settings.deadZone),
        )
      );
    });
    const r = Math.hypot(x, y);
    if (!r) return [0, 0];
    const scale =
      (1.6 *
        settings.stickSpeed *
        Math.min(32, dt) *
        Math.pow(Math.min(1, r), settings.acceleration ? 1.35 : 1)) /
      r;
    this.carry[0] += x * scale;
    this.carry[1] += y * scale;
    const dx = Math.trunc(this.carry[0]),
      dy = Math.trunc(this.carry[1]);
    this.carry[0] -= dx;
    this.carry[1] -= dy;
    return [dx, dy];
  }
}

export function controller(
  online: () => boolean,
  playing: () => boolean,
  settings: () => MouseSettings,
  blocked: () => boolean,
  devices: (devices: Device[]) => void,
  move: (x: number, y: number) => void,
  panelOpen: () => boolean,
  send: (v: number[]) => Promise<any>,
  fail: (e: any) => void,
) {
  const stick = new StickMouse();
  let last = performance.now(),
    previewAt = 0,
    prev = "",
    sent = 0,
    active = "",
    pending = false;
  // Serialize touch edges separately from the latest analog sample. A cold
  // virtual controller may take longer to connect than a tap lasts.
  const edges: number[] = [];
  let mask = 0,
    releaseAt = 0,
    touchSession = false;
  function setButtons(next: number) {
    if (next === (edges.at(-1) ?? mask)) return;
    if (edges.length >= 16) {
      resetButtons();
      return;
    }
    edges.push(next);
  }
  function resetButtons() {
    mask = 0;
    releaseAt = 0;
    edges.length = 0;
    touchSession = false;
  }
  function tick() {
    const now = performance.now(),
      dt = now - last;
    last = now;
    const pads = gamepads(),
      opts = settings(),
      p = choose(pads, opts.device);
    if (now >= previewAt) {
      previewAt = now + 125;
      devices(
        pads.map((d) => ({
          key: keyOf(d),
          label: d.index + 1 + " · " + d.id,
          standard: d.mapping === "standard",
          axes: Array.from(d.axes),
          steam: d.steam,
          pressed: [
            "A",
            "B",
            "X",
            "Y",
            "LB",
            "RB",
            "LT",
            "RT",
            "Back",
            "Start",
            "L3",
            "R3",
            "↑",
            "↓",
            "←",
            "→",
            "Guide",
          ].filter((_, i) => d.buttons[i]?.pressed),
        })),
      );
    }
    const focused = document.hasFocus() && !document.hidden;
    if (playing() && (!p || (active && session(p) !== active))) {
      resetButtons();
      fail("Controller disconnected or changed");
    }
    const forwarding = playing() && online() && !!p;
    if (!online() || !focused || !panelOpen()) resetButtons();
    if (
      forwarding ||
      !p ||
      !online() ||
      !opts.joystick ||
      blocked() ||
      !focused
    ) {
      stick.reset();
    } else {
      const [dx, dy] = stick.sample(p, opts, now, dt);
      if (dx || dy) move(dx, dy);
    }
    if (pending) return;
    if (active && !forwarding && !mask && !edges.length) touchSession = false;
    // A second finger can press immediately. Only defer releasing a
    // newly sent button until the host has had a chance to sample it.
    if (edges.length && (now >= releaseAt || !(mask & ~edges[0]))) {
      mask = edges.shift()!;
      releaseAt = 0;
      touchSession = true;
    }
    const sending = forwarding || touchSession;
    if (!sending && !prev) return;
    // Close the stream on leaving System in mouse mode. A zero-length
    // report causes the host to release and detach the virtual pad.
    const data = !sending
      ? []
      : forwarding && focused && p
        ? encode(p)
        : Array(12).fill(0);
    if (sending) {
      data[0] |= mask & 255;
      data[1] |= mask >>> 8;
    }
    active = forwarding && p ? session(p) : "";
    const key = String(data);
    if (key === prev && now - sent < 200) return;
    const pressed = mask;
    pending = true;
    prev = key;
    send(data)
      .then(() => {
        sent = performance.now();
        if (pressed && pressed === mask && !releaseAt) releaseAt = sent + 65;
      })
      .catch((e) => {
        resetButtons();
        active = "";
        prev = "";
        fail(e);
      })
      .finally(() => {
        pending = false;
      });
  }
  const id = setInterval(tick, 8);
  function blur() {
    stick.reset();
    resetButtons();
    tick();
  }
  window.addEventListener("blur", blur);
  return {
    setButtons,
    stop() {
      window.removeEventListener("blur", blur);
      clearInterval(id);
    },
  };
}

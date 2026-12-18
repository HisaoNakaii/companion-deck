type Control = "volume" | "brightness";

// Keep one request in flight and one replaceable target per control.
export function createSlider(
  type: Control,
  display: (value: number) => void,
  send: (type: Control, value: number) => Promise<number | undefined>,
  report: (message: string) => void,
) {
  let generation = 0, revision = 0, confirmed = 0;
  let pointer: number | undefined;
  let queued: number | undefined;
  let sending = false, nextSend = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function flush() {
    clearTimeout(timer);
    if (sending || queued === undefined) return;
    const value = queued, session = generation;
    queued = undefined;
    sending = true;
    nextSend = Date.now() + 80;
    try {
      const actual = await send(type, value);
      if (session !== generation) return;
      confirmed = actual ?? value;
    } catch (error) {
      if (session !== generation) return;
      if (queued === undefined) report(`Could not set ${type}: ${error}`);
    } finally {
      if (session === generation) {
        sending = false;
        revision++;
        if (queued !== undefined) schedule();
        else if (pointer === undefined) display(confirmed);
      }
    }
  }

  function schedule() {
    if (sending) return;
    clearTimeout(timer);
    const delay = nextSend - Date.now();
    if (pointer === undefined || delay <= 0) void flush();
    else timer = setTimeout(flush, delay);
  }

  return {
    snapshot: () => revision,
    sync(value: number, snapshot: number) {
      if (snapshot !== revision || pointer !== undefined || sending || queued !== undefined) return;
      confirmed = value;
      display(value);
    },
    begin(id: number) {
      pointer = id;
      revision++;
    },
    set(value: number) {
      revision++;
      display(value);
      queued = value;
      schedule();
    },
    end(id?: number) {
      if (pointer === undefined || (id !== undefined && id !== pointer)) return;
      pointer = undefined;
      if (queued !== undefined) void flush();
      else if (!sending) display(confirmed);
    },
    reset() {
      generation++;
      revision++;
      clearTimeout(timer);
      pointer = queued = undefined;
      sending = false;
      nextSend = confirmed = 0;
    },
  };
}

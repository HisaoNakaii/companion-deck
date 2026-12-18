<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { isTauri, invoke } from "@tauri-apps/api/core";
  import { Power } from "@lucide/svelte";
  let {
    hosting,
    connected,
    notify,
    visible = $bindable(false),
  }: {
    hosting: boolean;
    connected: boolean;
    notify: (message: unknown) => void;
    visible: boolean;
  } = $props();
  let dialog: HTMLDialogElement;
  let closing = $state(false);
  export function ask() {
    if (dialog.open || closing) return;
    visible = true;
    dialog.showModal();
  }
  function cancel() {
    if (!closing) dialog.close();
  }
  async function quit() {
    if (closing) return;
    closing = true;
    try {
      await invoke("prepare_exit");
      await getCurrentWindow().destroy();
    } catch (error) {
      closing = false;
      cancel();
      notify(error);
    }
  }
  onMount(() => {
    if (!isTauri()) return;
    const listener = getCurrentWindow().onCloseRequested((event) => {
      event.preventDefault();
      ask();
    });
    listener.catch(notify);
    return () => {
      void listener.then((stop) => stop()).catch(() => {});
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="exit-title"
  aria-describedby="exit-message"
  onclose={() => (visible = false)}
  oncancel={(e) => {
    e.preventDefault();
    cancel();
  }}
  onkeydown={(e) => {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      cancel();
    }
  }}
>
  <div class="dialog">
    <h2 id="exit-title"><Power color="var(--accent)" />Quit Companion Deck?</h2>
    <p id="exit-message">
      {hosting
        ? "Hosting will stop and connected devices will disconnect."
        : connected
          ? "This will end your current connection."
          : "Your layout and preferences are saved."}
    </p>
    <div class="flex justify-end gap-3">
      <button disabled={closing} onclick={cancel}>Cancel</button>
      <button class="primary" disabled={closing} onclick={quit}>
        {closing ? "Closing…" : "Quit"}
      </button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    background: transparent;
    color: inherit;
    border: none;
    padding: 0;
    margin: auto;
    overflow: visible;
  }
  dialog::backdrop {
    background: #040811cb;
    backdrop-filter: blur(7px);
  }
  button {
    min-width: 7rem;
  }
</style>

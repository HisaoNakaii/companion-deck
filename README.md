# Companion Deck · Tauri 0.5.0 Alpha 3

Turn your Steam Deck, Lenovo Legion Go, or ASUS ROG Ally X into a **3-in-1 couch gaming companion**. Use it as a wireless keyboard and mouse, a customizable macro pad, or a game controller for your PC.

Launch a game from a Deck, type in chat, adjust the volume, and switch back to your sticks and buttons without leaving the couch. Companion Deck runs on Windows and SteamOS/Linux.

[Installation](#installation) · [Host setup](#launch-as-a-host) · [Client setup](#launch-as-a-client) · [Troubleshooting](#troubleshooting) · [Feedback](#feedback)

## Features

- **Touch keyboard and trackpad** — Tap to click, scroll with two fingers, or hold the left mouse button while dragging with another finger. Place the trackpad above, below, or to the right of the keyboard. Hide it for larger keys.
- **Custom Decks** — Create pages for your games and apps. Record a shortcut, combine up to 12 shortcuts into a macro, or launch an app using an alias configured on the host. To rearrange tiles, select **Edit**, tap a tile, choose **Move**, then tap its destination.
- **Mouse and Controller modes** — Move the cursor with the left stick or forward sticks, triggers, and buttons to a virtual gamepad. On a Windows host, games see an Xbox 360 controller through XInput.
- **On-screen gamepad buttons** — Use **Select**, **Xbox Home**, and **Start** in Controller mode without relying on handheld buttons reserved for system menus.
- **System controls** — Adjust volume, mute audio, control playback, and change brightness on supported Windows displays, such as built-in laptop screens.
- **Clipboard shortcuts** — Copy, cut, and paste in the focused app on the host. The clipboard stays on the host.
- **Personalization** — Choose the default Steam theme or Xbox 360 NXE. Adjust key label size, trackpad speed, scroll speed, stick speed, dead zone, and acceleration.
- **Connections** — Discover hosts on your local network, pair with a code, and optionally remember trusted devices. Linux also has experimental Bluetooth keyboard and mouse support with BlueZ.

## Installation

Install Companion Deck on **both devices**. The **Host** is the computer running your game. The **Client** is the handheld you use to control it. The same app lets you choose either role at launch.

Check [GitHub Releases](https://github.com/HisaoNakaii/companion-deck/releases) for packaged builds. If no builds are listed, [run from source](#run-from-source). GitHub’s **Code → Download ZIP** contains source files, not a ready-to-run app.

### Windows x64

1. Extract the entire Windows ZIP into a folder you plan to keep. Close any older copy before updating.
2. Keep `WebView2Loader.dll` and the `platform` folder beside `CompanionDeck.exe`. The app needs Windows PowerShell and the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
3. Run `CompanionDeck.exe` and choose **Host** or **Client**. The portable alpha build is unsigned.

**Optional for Windows hosts** — Controller mode requires [ViGEmBus 1.22.0](https://github.com/nefarius/ViGEmBus/releases/tag/v1.22.0). The driver project is archived. You can use the keyboard, trackpad, and Decks without installing it.

### SteamOS and Linux x86-64

**Flatpak is the preferred option for SteamOS.**

1. Switch to Desktop Mode and save the Companion Deck `.flatpak` file in Downloads.
2. Open the file in Discover and select **Install**. Alternatively, use Konsole. Replace the example filename with the one you downloaded.

   ```sh
   cd ~/Downloads
   flatpak install --user ./CompanionDeck-Main-Menu-SteamOS-x64.flatpak
   flatpak run app.legiontouch.remote
   ```

3. For Gaming Mode, add Companion Deck to Steam as a non-Steam game, return to Gaming Mode, and select the **Gamepad** layout in Steam Input. The Flatpak needs Flatpak 1.15.6 or newer for controller input access.

**Other Linux desktops** — If you have the Linux `.tar.gz` archive, extract it and open a terminal in the folder containing the executable. Keep `platform/linux` beside it and run `./CompanionDeck` as your normal user. If the executable permission was lost, run `chmod +x CompanionDeck` first.

The standalone build needs glibc 2.34+, GTK 3, WebKitGTK 4.1, JavaScriptCoreGTK 4.1, and libsoup 3. Run `ldd ./CompanionDeck` to check for missing libraries.

## Launch as a Host

On the computer running the game, connect to a trusted private network.

> [!WARNING]
> Pairing codes, credentials, and commands travel over the local network **without encryption**. Paired devices can control your logged-in desktop. Keep the code private, avoid public networks, and stop hosting when you’re done.

1. Open Companion Deck and choose **Host**. You’ll see the host connection screen without the client controls.
2. Set a **Computer name**, check the **LAN port** (default `7943`), and keep the generated **Pairing code** or set your own.
3. On Windows, leave **Set up Windows Firewall automatically** checked. If using Windows Mobile Hotspot, turn it on before starting the host.
4. Select **Start host**. Approve the Windows PowerShell prompt if Companion Deck needs to create or update its rules.
5. Leave the app running. Keep the displayed address, port, and pairing code handy for the client.

To launch apps from a Deck, expand **Application aliases** before starting the host. On Windows, entries map a short name to an absolute executable path. The built-in aliases include `calculator` and `notepad`.

**Linux host limitations** — Keyboard and mouse control require an X11 session and `xdotool`. Volume uses `wpctl`. Virtual gamepad hosting requires Python 3 and write access to `/dev/uinput`. LAN brightness, playback controls, and app targeting are unavailable on Linux hosts. SteamOS handhelds can still use Client mode on Wayland.

## Launch as a Client

1. Connect your handheld to the same trusted network as the host.
2. Open Companion Deck and select **Client**. If you have a saved connection, the app tries to reconnect automatically.
3. For a new connection, select **Connect → Find hosts**, then choose your computer. You can also enter the address and port shown on the host, for example `192.168.1.20:7943`.
4. Enter the host’s pairing code. Leave **Remember this device** checked only on a device you trust.
5. Select **Pair device**. Open a text editor on the host and try typing a few words from the handheld.

Use **Mouse** for desktop navigation. To play with the handheld’s controls, select **Controller**. Switch back to **Mouse** to release the virtual gamepad. After a disconnect, select **Controller** again to resume forwarding.

To switch roles, select the Companion Deck logo or **Settings → Main menu** on the client, or **Main menu** on the host. Confirming ends the active session and keeps saved pairings.

## Troubleshooting

| Problem | What to try |
| --- | --- |
| Find hosts returns nothing | Confirm the host is running. Try its displayed IPv4 address and port. Discovery uses UDP `7942`, while connections use the selected TCP port. |
| No route to host | Check that both devices are on the main network and can reach each other. Guest Wi-Fi or wireless client isolation can block direct connections even when both devices have internet access. |
| Connection times out on Windows | Restart hosting with automatic firewall setup enabled. If you enabled Mobile Hotspot after launching the host, restart hosting and use the hotspot address. Existing firewall blocks and administrator policies can still prevent access. |
| Only Automatic appears under controllers | Open **Settings → Controller and calibration** and move the sticks. On SteamOS, check the Steam Input layout and make sure the handheld is sending gamepad input. |
| The game doesn’t see a controller | Select **Controller** after pairing. On a Windows host, check for a virtual Xbox 360 controller in `joy.cpl`. |
| The cursor drifts | Release the stick to center it. Check the live X/Y readings, axis selection, and dead zone in **Controller and calibration**. |
| Brightness is unavailable | The host display must expose Windows brightness control. Many external monitors don’t. |

### Pairings and cleanup

- Stop hosting and select **Forget paired devices** to revoke saved access. Temporary sessions end when hosting stops or after 24 hours.
- Before deleting a portable Windows copy, stop hosting and select **Remove firewall rules**. This removes only the rules managed by Companion Deck.
- Decks and interface preferences use local WebView storage. The app data folder for `app.legiontouch.remote` contains `devices.json`, which stores pairing and connection information without encryption. **Never share this file.**

## Run from source

Install Node.js 22.12 or newer, npm, stable Rust, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system. Clone the repository and start the development build.

```sh
git clone https://github.com/HisaoNakaii/companion-deck.git
cd companion-deck
npm ci --legacy-peer-deps
npm run check
npm run tauri dev
```

For a production build, run `npm run tauri build`. To run the Rust tests, run `npm run build` followed by `cargo test --manifest-path src-tauri/Cargo.toml`. The browser regression scripts in `tests/` use Playwright Core and Microsoft Edge.

The Linux client includes SDL3 for gamepad detection. The bundled x86-64 library was built from Debian’s `libsdl3_3.2.10+ds.orig.tar.xz` with Linux joystick and virtual joystick support. See the [SDL3 license](licenses/SDL3.txt). On Linux x86-64, run `cargo test --test linux_pads` from `src-tauri` to test a virtual controller.

## Feedback

What would make Companion Deck easier to use from the couch? If you ran into a bug, found an awkward control, or have an idea for a feature, please [open a GitHub issue](https://github.com/HisaoNakaii/companion-deck/issues/new).

A useful bug report includes these details.

- Your handheld model, client and host operating systems, and Companion Deck version
- How you connected, such as home Wi-Fi or a Windows hotspot
- What you did, what you expected, and what happened instead
- Any error message or screenshot that helps explain the problem

Please hide pairing codes, network addresses, and personal information before posting. For feature requests, tell us which game or task you were trying to use and what got in your way.

## AI disclaimer

Companion Deck was developed with assistance from OpenAI Codex for code, interface design, testing, and documentation. This is an alpha release. Automated tests and simulations don’t cover every handheld, driver, or network setup. Reports from real devices help identify issues we missed.

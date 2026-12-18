# Companion Deck · Tauri 0.5.0 Alpha 3

This is a separate Tauri 2 implementation of the Godot 0.3.0 Alpha control surface. It uses Svelte 5, TypeScript, Tailwind 4 and Rust. The platform folder contains the original Windows and Linux helpers used by this port.

## Main menu

Choose Client to use the keyboard, trackpad, controller and saved connections. Choose Host to set up this computer for remote control. Select Start host when ready. Return using Main menu on the host screen, the Companion Deck logo in Client, or Settings → Main menu. Returning from an active session requires confirmation and keeps paired devices.

## Hosting on Windows

Extract the Windows archive to a stable location. Choose Host on the main menu and select Start host. Leave automatic Windows Firewall setup enabled. Approve the Windows PowerShell prompt when rules are needed. The host itself runs normally. Updates at the same location can reuse the rules. Moving the executable or changing the LAN port may require approval again.

The app requests inbound access only for its executable on the selected TCP port and UDP 7942 for discovery. Private networks use the local subnet. For Windows Mobile Hotspot, turn it on before starting the host. The extra rules target the detected sharing adapter and its IPv4 subnet. Restart hosting after enabling a hotspot. Ordinary public Wi-Fi is excluded from automatic setup. Use existing rules by clearing the checkbox if your network is managed.

Stop hosting and select Remove firewall rules before deleting a portable copy. This removes only Companion Deck’s managed rules. Existing Windows rules and administrator policies are preserved. Network isolation on a router can still prevent devices from reaching each other. Use a trusted network and keep the pairing code private.

## Themes

Open Settings → Theme and choose Steam (default) or Xbox 360 NXE. The controller logo appears in white on Steam and green on Xbox, including during startup. The preview takes effect immediately and the selection is remembered on this device. Reset preferences returns to Steam. Companion Deck keeps the previous application identifier and discovery protocol for existing installations.

## System quick actions

Below Playback, Copy, Cut and Paste send Ctrl+C, Ctrl+X and Ctrl+V to the focused application on the host. The clipboard stays on the host. The original keyboard Paste key remains available.

Select (View), Home (Xbox Guide) and Start (Menu) are enabled only in Controller mode. Switch to Mouse mode to release all controller buttons and detach the virtual controller. Clipboard actions remain available in both modes. Windows needs ViGEmBus. The host decides what the Guide button opens.

## SteamOS controller discovery

Install the updated Flatpak on the handheld. The 0.4.1 Windows host remains compatible. In Gaming Mode use the Steam Input Gamepad layout. In Desktop Mode make sure the controller is providing gamepad input. Open Settings → Controller and calibration even before pairing. Look for SDL3, a controller name, changing X/Y readings and button names. If a previous controller selection shows offline, choose Automatic or the listed device.

The Linux client polls SDL3 and falls back to Web gamepads when no native gamepad is available. The Flatpak requests input access, which needs Flatpak 1.15.6 or newer. A missing input directory, a scan with no recognized gamepad and an unavailable SDL library are reported separately. A gamepad must be exposed by the operating system for detection to work. When several are visible, a single recognized Steam virtual pad has priority. Otherwise choose one explicitly.

Select Mouse for cursor control. Keep Joystick mouse enabled and briefly release the stick to center it. Select Controller to forward gamepad input to a paired host. A disconnect stops forwarding. Select Controller again after reconnecting.

The bundled x86-64 Linux libSDL3.so.0 is built from Debian libsdl3_3.2.10+ds.orig.tar.xz with Linux joystick and virtual joystick support, with libudev, HIDAPI joystick, video and audio disabled. Keep it under platform/linux beside the other Linux helpers. The SDL license is in licenses/SDL3.txt. Run cargo test --test linux_pads from src-tauri on Linux x86-64 to exercise a virtual gamepad.

## Pointer update

If updating Windows, quit the old host and extract the entire archive before starting CompanionDeck.exe. Keep existing pairings. Windows now sends relative motion directly through SendInput.

Trackpad, scrolling and stick speed have separate settings. The old shared speed is replaced with defaults of 3.5×, 1.2× and 2× respectively. For touch only, clear Joystick mouse. For stick control, release the stick briefly when returning to Mouse mode or after a gesture. Automatic detection needs a standard mapping. If the axis display in Settings shows a permanent extreme, select your controller and a pair of axes that rest near zero and respond independently to horizontal and vertical movement.

A new remembered pairing must complete its first status check within two minutes before the host stores it. If the helper cannot start, the client receives an explanation. Already saved credentials are preserved.

## Layout and closing

Open Settings and choose Above, Right or Below under Trackpad position. Above is the default. The choice persists when the pad is hidden or the app restarts. Reset preferences restores Above. The keyboard still works with the pad hidden. The same gesture and input modules serve all layouts.

Use the title bar close button, Alt+F4 or Settings → Quit Companion Deck. Cancel or Escape returns to the app. Quit ends active connections, stops hosting and preserves remembered device preferences.

## Linux x86-64

Extract the entire tar.gz archive and run ./CompanionDeck from its directory. The archive sets the executable bit. Keep platform/linux alongside the binary. If a transfer strips permissions, use chmod +x CompanionDeck. Run as your normal desktop user.

This is a dynamically linked GNU/Linux executable built against Debian 12 libraries. It needs glibc 2.34 or newer, GTK 3, WebKitGTK 4.1, JavaScriptCoreGTK 4.1, libsoup 3 and their dependencies. On SteamOS, try Desktop Mode first. Use ldd ./CompanionDeck to check for missing libraries. A stock installation may lack WebKitGTK 4.1.

The launch requirements are separate from host input support. X11 and xdotool provide keyboard and mouse injection. On Wayland use Client mode or select an X11 session to host these actions. Volume uses wpctl. Linux controller hosting uses Python 3 and writable uinput. Bluetooth uses BlueZ and the included Python wheel. The Linux client includes native SDL3 gamepad support.

## Run on Windows

Extract the complete Windows ZIP. Keep WebView2Loader.dll and the platform directory beside CompanionDeck.exe. On SteamOS, install the Flatpak instead. Windows needs WebView2 and Windows PowerShell. The portable build is unsigned.

1. On the PC, open **Connect → Host**, choose a name and code, then **Start host**. Leave the application running. Close the panel to see the status bar. Reopen it to stop hosting.
2. On the handheld, use **Connect → Client → Find hosts** or enter the IPv4 address and port. Enter the code and pair. For a remembered address, leave the code blank to reconnect.
3. Tap the trackpad to click. Hold Left with one finger while sliding another on the pad to drag. Slide two fingers to scroll. Use the Trackpad switch to enlarge the keyboard. Tap a modifier once or hold it. Backspace, space and the arrows repeat. Offline typing appears only in the footer.
4. In Decks, create a page and tap an empty slot. To move a button on a touchscreen, choose Edit, tap the tile, choose Move and tap a destination. Macros accept up to 12 comma-separated shortcuts. App targets use aliases configured on the host. Windows includes Notepad, Text Editor and Calculator.
5. Mouse mode uses the left stick. Windows controller hosting requires ViGEmBus and the bundled ViGEmClient library. Linux controller hosting requires Python 3 and writable uinput.

## Network and data

Use on a trusted private network only. Discovery uses UDP 7942. HTTP actions, LTP and LTG share TCP 7943 by default. Traffic including pairing credentials is plaintext for compatibility. Hosting permits paired clients to operate the logged-in desktop. Stop hosting before leaving the network. Stop and forget devices to revoke saved access. Temporary sessions last up to 24 hours or until hosting stops.

The Tauri app has separate preferences and does not import Godot settings. Decks and UI preferences use WebView local storage. The app data directory for app.legiontouch.remote contains devices.json with the pairing code, aliases, host-side token hashes and remembered client credentials. The file is not encrypted. Leave Remember unchecked on shared devices. Do not share this file.

## Build

Use Node 22.12+ with npm, Rust stable and the native Tauri 2 build prerequisites for your OS. Run from the tauri folder.

    npm ci
    npm run check
    npm run tauri dev
    npm run tauri build

For a portable build use npm run tauri build -- --no-bundle and distribute platform plus the required WebView loader with the executable. Run npm run build before cargo test --manifest-path src-tauri/Cargo.toml. Tests use local loopback and state reads, without injecting input.

Linux keyboard and pointer require X11 with xdotool. Audio uses wpctl. Linux LAN brightness, app targeting and media are unsupported. The experimental Bluetooth option runs the included BlueZ helper. No radio toggles. The Windows build was launch-tested. The Linux x64 build was cross-compiled and its dynamic symbols checked against Debian libraries. It was not launched on a Linux desktop. Godot interoperability, real remote input, virtual gamepad drivers, SteamOS and Bluetooth need device testing.

Frontend regression scripts in tests use playwright-core and installed Microsoft Edge. Run after npm run build with playwright-core available. The gesture test uses simulated touch and a mock native connection.

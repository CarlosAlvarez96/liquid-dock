<div align="center">

# Liquid Dock

**A glass dock for Windows 11 with your apps, your music, your messages and your Claude Code.**

**English** · [Español](README.es.md)

![Beta](https://img.shields.io/badge/status-beta-F5A623)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![Rust](https://img.shields.io/badge/Rust-native-B7410E)
![MIT License](https://img.shields.io/badge/license-MIT-3DA639)
![1.7 MB](https://img.shields.io/badge/size-1.7_MB-8A2BE2)

![Icons growing on hover and YouTube being dragged to a new position](docs/demo.gif)

**[⬇ Download for Windows 11](https://github.com/CarlosAlvarez96/liquid-dock/releases/latest/download/Instalar-Liquid-Dock.exe)**

</div>

Liquid Dock replaces the taskbar with a translucent dock that is only as wide as its contents.
It is written in Rust on top of the Windows graphics APIs: no Electron, no WebView, no telemetry.
On the machine it is developed on, it uses about 100 MB of RAM and around 1% of one core.

## Highlights

<table>
<tr>
<td width="50%"><img src="docs/themes.gif" alt="Switching between the six glass themes from the preferences panel"></td>
<td width="50%"><img src="docs/controls.gif" alt="Changing the volume, opening the per-app mixer and connecting a Bluetooth speaker"></td>
</tr>
<tr>
<td valign="top"><b>Make it yours.</b> Six themes and three opacity levels, applied instantly to the dock and every panel.</td>
<td valign="top"><b>Everything within reach.</b> Volume, sound output, a mixer for each app, and your headphones one click away.</td>
</tr>
</table>

### Real glass, six ways

Whatever is behind the dock shows through, blurred live. From top to bottom: Original, Light, Ocean, Aurora, Sunset and Forest.

![The six themes over a colorful background](docs/themes.png)

### Panels that match

Claude Code usage, nearby Wi-Fi networks and preferences, all in the same glass.

![Claude Code usage, Wi-Fi and preferences panels](docs/panels.png)

### Your Claude sessions, one click away

With no session open, only the mascot is left. Click it to resume a saved one in a new terminal tab, or pin the ones you care about.

<img src="docs/sessions.png" width="640" alt="Panel with the saved Claude Code sessions, one of them pinned">

<sub>Recorded in demo mode: the session, song, messages, networks and devices are made up.</sub>

## Features

**Looks**

| | |
|---|---|
| 🪟 **Real glass** | Live blur of whatever is behind it, with highlights and an edge. |
| 🎨 **Themes** | Six glass colors, one of them light, and three opacity levels. |
| 🌍 **Six languages** | English, Spanish, Brazilian Portuguese, French, German and Italian. Change it whenever you want from the gear. |
| 🔍 **Hover zoom** | Icons grow under the cursor without moving the one you are pointing at. |
| ⚖️ **Even icons** | Every app icon is adjusted to carry the same visual weight. |

**Widgets**

| | |
|---|---|
| 👾 **Claude Code** | Your open session and its status, a panel with the saved ones, tokens for today and the last 7 days, and plan limits. |
| 🎵 **Spotify** | An icon that expands into cover art, progress and controls while music is playing. |
| 💬 **WhatsApp** | A carousel of pending messages. The text only shows on hover. |
| 🎮 **Steam** | Your last three games, one click away. |
| 🗑️ **Recycle bin** | Optional: see at a glance if it is empty, open it, empty it or drop files on it. Turn it on in the gear. |

**Control center**

| | |
|---|---|
| 🔊 **Sound** | Master volume, sound output and a mixer for each app. |
| 🎧 **Bluetooth** | Connect or disconnect headphones and speakers in one click. |
| 📶 **Wi-Fi** | Nearby networks and one-click access to the ones you have saved. |
| 🔋 **And the rest** | Tray icons, battery, calendar and notifications. |

**Behavior**

| | |
|---|---|
| 📐 **Always fits** | When space runs out it folds the widgets, then shrinks slightly, then moves the least used apps to a **+N** menu. |
| 🕹️ **Stays out of games** | Disappears whenever an app goes full screen. |
| 🪶 **Lightweight** | A single 1.7 MB program. No Electron, no WebView, no telemetry. |

## Installation

### [⬇ Download Liquid Dock](https://github.com/CarlosAlvarez96/liquid-dock/releases/latest/download/Instalar-Liquid-Dock.exe)

1. Open the downloaded file, `Instalar-Liquid-Dock.exe`.
2. If Windows says it **protected your PC**, click **More info** and then **Run anyway**.
   This appears because the program is not signed, which costs money.
3. Click **Siguiente** (Next) until it finishes. It does not need administrator rights.

> **Liquid Dock is in beta.** It has been tested on very few machines and may have bugs. If you find one,
> [please report it](https://github.com/CarlosAlvarez96/liquid-dock/issues).

It requires Windows 11. The installer asks for your language: English, Spanish, Brazilian Portuguese, French, German or Italian.
Liquid Dock copies the apps pinned
to your taskbar and only enables the widgets for apps you have installed.

**Is it really this code?** From version 0.13.1 on, GitHub builds the installer from this repository, in public, and certifies
where it came from. To check your download with the [GitHub CLI](https://cli.github.com):
`gh attestation verify Instalar-Liquid-Dock.exe --repo CarlosAlvarez96/liquid-dock`

**Want the regular taskbar back?** Click the gear next to the clock, then **Quit Liquid Dock**.
To remove it completely, open the installer again and choose **Uninstall Liquid Dock**, or go to
Settings → Apps → Installed apps → Liquid Dock → Uninstall.

**Updating?** From version 0.14.0 on, click the gear, then **Check for updates**. If there is a new one, click **Update**: it downloads it
from GitHub, checks it against the published fingerprint, installs it and reopens the dock. You can also open the new installer yourself: it detects the previous version, removes it and keeps your settings.

**Windows taskbar missing?** A watchdog process brings it back if Liquid Dock closes unexpectedly. If it is still
missing, open Liquid Dock from the Start menu (Windows key) and quit it from the gear.

**Windows blocks it with no way to continue?** That is Smart App Control, which does not allow unsigned programs.
Liquid Dock will not run on that machine; we do not recommend turning it off just for this.

## Usage

| Where | Click | Right click | Other |
|---|---|---|---|
| App | Open, focus or minimize. With several windows, their live previews | Windows, pin, close | Hover for a moment: previews of its windows, if it has several. Middle click: new window |
| Claude session | Go to its terminal tab. With none open, only the mascot is left: click it for your saved sessions | Saved sessions | In the panel: click one to resume it in a new terminal tab, pin your favorites, or start a new one |
| Claude usage | Breakdown | | |
| Spotify | Open; pause and next | Controls, remove | |
| YouTube | Open | Subscriptions, watch later, remove | |
| WhatsApp | Open | Remove | Wheel: switch message |
| Game | Play | Library, open Steam, remove | |
| Recycle bin | Open | Open, empty, remove | Drop files on it to delete them |
| Volume | Panel: master volume, sound output, per-app mixer | Mute, settings | Wheel: up or down. Middle click: mute |
| Network | Wi-Fi panel: switch, nearby networks, connect to saved ones | Network settings | |
| Bluetooth | Panel: switch, connect or disconnect headphones and speakers | Settings, remove | Middle click: connect or disconnect, if you have just one |
| Battery | Power settings | Power settings | |
| Gear | Preferences: size, theme, glass opacity, Start icon, widgets, language, updates, quit | Same | |
| +N | Apps that do not fit | Same | |
| Clock | Calendar | Set date and time | |

Drag apps and widgets to arrange them however you like.

Choose which widgets are visible in the gear → Widgets. Those for apps you do not have are grayed out.

### Claude plan limits

Claude Code passes them to its status line. To let Liquid Dock see them, add this to `~/.claude/settings.json`
(with forward slashes):

```json
"statusLine": { "type": "command", "command": "C:/Users/YOUR_USER/AppData/Local/Programs/LiquidDock/liquid-dock.exe --statusline" }
```

If you uninstall Liquid Dock, remove that line too.

## Configuration

`%APPDATA%\LiquidDock\config.json`. Changes apply when you save the file.

| Key | Default | |
|---|---|---|
| `size` | `0.9` | Overall size, on top of the display scale |
| `icon_size` | `39` | Icon size |
| `zoom` | `1.55` | Hover magnification (`1` turns it off) |
| `theme` | `"original"` | Also `"claro"` (light), `"oceano"` (ocean), `"aurora"`, `"atardecer"` (sunset) or `"bosque"` (forest) |
| `tint` | `0.22` | Glass opacity, from `0` to `1` |
| `language` | `"auto"` | The Windows language, or `"en"`, `"es"`, `"pt"`, `"fr"`, `"de"`, `"it"` |
| `start_icon` | `"azul"` (blue) | Also `"loseta"` (glass tile) or `"puntos"` (dots) |
| `hidden` | `[]` | Widgets you have removed: `claude`, `spotify`, `youtube`, `whatsapp`, `steam` |
| `extras` | `[]` | Optional widgets you have turned on: `papelera` (recycle bin) |
| `pinned_sessions` | `[]` | Claude sessions pinned to the top of the panel |
| `order` | | Order of apps and widgets; saved when you drag them |
| `pins` | | `.exe` paths or app identifiers |
| `hide_taskbar` | `true` | Hide the Windows taskbar (requires restarting the dock) |

## Privacy

- It asks for no accounts or passwords. It only goes online when you click **Check for updates** or **Update**: it asks GitHub for the latest version and downloads it. No data about you or your PC is added to the request.
- **Claude Code:** reads session transcripts and status in `~/.claude`. It does not open your credentials.
- **Wi-Fi:** only looks for networks while the panel is open. It never sees or stores passwords; new ones are typed into Windows.
- **WhatsApp:** reads Windows notifications, in memory only. It never stores them.
- **Steam:** reads its local files (installed games, recent sessions and cover art).
- It does not inject code into other programs.

## Limitations

- The dock only appears on the main display; the Windows taskbar is hidden on all of them.
- Muted WhatsApp chats do not generate notifications, so they do not show up.
- It has not been tested with anti-cheat systems.
- The Bluetooth icon only lists audio devices that are already paired. Mice, keyboards and gamepads connect by themselves.
- The battery indicator only appears on devices with a battery.
- It relies on some undocumented Windows behavior (the tray, choosing the sound output) that an update could change.

## Building

You need [Rust](https://rustup.rs) and the Visual Studio Build Tools (C++ and the Windows 11 SDK).

```
cargo build --release
target\release\liquid-dock.exe
```

The installer also needs [Inno Setup 6](https://jrsoftware.org/isinfo.php). This is what GitHub runs for every version:
`powershell -ExecutionPolicy Bypass -File instalador\crear.ps1`

To try it without hiding the taskbar: `liquid-dock.exe --keep-taskbar`. To take screenshots with made-up data:
`liquid-dock.exe --demo` (add `--ancho 1280 --apps 20` to simulate a narrow screen and many apps).

<details>
<summary>Project layout</summary>

| File | |
|---|---|
| `main.rs` | Startup, windows, threads and watchdog |
| `app.rs`, `app/*.rs` | Content, layout, animation and interaction; drawing, panels and menus |
| `bluetooth.rs` | Bluetooth audio devices: status, connect, disconnect |
| `wifi.rs` | Nearby networks, connecting to saved ones |
| `update.rs` | Finding and installing new versions |
| `panel.rs` | The rows shared by the volume, Bluetooth and Wi-Fi panels |
| `fit.rs` | What to fold, shrink or hide when not everything fits |
| `gfx.rs`, `glass.rs` | Composition, glass and drawing |
| `feeds.rs` | Spotify, WhatsApp and Steam |
| `idiomas.rs`, `idiomas/*.json` | Languages and translations |
| `drop.rs` | Dropping files on the recycle bin |
| `claude.rs` | Sessions, tokens and limits |
| `taskbar.rs`, `tray.rs` | Windows taskbar, reserved space and tray |
| `windows_list.rs`, `system.rs` | Windows, icons, network and volume |

</details>

## License

[MIT](LICENSE). An independent project, not affiliated with Anthropic, Microsoft, Spotify, WhatsApp, YouTube or Valve.
Their names and icons belong to their respective owners.

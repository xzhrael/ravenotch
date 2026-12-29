# Ravenotch

Ravenotch is a free, open-source desktop panel and Dock for Windows 11. Open the notch for media controls, tasks and system tools. Use the Dock to switch windows or open the [App Drawer](#app-drawer) to find and organize apps.

[Download for Windows x64](../../releases/latest) · [Changelog](CHANGELOG.md) · [MIT license](LICENSE)

The app is written in Rust. It uses a small Win32 layered window and a software rasterizer, with no WebView, Electron, or background service.

## What Ravenotch does

At rest, Ravenotch is a black notch centered on the top edge of the selected display. It shows the local clock and date, active media playback, or a running focus timer. Clicking the notch or pressing `Ctrl+Alt+Space` opens Home.

Home puts media controls beside weather, upcoming tasks, Focus and Notes. Turn off **Media dashboard with compact widgets** in **Settings > Home** to restore the large clock and seven-day calendar. The centered icon row has up to seven tabs. Planner groups Calendar, Tasks and Focus. System groups Control Center, System Monitor and Taskbar. Library groups File Shelf and Clipboard History. Media, Translate and Weather have their own tabs.

The window reserves 34 logical pixels at the top of the selected display, plus a 2 physical pixel gap below the compact notch. The open panel is 612 logical pixels wide and grows with its content up to 460 logical pixels high. Windows reduced-motion settings are honored, and idle rendering stops when nothing is changing.

## Requirements

- Windows 11 x64 (build 22000 or later)
- A display with at least 612 logical pixels of width
- Audio output for media and Control Center volume controls
- Wi-Fi and Bluetooth hardware for the corresponding Control Center panels

The build requires Rust with the MSVC toolchain. Inno Setup 6 is required only to build the installer.

## Install

Download `Ravenotch-0.8.1-Setup-x64.exe` from the [latest release](../../releases/latest). Quit Ravenotch from the tray before running the installer.

The installer:

- installs for the current user in `%LOCALAPPDATA%\Programs\Ravenotch`, without administrator rights;
- adds a Start Menu shortcut and an optional desktop shortcut;
- can open Ravenotch when setup finishes;
- registers an uninstaller in Windows Settings under Installed apps.

Releases are not code-signed, so Windows SmartScreen may show a warning before the installer runs.

Uninstalling removes the application and its Start Menu shortcut. It keeps `%LOCALAPPDATA%\Ravenotch`, which contains settings and File Shelf copies. If the startup entry points to the copy being removed, the uninstaller removes that entry as well.

### Portable executable

Download `Ravenotch-0.8.1-Portable-x64.zip`, extract the entire archive into one folder, and run `Ravenotch.exe`.

The `Ravenotch.exe` produced by the build also runs on its own. Keep `LICENSE.txt`, `Inter-OFL.txt`, `Fluent-MIT.txt` and `Meteocons-MIT.txt` next to it when redistributing the portable build. Only one copy of Ravenotch can run in a Windows session.

The application icon is the original vector mark in `assets/icon.svg`: a flat warm-white rounded tile with a single dark raven-head silhouette. `packaging/app-icon.cjs` exports it to a multi-resolution `assets/ravenotch.ico`, with small sizes for the tray, and a 64-pixel `assets/app-icon.png` used beside the Ravenotch title in Settings. The ICO is embedded in the executable, shortcuts, notification area, Settings title bar, and installer.

## Using Ravenotch

| Action | How |
| --- | --- |
| Open Home | Click the compact notch or press `Ctrl+Alt+Space` |
| Open the App Drawer | Click the grid at the left end of the Dock |
| Check remaining Codex usage | Click the percentage beside the notch when the allowance indicator is enabled |
| Choose another shortcut key | Settings > General > Global shortcut (`Space`, `N`, `R`, or `I`) |
| Open or close Search | `Alt+S` by default. Change it in Settings > Search. |
| Open or close the wallpaper picker | `Alt+W` |
| Close the open panel | Press `Esc`, or click outside if Collapse on focus loss is enabled |
| Move between pages | Click a navigation icon or press `Left` or `Right` outside a text field |
| Open the tray menu | Right-click the Ravenotch icon in the notification area |
| Add files to File Shelf | Drop files on the notch, or use Add files on File Shelf |
| Open Settings | Select the gear on the panel or Settings in the tray menu |
| Open the power menu | Select the power icon to the right of Settings. Choose Lock, Sign out, Restart or Shut down, then confirm. Press `Esc` to dismiss the menu. |

Ordinary activation always opens Home. File Shelf stays open while you select files in Explorer. Drop files onto the panel to save local copies. Scroll panel content with the mouse wheel or touchpad. The tray Settings command opens Settings directly.

The tray menu has Open, Settings, and Quit. Closing the open panel returns it to the notch; Quit exits Ravenotch.

### Search

In **Settings > Appearance**, adjust **Transparency** and **Background blur** separately for **Search bar** and **Notch and floating island**. Both start opaque. Turning on blur at 0% sets transparency to 25%. Moving the slider back to 0% turns blur off. Windows visual effects can limit blur.

Press `Alt+S` and type parts of a name in any order. Use the arrow keys and Enter or click a result to open it. Right-click an app and choose **Pin to Dock** or **Unpin from Dock**. Pinning enables the Dock if it was off. Middle-click or choose **Pin to Search** to keep an app in the empty search view independently. Other actions include **Run as administrator** for desktop shortcuts and **Open file location** for local items. A shortcut's location is the folder containing the shortcut.

Type a folder name directly or use `folder: projects` to see only matching folders. Press Enter to open the selected folder in File Explorer. Under **Settings > Search**, you can enable **Folders** and **Files** independently, choose a shortcut and set the result limit (3, 5, 7 or 10).

Search covers Start menu shortcuts, packaged apps, common Windows settings and names in Desktop, Documents, Downloads, Pictures, Music and Videos. Use **Add folder** to include another location. The top-level folders themselves appear in results too. Hidden, system and reparse entries are skipped. Results update as folders are scanned. Closing Search discards the query and index. Pinned app names, targets and folder preferences are saved locally.

### Wallpaper

Choose a folder in **Settings > Wallpaper**, then press `Alt+W`. The island below the notch shows two rows of six previews. Scroll horizontally or use the mouse wheel to see more. Click an image or use the arrow keys and Enter to set it on all monitors. Press Escape or `Alt+W` to close the picker.

The picker reads JPG, JPEG and PNG files directly in the chosen folder. It loads thumbnails on demand and releases them when the island closes. With motion enabled, Ravenotch briefly holds the old desktop image in memory and fades it over the new wallpaper, behind your apps. The image stays on the device and is discarded after the transition. If the desktop surface is unavailable, Windows applies the wallpaper directly.

### Dock

Open **Settings > Dock** to change icon size, spacing, magnification, bounce, labels, running indicators and preview size or delay. Under **Dock background**, adjust transparency from 0 to 80% and switch background blur on or off independently of Search. With auto-hide enabled, move the pointer to the bottom center of the screen or just above the Windows taskbar to reveal the Dock. It hides in fullscreen and does not resize maximized windows.

Hover over an app for window previews. Click a grouped icon to keep the previews open, or to see a list if previews are off. Hover over a thumbnail to minimize, maximize, restore or close that window. The available controls depend on the window.

Right-click an app for actions such as **Open file location** or **New private window** in supported browsers. **End task** asks for confirmation because it closes every window in the selected process and can discard unsaved work. The Recycle Bin icon reflects its contents. Right-click a full bin to empty it after Windows asks for confirmation.

### App Drawer

Click the grid at the left edge of the Dock to open the full-screen App Drawer. It lists Start Menu shortcuts and Windows apps alphabetically. Ravenotch groups built-in apps into **Windows Tools**, **Windows Accessories** and **Windows Apps** when available. The search field stays above the Dock as you scroll.

The app grid expands as the desktop dims and the search field slides up. When you close the Drawer, the icons fade back toward the Dock. Click the grid button again during either transition to reverse it. To skip both transitions, turn off **Animation effects** in Ravenotch or Windows.

Type in **All apps** to search across folders. Inside a folder, typing filters its contents. Use the arrow keys to select an app and `Enter` to launch it. Right-click or press `Shift+F10` for actions. Press `Esc` to dismiss a menu, clear a search, leave a folder or close the Drawer.

Drag an app onto another to create a folder. Type a name and press `Enter`. To rename a folder, open it and click its title or press `F2`. Drop apps on the folder to add them. To move an app out, drag it to **All apps** or choose **Remove from folder**. Grouping apps leaves the original shortcuts in place.

Drag an app to the blue insertion line on the Dock to pin it. The Dock holds up to 12 pins. Search pins are independent. Drag Dock icons to rearrange them. The grid stays on the left.

### Idle memory

When the Dock finishes hiding, Ravenotch releases its window, icon cache and drawing buffers. It checks the pointer position to know when to show the Dock again. **Release idle memory** also frees cached weather animations when you close the panel. Memory use rises while panels, previews or animations are visible.

### ChatGPT allowance

Enable **Settings > Online services > Show remaining allowance via Codex**. Ravenotch uses your existing ChatGPT session in Codex. If needed, choose **Sign in with ChatGPT via Codex**. Ravenotch checks PATH, `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe`, then `tools\codex.exe` beside Ravenotch. Install the [Codex CLI](https://developers.openai.com/codex/cli/) separately.

The indicator shows the percentage left in the first available rate-limit window. Click it to open the Usage Island on the same side of the notch. It shows the periods Codex reports, local reset times and any credit balance. Use the circular arrow to refresh. Ravenotch also checks every five minutes.

Notification previews temporarily replace the Usage Island. It returns when the last preview closes. Click the indicator again, click outside or press `Esc` to close usage details. `N/A` means no percentage was available. Plan limits may vary and cannot be converted into an exact token count.

### Taskbar

Open **System > Taskbar** to switch windows. Hover over an icon for its title. Drag icons horizontally to change their order in Ravenotch for this session. Right-click to manage the window.

The chevron beside Settings opens **System tray** inside Ravenotch. Each time you open it, Ravenotch matches Windows' cached icons to running apps and checks that Explorer still lists each icon. Some apps may be missing or show an older icon. Click to switch to an available window, or click Ravenotch to open Settings. Press Escape to dismiss the dropdown.

Right-click an icon to open the app's own tray menu. If Explorer hasn't loaded the icons yet, Ravenotch briefly opens and dismisses **Show hidden icons**. The taskbar stays hidden. Ravenotch recognizes the English and Indonesian labels for this button. Apps with ambiguous icon names or no tray menu may be unavailable.

**Settings > General > Hide the Windows taskbar** hides the taskbar on all monitors without changing the Windows auto-hide preference. Ravenotch keeps the Taskbar tab available while this is enabled. Turn the switch off or quit Ravenotch to restore the taskbar. A helper process restores the hidden bars if Ravenotch exits unexpectedly.

### Automatic lyrics

Choose **Media > Lyrics > Enable auto lyrics** or **Settings > Online services > Enable auto lyrics** once. Start a song on Spotify or YouTube. Ravenotch follows the playing Windows media session unless you select a player. It compares LRCLIB results by title, artist, album and duration. In **Media**, select **Lyrics** to show or hide the scrolling lyrics beside the player. The compact view keeps the cover, title and playback bars visible as the lyrics change.

Windows can identify the browser without identifying the site. Ravenotch looks for music indicators such as a Topic channel, a VEVO channel or an official audio label. It may miss songs or mistake other browser media for music. **Find lyrics** searches the current track manually. **Open file** overrides online results for this song. Ravenotch keeps the last 16 successful online matches in memory for repeat plays. Quitting the app or revoking LRCLIB access under **Settings > Online services** clears them.

### Notifications

Choose **Settings > Notifications > Preview** to try the animation and reply field locally. Turn on **Notifications** to show new Windows notifications in a separate island below the notch. This is off by default. Windows must allow notification access. Ravenotch reads new entries in Notification Center, including entries that may have silent banners. It does not suppress the original Windows banner.

Previews wait while a page is open and close after ten seconds by default. Under **Notifications**, choose 3 to 30 seconds, turn off previews, mute them in fullscreen, hide message details, or disable replies. Hiding details also disables replies. Dismiss a preview with its close button or press Escape when Ravenotch has focus.

History holds up to 5, 10 or 20 notifications in memory, including existing Windows notifications when the listener starts. Select **Off** to stop keeping history. Clearing the list only affects Ravenotch for the current session.

Click an incoming preview to draft a reply. If **Copy** appears, paste the draft into the source app and send it there. Copying places the draft on the system clipboard, where clipboard history may retain it. Ravenotch does not save drafts to disk.

Direct replies are experimental. When Windows exposes a matching visible notification with an input and a Send or Reply button (English or Indonesian), press Enter or select **Send** while the original banner is available. If sending is unconfirmed, check the conversation before sending again.

### Settings

Under **General**, **Hide in fullscreen** hides the panel when a fullscreen window covers the selected display. **Auto-hide when idle** is optional. Choose a delay from 2 seconds to 1 minute after the pointer leaves the compact panel. Hover over its usual position or the top edge of the selected monitor to bring it back. You can restrict reveal to the panel area or keep the panel visible during playback and focus sessions. Fullscreen hiding takes priority. Maximized windows reclaim the top edge once the panel disappears. Ravenotch reserves space again before the compact notch or island returns.

Settings opens in a separate window. Changes apply immediately. Close the window with Escape or the title bar to keep Ravenotch running. Under **Pages**, drag features to reorder them or use the switches to hide them. The first visible feature in each group determines the tab position.

In **Appearance > Panel style**, choose **Attached notch** or **Floating island**. The floating style rounds all four corners and leaves eight points above the compact panel. The lower gap is four physical pixels smaller. Attached mode leaves two physical pixels below it. Turning off **Compact view > Day and date** adds approximately one centimeter to the previous date-hidden width, based on the monitor's reported pixel density. Playback adds about one centimeter to the idle width, with extra space when needed for the title and focus timer.

## Features

| Feature | What it does |
| --- | --- |
| Home | Clock, week strip, weather summary, quick note, tasks and events, and media controls |
| Calendar | Month view with events, dated tasks, and an agenda for the selected day |
| Control Center | Output and microphone levels, mute, display power, Wi-Fi, Bluetooth, power plans, and Windows shortcuts |
| Media | Active or selected session, artwork, transport controls, timeline, and lyrics |
| Tasks | Add, edit, complete, schedule, and remove tasks; events from Calendar appear alongside dated tasks |
| Focus | Pomodoro timer with 25, 5, and 15 minute defaults, optional task, long break after four sessions, and recovery across restarts |
| File Shelf | Persistent local copies added by picker or drag and drop, with copy, drag-out, and confirmed removal |
| Clipboard History | Optional in-memory list of up to 20 text copies for the current session |
| Translate | English to Indonesian and Indonesian to English translation through MyMemory |
| Weather | Animated Meteocons 3 Fill icons, six forecasts at three-hour intervals in local time, and a **5 days** view with daily lows and highs. Hover over a day for precipitation, sunrise, sunset and peak wind speed. |
| System Monitor | CPU, memory, disk, and network readings sampled once per second while the page is visible |
| Settings | Monitor, shortcut, startup, page order and visibility, online permissions, appearance, and behavior |

Hardware-backed controls depend on drivers and devices exposed to Windows. Ravenotch shows an error or an empty state when Windows cannot provide a device, media session, or network response.

## Privacy and network access

Ravenotch uses no account, analytics, telemetry, or crash reporting. It contacts a network service only after you enable that service on its page and grant permission for it. You can revoke each permission later in Settings.

Local data lives in `%LOCALAPPDATA%\Ravenotch`:

- `state.json` stores settings, tasks, events, page order, the quick note, selected city and coordinates, focus timer state, and saved translation direction.
- Dock and Search pins and App Drawer folder assignments also live in `state.json`. They can include local shortcut paths and custom folder names. Keep this file out of public bug reports.
- `Shelf\` stores independent copies of files added to File Shelf. Removing a shelf copy does not touch the original file.
- `state.bak` is created when an existing state file cannot be read, so the previous data remains available.

Clipboard entries, translation text and results, lyrics, and live weather data stay in memory for the current session and are not written to `state.json`. Clipboard history is off until you enable it. Text copied from apps that mark it to be excluded from clipboard history is ignored.

Online features send data only when used:

| Service | When it is contacted | Data sent | Service terms |
| --- | --- | --- | --- |
| [ChatGPT via Codex](https://developers.openai.com/codex/app-server) | When enabled, every five minutes and on manual refresh | Codex handles authentication and requests account limits. Ravenotch keeps the reply in memory and does not read browser cookies or credential files. | [OpenAI terms](https://openai.com/policies/terms-of-use/) |
| [MyMemory](https://mymemory.translated.net/) | After you pause typing for one second on Translate, or press Translate again | Text to translate, up to 500 bytes, and the selected language pair | [Usage limits](https://mymemory.translated.net/doc/usagelimits.php) |
| [Open-Meteo](https://open-meteo.com/) | When you search for a city, and to refresh its forecast while Weather is open | City search text, or selected coordinates | [Terms](https://open-meteo.com/en/terms) and [license](https://creativecommons.org/licenses/by/4.0/) |
| [LRCLIB](https://lrclib.net/) | On manual search or when a song starts with auto lyrics enabled | Artist and song title, plus Ravenotch's version and project URL | [API notes](https://lrclib.net/docs.txt) |

Album and duration matching happens locally. Weather data is attributed to Open-Meteo in the Weather page. Review each provider's terms before using these features or redistributing builds that include them.

## Build from source

Install the Rust stable toolchain with the `x86_64-pc-windows-msvc` target and Visual Studio Build Tools with the Desktop development with C++ workload. Then run:

```powershell
.\build-run.ps1
```

After a successful build, the script closes Ravenotch in your Windows session and starts `dist\preview\Ravenotch.exe`. It leaves your installed copy in place. Use `cargo build --release --locked` to build without restarting.

For a release executable without local build paths, use the packaging script described below. It rebuilds with `--remap-path-prefix` and verifies that the local project, user profile, and Rust toolchain paths do not appear in the binary.

### Regenerating icons

A normal Rust build needs no Node toolchain because the generated icon assets are part of the source tree. `packaging\icons.cjs` builds `assets\icons.png` (Fluent System Icons plus static Meteocons fallbacks) and the 96-frame weather sprites in `assets\weather\`. `packaging\app-icon.cjs` builds `assets\ravenotch.ico` and `assets\app-icon.png` from `assets\icon.svg`. Both read the packages pinned in their file headers. For example:

```powershell
npm install --no-save @fluentui/svg-icons@1.1.348 @meteocons/svg@3.0.0-next.10 @meteocons/svg-static@3.0.0-next.10 @resvg/resvg-js@2.6.2 pngjs@7.0.0
$env:NODE_PATH = (Resolve-Path .\node_modules).Path
node .\packaging\icons.cjs
node .\packaging\app-icon.cjs
```

Remove the temporary `node_modules` folder afterward. Weather icons animate at 16 frames per second when **Animation effects** is on and fall back to the static sheet when it is off or Windows requests reduced motion.

## Test

```powershell
cargo fmt --check
cargo clippy --locked --release -- -D warnings
cargo test --locked --release
```

The default test suite has no network dependency. It covers settings validation and migration, task and calendar logic, Shelf copy isolation, lyric parsing, spring timing, and surface edge rendering.

An optional live test sends public test phrases to Open-Meteo and MyMemory. Run it only when you intend to contact those services:

```powershell
cargo test --locked --release online::services -- --ignored --exact
```

The PowerShell scripts in `tests\` exercise the running app against an isolated `%LOCALAPPDATA%`. `window.ps1` drives the real window and takes captures in `%TEMP%\RavenotchTests`; `measure.ps1` samples CPU time and private working set for the launched test process. They expect a build at `target\release\ravenotch.exe`. Quit any running copy of Ravenotch before using them so the test instance can acquire the single-instance mutex.

To measure the current session instead, run `.\tests\measure.ps1 -AllProcesses -Seconds 300`. This includes Ravenotch’s taskbar recovery process when present. It reports average CPU across logical processors, sampled private working set, total working set and committed private memory. Shared pages can appear in both processes. External programs such as Codex are excluded. Measure compact idle time separately from startup, animation, Search and open panels.

## Package for distribution

1. Install [Inno Setup 6](https://jrsoftware.org/isinfo.php). The build script looks in the default per-user and machine-wide install folders, or accepts `-Compiler`.
2. Run:

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
```

The script rebuilds the release binary into `target\package`, checks the executable for local build paths, compiles the per-user x64 installer, and prints its SHA-256 hash. Output goes to `dist\Ravenotch-0.8.1-Setup-x64.exe`. Git ignores `dist\` and `target\`.

The installer definition is in `packaging\Ravenotch.iss`. It uses a stable application ID for upgrades and includes `Inter-OFL.txt`, `Fluent-MIT.txt` and `Meteocons-MIT.txt` beside the installed executable.

## Project layout

| Path | Contents |
| --- | --- |
| `src\main.rs` | Window lifecycle, page routing, persistence, shared state |
| `src\dock.rs`, `src\dock\` | Dock, App Drawer, folders, menus and window previews |
| `src\usage.rs` | Codex usage reports, percentage indicator and Usage Island |
| `src\native.rs` | Win32 integration: layered surface, app bar, tray, hotkey, clipboard, startup entry |
| `src\desktop.rs` | Event loop, winit window, software-rendered presentation |
| `src\pages.rs`, `src\home.rs`, `src\strip.rs` | Pages, Home, compact view, and navigation |
| `src\agenda.rs`, `src\media.rs`, `src\online.rs`, `src\devices.rs` | Calendar and tasks, media sessions, online features, hardware controls |
| `src\shelf.rs`, `src\sprint.rs` | File Shelf storage and panel spring animation |
| `src\surface.rs`, `src\theme.rs`, `src\widgets.rs`, `src\icons.rs` | Layered surface mask, palette and type, controls, icons |
| `assets\fonts\` | Inter Regular and SemiBold with the SIL Open Font License |
| `assets\icons.png`, `assets\weather\` | Generated Fluent UI sheet, static weather fallbacks and animated Meteocons sprites |
| `assets\icon.svg`, `assets\ravenotch.ico`, `assets\app-icon.png` | Source, Windows icon and Settings logo for the Ravenotch mark |
| `packaging\` | Installer script, release build script, and Node generators for the icon sheet and app icon |
| `tests\` | Window automation, performance sampler, and work-area probe |
| `docs\adr\` | Architecture decisions for rendering and work-area reservation |
| `DESIGN.md`, `GLOSSARY.md` | Visual behavior and terminology |

## License

Ravenotch is distributed under the [MIT License](LICENSE). You may use, modify and redistribute it, including commercially, provided you keep the copyright and license notice.

Inter is licensed under the SIL Open Font License 1.1. The license text ships in `assets\fonts\OFL.txt` and is installed as `Inter-OFL.txt`. Rust dependencies remain under their respective licenses as listed in `Cargo.lock` and their package metadata.

The embedded icon sheet and weather sprites use [Microsoft Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) and [Meteocons by Bas Milius](https://github.com/basmilius/meteocons). Both are MIT licensed. See `assets\Fluent-MIT.txt` and `assets\Meteocons-MIT.txt`. `packaging\icons.cjs` lists the source package versions and rebuilds `assets\icons.png` and the weather sprites.

The Ravenotch application mark in `assets\icon.svg` is original to this project.

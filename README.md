# Ravenotch

Ravenotch is a compact desktop panel for Windows 11. It attaches to the top edge of a monitor and keeps media controls, tasks, notes, files, and system tools one click away.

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

Download `Ravenotch-0.6.0-Setup-x64.exe` from the [latest release](../../releases/latest). Quit Ravenotch from the tray before running the installer.

The installer:

- installs for the current user in `%LOCALAPPDATA%\Programs\Ravenotch`, without administrator rights;
- adds a Start Menu shortcut and an optional desktop shortcut;
- can open Ravenotch when setup finishes;
- registers an uninstaller in Windows Settings under Installed apps.

Releases are not code-signed, so Windows SmartScreen may show a warning before the installer runs.

Uninstalling removes the application and its Start Menu shortcut. It keeps `%LOCALAPPDATA%\Ravenotch`, which contains settings and File Shelf copies. If the startup entry points to the copy being removed, the uninstaller removes that entry as well.

### Portable executable

Download `Ravenotch-0.6.0-Portable-x64.zip`, extract both files into the same folder, and run `Ravenotch.exe`.

The `Ravenotch.exe` produced by the build also runs on its own. Keep `Inter-OFL.txt` next to it when redistributing the portable build. Only one copy of Ravenotch can run in a Windows session.

The application icon is the original vector mark in `assets/icon.svg`, exported to a multi-resolution `assets/ravenotch.ico` with small sizes tuned for the tray. It is embedded in the executable, shortcuts, notification area, Settings title bar, and installer.

## Using Ravenotch

| Action | How |
| --- | --- |
| Open Home | Click the compact notch or press `Ctrl+Alt+Space` |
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

Press `Alt+S` and type parts of a name in any order. Use the arrow keys and Enter or click a result to open it. Middle-click an app to pin or unpin it. Pinned apps appear when the search field is empty. Right-click for available actions, including **Run as administrator** for desktop shortcuts and **Open file location** for local items. A shortcut's location is the folder containing the shortcut.

Type a folder name directly or use `folder: projects` to see only matching folders. Press Enter to open the selected folder in File Explorer. Under **Settings > Search**, you can enable **Folders** and **Files** independently, choose a shortcut and set the result limit (3, 5, 7 or 10).

Search covers Start menu shortcuts, packaged apps, common Windows settings and names in Desktop, Documents, Downloads, Pictures, Music and Videos. Use **Add folder** to include another location. The top-level folders themselves appear in results too. Hidden, system and reparse entries are skipped. Results update as folders are scanned. Closing Search discards the query and index. Pinned app names, targets and folder preferences are saved locally.

### Wallpaper

Choose a folder in **Settings > Wallpaper**, then press `Alt+W`. The island below the notch shows two rows of six previews. Scroll horizontally or use the mouse wheel to see more. Click an image or use the arrow keys and Enter to set it on all monitors. Press Escape or `Alt+W` to close the picker.

The picker reads JPG, JPEG and PNG files directly in the chosen folder. It loads thumbnails on demand and releases them when the island closes. With motion enabled, Ravenotch briefly holds the old desktop image in memory and fades it over the new wallpaper, behind your apps. The image stays on the device and is discarded after the transition. If the desktop surface is unavailable, Windows applies the wallpaper directly.

### Taskbar

Open **System > Taskbar** to switch windows. Hover over an icon for its title. Drag icons horizontally to change their order in Ravenotch for this session. Right-click to manage the window.

The chevron beside Settings opens **System tray** inside Ravenotch. Each time you open it, Ravenotch matches Windows' cached icons to running apps and checks that Explorer still lists each icon. Some apps may be missing or show an older icon. Click to switch to an available window, or click Ravenotch to open Settings. Right-click to request the app's own tray menu. If Explorer hasn't loaded the hidden icons yet, open the Windows tray once after signing in. Icons with ambiguous names or without menu support may be unavailable. Press Escape to dismiss the dropdown.

**Settings > General > Hide the Windows taskbar** hides the taskbar on all monitors without changing the Windows auto-hide preference. Ravenotch keeps the Taskbar tab available while this is enabled. Turn the switch off or quit Ravenotch to restore the taskbar. A helper process restores the hidden bars if Ravenotch exits unexpectedly.

### Automatic lyrics

Choose **Media > Lyrics > Enable auto lyrics** or **Settings > Online services > Enable auto lyrics** once. Start a song on Spotify or YouTube. Ravenotch follows the playing Windows media session unless you select a player. It compares LRCLIB results by title, artist, album and duration. In **Media**, select **Lyrics** to show or hide the scrolling lyrics beside the player. The compact view keeps the cover, title and playback bars visible as the lyrics change.

Windows can identify the browser without identifying the site. Ravenotch looks for music indicators such as a Topic channel, a VEVO channel or an official audio label. It may miss songs or mistake other browser media for music. **Find lyrics** searches the current track manually. **Open file** overrides online results for this song. Revoke LRCLIB access under **Settings > Online services**.

### Notifications

Choose **Settings > Notifications > Preview** to try the animation and reply field locally. Turn on **Notifications** to show new Windows notifications in a separate island below the notch. This is off by default. Windows must allow notification access. Ravenotch reads new entries in Notification Center, including entries that may have silent banners. It does not suppress the original Windows banner.

Previews wait while a page is open and close after ten seconds by default. Under **Notifications**, choose 3 to 30 seconds, turn off previews, mute them in fullscreen, hide message details, or disable replies. Hiding details also disables replies. Dismiss a preview with its close button or press Escape when Ravenotch has focus.

History holds up to 5, 10 or 20 notifications in memory, including existing Windows notifications when the listener starts. Select **Off** to stop keeping history. Clearing the list only affects Ravenotch for the current session.

Click an incoming preview to draft a reply. If **Copy** appears, paste the draft into the source app and send it there. Copying places the draft on the system clipboard, where clipboard history may retain it. Ravenotch does not save drafts to disk.

Direct replies are experimental. When Windows exposes a matching visible notification with an input and a Send or Reply button (English or Indonesian), press Enter or select **Send** while the original banner is available. If sending is unconfirmed, check the conversation before sending again.

### Settings

Under **General**, **Hide in fullscreen** hides the panel when a fullscreen window covers the selected display. **Auto-hide when idle** is optional. Choose a delay from 2 seconds to 1 minute after the pointer leaves the compact panel. Hover over its usual position or the top edge of the selected monitor to bring it back. You can restrict reveal to the panel area or keep the panel visible during playback and focus sessions. Fullscreen hiding takes priority. The top margin stays reserved so maximized windows do not move when the panel reappears.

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
| Weather | Manual city search, Celsius current conditions, five-day high and low chart, and precipitation |
| System Monitor | CPU, memory, disk, and network readings sampled once per second while the page is visible |
| Settings | Monitor, shortcut, startup, page order and visibility, online permissions, appearance, and behavior |

Hardware-backed controls depend on drivers and devices exposed to Windows. Ravenotch shows an error or an empty state when Windows cannot provide a device, media session, or network response.

## Privacy and network access

Ravenotch uses no account, analytics, telemetry, or crash reporting. It contacts a network service only after you enable that service on its page and grant permission for it. You can revoke each permission later in Settings.

Local data lives in `%LOCALAPPDATA%\Ravenotch`:

- `state.json` stores settings, tasks, events, page order, the quick note, selected city and coordinates, focus timer state, and saved translation direction.
- `Shelf\` stores independent copies of files added to File Shelf. Removing a shelf copy does not touch the original file.
- `state.bak` is created when an existing state file cannot be read, so the previous data remains available.

Clipboard entries, translation text and results, lyrics, and live weather data stay in memory for the current session and are not written to `state.json`. Clipboard history is off until you enable it. Text copied from apps that mark it to be excluded from clipboard history is ignored.

Online features send data only when used:

| Service | When it is contacted | Data sent | Service terms |
| --- | --- | --- | --- |
| [MyMemory](https://mymemory.translated.net/) | After you pause typing for one second on Translate, or press Translate again | Text to translate, up to 500 bytes, and the selected language pair | [Usage limits](https://mymemory.translated.net/doc/usagelimits.php) |
| [Open-Meteo](https://open-meteo.com/) | When you search for a city, and to refresh its forecast while Weather is open | City search text, or selected coordinates | [Terms](https://open-meteo.com/en/terms) and [license](https://creativecommons.org/licenses/by/4.0/) |
| [LRCLIB](https://lrclib.net/) | On manual search or when a song starts with auto lyrics enabled | Artist and song title, plus Ravenotch's version and project URL | [API notes](https://lrclib.net/docs.txt) |

Album and duration matching happens locally. Weather data is attributed to Open-Meteo in the Weather page. Review each provider's terms before using these features or redistributing builds that include them.

## Build from source

Install the Rust stable toolchain with the `x86_64-pc-windows-msvc` target and Visual Studio Build Tools with the Desktop development with C++ workload. Then run:

```powershell
cargo build --release --locked
```

The executable is written to `target\release\ravenotch.exe`. Run it directly, or copy it next to `assets\fonts\OFL.txt` renamed to `Inter-OFL.txt` for a portable folder.

For a release executable without local build paths, use the packaging script described below. It rebuilds with `--remap-path-prefix` and verifies that the local project, user profile, and Rust toolchain paths do not appear in the binary.

## Test

```powershell
cargo fmt --check
cargo clippy --locked --release -- -D warnings
cargo test --locked --release
```

The default test suite has no network dependency. It covers settings validation and migration, task and calendar logic, Shelf copy isolation, lyric parsing, spring timing, and surface edge rendering.

An optional live test sends public test phrases to Open-Meteo and MyMemory. Run it only when you intend to contact those services:

```powershell
cargo test --locked --release -- --ignored
```

The PowerShell scripts in `tests\` exercise the running app against an isolated `%LOCALAPPDATA%`. `window.ps1` drives the real window and takes captures in `%TEMP%\RavenotchTests`; `measure.ps1` samples CPU time and private working set for the launched test process. They expect a build at `target\release\ravenotch.exe`. Quit any running copy of Ravenotch before using them so the test instance can acquire the single-instance mutex.

## Package for distribution

1. Install [Inno Setup 6](https://jrsoftware.org/isinfo.php). The build script looks in the default per-user and machine-wide install folders, or accepts `-Compiler`.
2. Run:

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
```

The script rebuilds the release binary into `target\package`, checks the executable for local build paths, compiles the per-user x64 installer, and prints its SHA-256 hash. Output goes to `dist\Ravenotch-0.6.0-Setup-x64.exe`; the build script ignores `dist\` and `target\`, so neither package is committed.

The installer definition is in `packaging\Ravenotch.iss`. It uses a stable application ID for upgrades and includes `Inter-OFL.txt` beside the installed executable.

## Project layout

| Path | Contents |
| --- | --- |
| `src\main.rs` | Window lifecycle, page routing, persistence, shared state |
| `src\native.rs` | Win32 integration: layered surface, app bar, tray, hotkey, clipboard, startup entry |
| `src\desktop.rs` | Event loop, winit window, software-rendered presentation |
| `src\pages.rs`, `src\home.rs`, `src\strip.rs` | Pages, Home, compact view, and navigation |
| `src\agenda.rs`, `src\media.rs`, `src\online.rs`, `src\devices.rs` | Calendar and tasks, media sessions, online features, hardware controls |
| `src\shelf.rs`, `src\sprint.rs` | File Shelf storage and panel spring animation |
| `src\surface.rs`, `src\theme.rs`, `src\widgets.rs`, `src\icons.rs` | Layered surface mask, palette and type, controls, vector icons |
| `assets\fonts\` | Inter Regular and SemiBold with the SIL Open Font License |
| `packaging\` | Installer script and reproducible release build script |
| `tests\` | Window automation, performance sampler, and work-area probe |
| `docs\adr\` | Architecture decisions for rendering and work-area reservation |
| `DESIGN.md`, `GLOSSARY.md` | Visual behavior and terminology |

## License

No license is granted for the Ravenotch source code or binaries.

Inter is licensed under the SIL Open Font License 1.1. The license text ships in `assets\fonts\OFL.txt` and is installed as `Inter-OFL.txt`. Rust dependencies remain under their respective licenses as listed in `Cargo.lock` and their package metadata.

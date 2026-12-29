# Ravenotch

Ravenotch is a desktop utility for Windows 11 x64. The interface uses English.

## Form and behavior

Home anchors the week to a large local clock. The blue circle marks today and each date opens Calendar. Weather and Quick note share the right column to keep playback controls within reach. Weather asks for access before contacting Open-Meteo, then shows the selected city with current conditions and a segmented switch between six three-hour forecasts and a five-day outlook. Daily cells open a detail card with precipitation, sunrise, sunset and peak wind. Media uses a full-width player until Lyrics opens. The player then sits on the left, with a 16-point gap separating it from the scrolling lyrics on the right. A larger semibold line marks the current lyric so the controls stay in place as the song progresses. Control Center keeps the two audio sliders aligned for comparison, with Windows shortcuts alongside them. An eight-pixel gap separates neighboring controls.

The expanded panel stays opaque black (#000000) so the compact silhouette carries through to the open view. Compact transparency returns on collapse. Inter SemiBold marks primary values and Inter Regular keeps supporting text lighter. Spacing and inset dividers separate activities. Reserve filled surfaces for inputs, selected controls, popovers and grouped settings. Blue marks primary actions and keyboard focus.

Icons are baked into `assets/icons.png` from Microsoft Fluent System Icons; transport controls use the filled cut and other controls use the regular cut. Weather uses Meteocons 3 Fill. Each condition has a 96-frame sprite in `assets/weather/`, sampled from the original SMIL animation at 16 frames per second. When animation effects are on, weather icons advance in place and request a repaint only while visible. With reduced motion or Animation effects off, they fall back to static frames in `assets/icons.png`. [Meteocons](https://github.com/basmilius/meteocons) by Bas Milius and [Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) are MIT licensed.

The application mark is a flat warm-white rounded tile carrying one dark raven-head silhouette, with no gradients, eye or secondary marks. `packaging/app-icon.cjs` exports `assets/icon.svg` to `assets/ravenotch.ico` at ten sizes plus a 64-pixel `assets/app-icon.png` for the Settings sidebar. The ICO is embedded in the executable, shortcuts, notification area, title bar and installer.

Click the notch or press Ctrl+Alt+Space to open Home. Calendar and Focus use two columns. The expanded panel measures 612 logical pixels across and adjusts its height to the content, up to 460 logical pixels. Escape closes the current view. Settings controls whether the panel collapses on focus loss and hides over fullscreen apps. Honor Windows reduced motion and avoid continuous rendering. The arrow keys wrap through the visible groups in the same order as the icons.

Use [Meet Notch](https://www.youtube.com/watch?v=evf-Ct_pw5A) as a reference for compact playback and focus. At rest the notch shows the local 24-hour clock and date, refreshed at minute boundaries. During playback the title stays between the cover and blue playback bars. The focus countdown takes the place of the bars when active. On expansion the surface grows from the top and reveals content. On collapse the outgoing content fades upward before the compact view returns.

Width leads expansion (0.29 s spring response) so the player has room before the activity rows appear. Height follows (0.41 s) and collapses first (0.26 s). Each axis keeps its velocity when interrupted. The cover follows the left edge into the player. With animation effects off, values jump straight to their targets.

The resting height stays at 34 logical pixels across all activities. Attached mode reserves two additional physical pixels. Floating mode leaves eight points above the compact panel. The expanded panel overlays the desktop without resizing other windows.

Home pairs the player with a list of activities. The clock layout remains available in Settings. A small white mark stretches toward the selected navigation icon to show direction. Planner, System and Library slide the highlight between subsections. Settings keeps a graphite sidebar and a blue selection.

References: [Apple Live Activities](https://developer.apple.com/videos/play/wwdc2026/223/) for compact and expanded content, [Xiaomi HyperIsland](https://dev.mi.com/xiaomihyperos/ability/XiaomiHyperIsland) for persistent activities and quick access, and [ColorOS 17](https://www.oppo.com/en/newsroom/stories/oppo-color-os-17-smooth) for elastic input feedback. Timing is tuned for Ravenotch.

Search sits about two centimeters above the selected monitor's midpoint, leaving space for results below the query. The borderless surface defaults to opaque black. Search and the notch have separate transparency and blur controls. App icons help distinguish similar names, while a single blue highlight follows the result Enter will open. The reveal spring retains velocity when the shortcut reverses direction. Reduced motion skips the transition.

Each panel uses a single Windows Composition backdrop clipped to its visible outline. Search drives backdrop opacity and foreground opacity with the same spring. Check both directions over a grid: lines should stay aligned across the boundary and the background should return to its original appearance as Search closes.

Wallpaper shares the notification spring to keep the notch stationary during selection. Two rows of six landscape thumbnails fit the panel width. A blue outline marks the keyboard selection, and the chosen image expands toward the center to confirm the change while Windows updates the desktop.

Media gives 35 percent of the available width to playback and 65 percent to lyrics. System > Taskbar uses one horizontal row of window icons with a shared caption for the hovered or focused window. The chevron next to Settings opens a compact tray grid over the current page so users keep their place.

Notification previews use a second spring below the compact panel. A narrowing black connection stretches between the two surfaces, then clears to leave an eight-point transparent gap. During collapse, the connection widens and the remaining width follows the height so the island returns to the notch as a drop. Text fades before the surface becomes too narrow to read. Reduced motion skips the separation.

## Acceptance criteria

The Dock follows the [macOS Desktop & Dock settings](https://support.apple.com/guide/mac-help/change-desktop-dock-settings-mchlp1119/mac) for magnification, running indicators and launch feedback. Spring-smoothed widths use a cosine falloff over 2.45 slots so adjacent icons move aside and keep a common baseline. The grid button stays at the left edge while the other icons can move. Windows from the same executable share an icon and appear side by side as DWM thumbnails. Hover or keyboard focus reveals controls above each thumbnail.

The App Drawer covers the Dock display with a dark blur. The compact notch remains visible. Search stays above the Dock as the grid scrolls. Windows utilities share folders by default. Dragging one app onto another creates a local folder. Dragging an app to the Dock shows a blue insertion line. The grid button never moves or enters the overflow menu.

The grid expands from 94% around a point below its center, echoing the spreading dots on the Dock button. Search rises 12 points as the desktop dims and blurs. Closing uses a faster spring, keeping icons visible until they fade back toward the Dock. Clicking the grid button mid-transition reverses the motion without reloading the catalog. Windows reduced motion skips both transitions.

The Usage Island separates from the percentage dial on either side of the notch. It shares the notification spring and gap. A notification takes the center position until the queue clears, then the allowance returns below the dial. The circular arrow refreshes the cached report. Only Control Center uses filled graphite groups around its devices, levels and shortcuts.

The Focus selector reserves room below the field for up to three 30-point rows. Longer lists scroll within that space. The ChatGPT dial matches the compact island’s height and sits 3 points from its visible edge. Small percent signs leave room for semibold digits. The arc moves to the reported balance, with a bright tip for reading partial values. Mint turns amber at 25% and coral at 10%. A segmented track distinguishes missing data from zero.

1. Calendar: local monthly agenda, events and dated tasks.
2. Control Center: microphone and output levels, mute, display, Wi-Fi, Bluetooth and power plans.
3. Media: active or selected session, artwork, time, supported transport controls, synced or plain lyrics via LRCLIB or local files.
4. Tasks: create, edit, complete and remove tasks with optional due dates.
5. Pomodoro: optional task, 25/5/15 minutes, long break after four sessions, manual transitions, pause, skip and recover after sleep or restart.
6. File Shelf: persistent local copies, file picker and drop, confirmed removal and drag out.
7. Clipboard History: opt in, up to 20 text entries in memory, pause, delete and clear. Respect exclusion markers.
8. Translate: English and Indonesian, reverse direction, automatic after one second idle, cancel pending work on exit, discard stale responses.
9. Weather: manual city, Celsius, hourly and five-day forecast, refresh after 30 minutes on access.
10. System Monitor: one-second CPU, RAM, disk and network samples only while visible.
11. Settings: monitor, shortcut, login, page order and visibility, permissions, appearance and behavior. Tray: Open, Settings, Quit.
12. Home: time, date, weather, tasks, quick note and media. Ordinary opens always return here.

## Boundaries

Portable Rust executable. No account. Network services require separate consent. Check [Open-Meteo](https://open-meteo.com/en/terms), [MyMemory](https://mymemory.translated.net/doc/usagelimits.php) and [LRCLIB](https://lrclib.net/docs.txt) before any public distribution. Keep clipboard, lyrics and translations out of persistent state.

Target under 0.5% mean machine CPU and 5 MiB mean private working set during five stable idle minutes in release mode. Measure playback, animation and monitoring separately.

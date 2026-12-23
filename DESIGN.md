# Ravenotch

Ravenotch is a desktop utility for Windows 11 x64. The interface uses English.

## Form and behavior

Home anchors the week to a large local clock. The blue circle marks today and each date opens Calendar. Weather and Quick note share the right column to keep playback controls within reach. Weather plots five days on a shared temperature scale, with warm orange highs and cool blue lows. Precipitation sits under the corresponding date. Media uses a full-width player until Lyrics opens. The player then sits on the left, with a 16-point gap separating it from the scrolling lyrics on the right. A larger semibold line marks the current lyric so the controls stay in place as the song progresses. Control Center keeps the two audio sliders aligned for comparison, with Windows shortcuts alongside them. An eight-pixel gap separates neighboring controls.

The black panel meets the top edge of the selected display. Concave shoulders flow into rounded lower corners. Embedded Inter Regular and SemiBold distinguish labels from headings. Related controls share a dark gray surface with inset dividers. The selected tab slides on a neutral track. Blue marks primary actions, while green switches indicate enabled settings. Icons are drawn in `src/icons.rs`. The palette and type scale live in `src/theme.rs`.

Click the notch or press Ctrl+Alt+Space to open Home. Calendar and Focus use two columns. The expanded panel measures 612 logical pixels across and adjusts its height to the content, up to 460 logical pixels. Escape closes the current view. Settings controls whether the panel collapses on focus loss and hides over fullscreen apps. Honor Windows reduced motion and avoid continuous rendering. Previous and Next wrap through the visible pages in the same order as the tabs and two-column picker.

Use [Meet Notch](https://www.youtube.com/watch?v=evf-Ct_pw5A) as a reference for compact playback and focus. At rest the notch shows the local 24-hour clock and date, refreshed at minute boundaries. During playback the title stays between the cover and blue playback bars. The focus countdown takes the place of the bars when active. On expansion the surface grows from the top and reveals content. On collapse the outgoing content fades upward before the compact view returns.

The opening spring uses a 0.37 s response and 0.84 damping ratio; closing uses 0.30 s and 1.0. Width, height, corner radius and content opacity share the spring state. A separate critically damped spring moves the panel toward the screen edge and fades it during idle and fullscreen changes. Tabs and switches use a shorter response to track quick input. Reversing mid-flight keeps the current position and velocity. With Windows animation effects off, values jump straight to their targets.

The resting height stays at 34 logical pixels across all activities. Attached mode reserves two additional physical pixels. Floating mode leaves eight points above the compact panel and four physical pixels less below it to bring maximized windows closer. Its 27-point outer radius follows the 16-point inner cards with an 11-point inset. The expanded panel overlays the desktop without resizing other windows.

The navigation row keeps seven destinations visible. Planner, System and Library use an underlined second row to switch between related features without leaving their group. The gear and tray open one independent Settings window. Its sidebar separates app-wide preferences from feature controls and data permissions. Appearance and Compact view show the idle panel so users can check their changes during playback.

Search sits about two centimeters above the selected monitor's midpoint, leaving space for results below the query. The larger Inter input leads the eye. A fine rim separates the charcoal surface from dark windows. App icons help distinguish similar names, while a single blue highlight follows the result Enter will open. The reveal spring retains velocity when the shortcut reverses direction. Reduced motion skips the transition.

Media gives 35 percent of the available width to playback and 65 percent to lyrics. System > Taskbar uses one horizontal row of window icons with a shared caption for the hovered or focused window. The chevron next to Settings opens a compact tray grid over the current page so users keep their place.

Notification previews use a second spring below the compact panel. A narrowing black connection stretches between the two surfaces, then clears to leave an eight-point transparent gap. The top panel keeps its normal size and content. Reduced motion skips the separation.

## Acceptance criteria

1. Calendar: local monthly agenda, events and dated tasks.
2. Control Center: microphone and output levels, mute, display, Wi-Fi, Bluetooth and power plans.
3. Media: active or selected session, artwork, time, supported transport controls, synced or plain lyrics via LRCLIB or local files.
4. Tasks: create, edit, complete and remove tasks with optional due dates.
5. Pomodoro: optional task, 25/5/15 minutes, long break after four sessions, manual transitions, pause, skip and recover after sleep or restart.
6. File Shelf: persistent local copies, file picker and drop, confirmed removal and drag out.
7. Clipboard History: opt in, up to 20 text entries in memory, pause, delete and clear. Respect exclusion markers.
8. Translate: English and Indonesian, reverse direction, automatic after one second idle, cancel pending work on exit, discard stale responses.
9. Weather: manual city, Celsius, five days, refresh after 30 minutes on access.
10. System Monitor: one-second CPU, RAM, disk and network samples only while visible.
11. Settings: monitor, shortcut, login, page order and visibility, permissions, appearance and behavior. Tray: Open, Settings, Quit.
12. Home: time, date, weather, tasks, quick note and media. Ordinary opens always return here.

## Boundaries

Portable Rust executable. No account. Network services require separate consent. Check [Open-Meteo](https://open-meteo.com/en/terms), [MyMemory](https://mymemory.translated.net/doc/usagelimits.php) and [LRCLIB](https://lrclib.net/docs.txt) before any public distribution. Keep clipboard, lyrics and translations out of persistent state.

Target under 0.5% mean machine CPU and 5 MiB mean private working set during five stable idle minutes in release mode. Measure playback, animation and monitoring separately.

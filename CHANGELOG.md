# Changelog

## 0.7.2

### Fixed

- Right-clicking an app in **System tray** now opens its menu even if Explorer hasn't loaded the hidden icons yet. Ravenotch can briefly open and dismiss **Show hidden icons** without revealing the taskbar. It recognizes English and Indonesian button labels.

### Changed

- The auto-hidden Dock stops drawing and releases its window, icon cache and graphics buffers until the pointer returns to the bottom edge.
- With **Release idle memory** enabled, Ravenotch frees weather animation frames when the panel closes and releases drawing buffers after compact clock and allowance updates.
- Notification banners use smaller drawing buffers. Ravenotch checks for missed notifications less often when Windows sends change events and skips redundant media updates during steady playback.
- `tests\measure.ps1 -AllProcesses` includes the taskbar recovery process in CPU and memory measurements.

## 0.7.1

### Fixed

- Ravenotch now finds the standalone Codex CLI in its default Windows installation folder even when the current session's PATH is out of date. If you already signed in with ChatGPT through Codex, click the allowance indicator to refresh.

## 0.7.0

### Added

- Switch windows from the Dock. Hover over a grouped app to preview its windows side by side. Drag icons to reorder them, or click Recycle Bin to open it.
- Customize auto-hide, magnification, size, spacing, transparency, background blur and previews in Settings > Dock.
- Right-click a Search result or press Shift+F10 to open an action menu. Pin apps to the Dock or Search independently. Esc returns to the results.
- Optionally show remaining ChatGPT allowance beside the notch. This requires a separate Codex CLI installation and ChatGPT sign-in. The dial shows reported limits, not a token count.

### Changed

- Updated the raven icon, black expanded panels, Home layout and transitions. Weather icons animate offline and respect reduced motion.
- Published Ravenotch under the MIT License. Third-party components retain their respective licenses.

### Fixed

- The Focus task selector opens downward with space for three rows. Scroll to reach additional tasks.
- Search and its action menu now share the same Esc button.

## Earlier versions

See [GitHub Releases](https://github.com/xzhrael/ravenotch/releases) for earlier builds and notes.

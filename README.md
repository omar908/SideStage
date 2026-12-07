# SideStage

A lightweight native Rust window manager for Windows 10/11, inspired by macOS
Stage Manager. Organize windows into app tiles and custom groups, switch between
workspaces, and glance at previews without a WebView.

## Download

Get the Windows x64 installer or portable ZIP from
[GitHub Releases](https://github.com/omar908/SideStage/releases/latest).
Exit the running app normally before installing or replacing it.

**Menu → Updates** checks for newer releases. Automatic checks are on by default;
you can turn them off in Settings. Installing an update always asks for confirmation.
Downloads use signed update metadata, but the app has no Windows publisher
certificate, so Windows may show an unknown-publisher or SmartScreen warning.

## Quick start

1. Launch SideStage. By default it collects eligible open windows and shows the
   desktop. Turn off **Settings → Sidebar → Collect open windows on launch** if preferred.
2. Click an app/group header or icon to open its windows. Click an individual
   mini-preview to open just that window. Minimize or focus another eligible window
   to enroll it while tracking is enabled.
3. Right-click a tile for its window overview. Right-click it again to close the
   flyout, or right-click another tile to switch groups.
4. Use **+** to create a custom group with its own saved layout. A window can belong
   to multiple groups.
5. Use **Menu → Restore all and exit** when finished. **Ctrl+Alt+F12** restores managed
   windows and stops enrollment; **Ctrl+Alt+F11** brings the sidebar forward.

## Make it yours

- Preview tiles or an icon rail, left/right docking, auto-hide, and adjustable preview sizes.
- Hover peek, a spatial overview, and a scrollable Spread view for overlapping windows.
- Custom background color, opacity, eyedropper, and saved swatches.
- App exclusions: leave incompatible apps alone and allow them again from Settings.
- **Start with Windows**, off by default and separate from collecting windows on launch.

## Before using it

Preview liveness depends on the source app. Some browsers stop updating when covered
or off-screen. Protected or elevated windows may not provide previews.

Normal exit restores the latest window layouts. A recovery guard keeps original
placements for crash recovery, but recovery is best effort. Preferences and groups
remain under `%LOCALAPPDATA%\StageManagerPrototype` for compatibility. Avoid
force-killing both SideStage and its guard.

## Security and transparency

SideStage launches a separate recovery guard to restore managed windows after a
crash. Explicit demo/test modes also launch helper copies; release scripts build
and package the app. Automated scanners may flag these process launches and scripts.

Preferences, group titles/layouts, and recovery records stay on your PC. Optional
HTTPS update checks contact GitHub; installing asks first and verifies signed update
metadata and the downloaded binary. Update signatures are separate from Windows
publisher signing. See [Security and privacy](docs/SECURITY-AND-PRIVACY.md) for the
stored data, network behavior, source references, and scanner findings explained.

## Documentation

- [User guide](docs/USER-GUIDE.md): controls, groups, exclusions, Settings, and recovery shortcuts.
- [Development](docs/DEVELOPMENT.md): building, tests, benchmarks, and preview experiments.
- [Architecture](docs/ARCHITECTURE.md): module ownership, shared actions, parking, and recovery.
- [Updates and releases](docs/UPDATES-AND-RELEASES.md): signing, installation, and maintainer steps.
- [Release readiness](docs/RELEASE-READINESS.md): accepted behavior and remaining validation.

## Build

Requires Rust stable and the Windows MSVC build tools. No Node.js or WebView is needed.

```powershell
cargo build --release --locked
.\target\release\SideStage.exe
```

Licensed under the [MIT License](LICENSE).

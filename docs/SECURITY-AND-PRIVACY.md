# Security and privacy

This describes the current source, not an independent security audit or a guarantee
of safety. Download official builds from [GitHub Releases](https://github.com/omar908/SideStage/releases).

## Window access and local data

SideStage reads window titles, application identities, and placements to organize
windows. DWM composites native previews. The optional eyedropper captures the desktop in
memory to sample a color. These features do not save preview images to the settings
or recovery files.

Under `%LOCALAPPDATA%\StageManagerPrototype` (the original name is retained for compatibility):

- `preferences.json` stores settings, exclusions, group names, window titles,
  application identifiers (including executable paths), and saved layouts.
- `recovery.json` stores window/process identities and original placements for
  recovery, without window titles or preview images.
- `updates\` stages downloaded update payloads, the updater helper, and its plan.

Settings and recovery records are ordinary JSON, without application-level encryption.
Window titles can contain sensitive information; review them before sharing these files.
Exit normally and finish any pending recovery before removing recovery records.
**Start with Windows** is off by default; its current-user registry entry can be
controlled in Settings or Windows Startup apps.

Sources: [preferences](../src/preferences.rs), [groups](../src/custom_groups.rs),
[recovery](../src/recovery.rs), [previews](../src/preview.rs),
[eyedropper](../src/screen_sampler.rs), [startup](../src/start_with_windows.rs).

## Network access and updates

The application's HTTP client is used for update checks and downloads over HTTPS
from GitHub releases and their download redirects. Requests include the app version
in the User-Agent; they do not attach group data, window titles, or preview images.
There is no analytics or telemetry upload implementation in the current source.
GitHub receives normal connection information, such as your IP address.

Automatic checks are on by default and can be disabled in Settings. Manual checks
remain available. Installing requires confirmation. The updater verifies an Ed25519
signature using the embedded public key, validates the expected release URL/version,
and checks the payload size and SHA-256 hash before installation. A copied updater
helper waits for SideStage and its recovery guard, replaces the executable, and
restarts it. Signed updates authenticate releases; they do not prove harmlessness.

Legacy `omar908/stage-manager-prototype` URLs and payload filenames remain for
compatibility with installed versions; GitHub redirects the repository to SideStage.
The app does not have a Windows publisher certificate. Update signatures do not
remove unknown-publisher or SmartScreen warnings.

Sources: [updater](../src/updater.rs), [signature protocol](../src/update_protocol.rs),
[installation helper](../src/update_install.rs).

## Understanding automated scanner findings

The reviewed Scanrepo report for commit `4ece15e` flagged three Rust process launches
and two executable release scripts. These findings describe capabilities that need
context, rather than demonstrating malicious behavior:

- **Recovery guard:** [recovery.rs](../src/recovery.rs) launches the same executable
  with `--guard` and separate arguments. It watches the UI process/heartbeat and
  attempts to restore parked windows after failure. It does not invoke a shell.
- **Demo and smoke workers:** [demo.rs](../src/demo.rs) and [smoke.rs](../src/smoke.rs)
  launch the same executable with fixed fixture modes. These tools are included in
  the binary but require explicit demo/benchmark/smoke commands; ordinary sidebar
  startup does not launch them. [main.rs](../src/main.rs) routes these modes, so the
  report's unreachable-code label is not a reliable description of those paths.
- **Build scripts:** [build-icon.ps1](../release/build-icon.ps1) prepares the app icon;
  [build-release.ps1](../release/build-release.ps1) builds/packages releases. They are
  maintainer tools, not normal app-startup scripts. Packaging can download a pinned
  NSIS tool archive and verifies its SHA-256 before extracting it.

The report covered 107 of 169 files. Its score alone establishes neither safety nor
maliciousness. The source links above explain the flagged behavior without asking
users to disable security software or overlook new detections.

Packaged app matching uses the Windows package family and executable path inside the package, preserving app rules and exclusions across version updates. Ordinary desktop apps retain full-path identity. These identifiers are used locally for matching; they do not grant permissions, launch apps, or replace exact-window recovery checks.

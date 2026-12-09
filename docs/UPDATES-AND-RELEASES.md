# GitHub releases and authenticated updates

## SideStage naming and compatibility

The product and executable are SideStage / SideStage.exe. The public repository is
omar908/SideStage. Cargo package, instance/guard identities, install registry key,
signing key, and %LOCALAPPDATA%\StageManagerPrototype data directory remain unchanged.

Published updaters still use omar908/stage-manager-prototype for feed and signed
asset URLs. Keep that legacy URL in src/update_protocol.rs and the legacy download
filename below. GitHub redirects the old repository name to SideStage; do not
reuse the old name for another repository. The renamed repository retains its
identity, releases, signing secret, and main-branch protection. Legacy metadata
and payload URLs were fetched after the rename and the v0.1.2 signature/hash were
verified locally without running the downloaded executable.

New installer and portable assets use SideStage names. A byte-identical
stage-manager-prototype.exe asset remains published because v0.1.0 pins that URL.
Its in-place update retains the old executable filename; SideStage titles and
behavior still apply. Installing the new installer migrates the installed filename
and shortcuts while preserving the existing install directory and user data.
Do not remove the legacy release asset or change the manifest URL without an
explicit updater migration strategy.

## Distribution and trust

The public repository is omar908/SideStage. Cargo.toml and Cargo.lock
carry the application version. A vMAJOR.MINOR.PATCH tag must match
that version and point to a commit already merged into main. release.yml validates
this, repeats formatting/Clippy/tests, builds Windows x64, validates PE architecture,
GUI subsystem and static CRT, and compiles a per-user installer and portable ZIP.
The MIT license is included in both packages. Windows version metadata is embedded.

The workflow signs update.json with Ed25519, verifies the manifest and executable,
generates SHA256SUMS.txt, uploads a draft with all assets, then publishes it as
latest. Missing or mismatched signing credentials fail the release. Signing secrets
are available only to the signing step in the tag/manual-release job, never PR CI.
PR CI validates executable, installer, and portable packaging without credentials.
The NSIS 3.13 archive is fetched from Tauri's mirror and pinned by SHA-256; it is
only a packaging tool, not a runtime dependency or a switch to Tauri UI.

These are **update signatures**, not Authenticode/Windows publisher signatures.
No paid certificate or signing subscription is used. Windows may show unknown
publisher or SmartScreen warnings. SHA256SUMS alone is not the updater trust root;
the app's embedded public key authenticates the exact manifest bytes.

## Signing key

The local key was generated outside Git under
%USERPROFILE%\.stage-manager-signing\update-private.key. Its corresponding public
key is release/update-public-key.txt and is compiled into both verifier and release
tool. UPDATE_SIGNING_KEY is configured as a GitHub Actions repository secret. The
private key is never printed, committed, or included in release assets. Keep a
secure independent backup; losing it prevents signing updates trusted by existing
clients. Key rotation is not implemented as an automatic protocol operation.

The offline release-tool utility can generate a new key pair with create-new
semantics, sign metadata using UPDATE_SIGNING_KEY, and verify artifacts. It refuses
a private key that differs from the embedded public key. Do not regenerate or
replace the public key casually after clients have shipped.

## Client flow and modules

- update_protocol: shared signature, schema, canonical URL, target, version, size,
  and SHA-256 validation; used by client and offline release tooling.
- updater: HTTPS-only transport, bounded metadata/downloads, background workers,
  retry state, and disposable staging. No window-management actions.
- update_window: modeless native status and buttons; keyboard navigation, readable
  copyable/scrollable status, and disabled check/install controls while busy.
- ui/update_ui: one shared command and confirmation path for Settings, menu and
  update window; coordinates normal restoration with the existing recovery layer.
- update_install: copied runner, process waiting, exclusive instance reservation,
  verified in-place replacement, backup and restart. Never kills app/guard processes.

Automatic checks default On (including older preferences), run after startup and
then at most once every six hours while open. Disabling them prevents scheduled
checks; manual Check remains available. A request already in flight can finish.
Benchmarks do not check. No download occurs without the Install confirmation.
Available updates appear in the sidebar count/header text where visible, menu
label, and menu tooltip; both app and custom group flows share the same actions.

Checks retrieve update.json and update.json.sig from the latest public release.
There are no embedded GitHub access tokens. Only stable, strictly newer versions
for Windows x64 are offered. The signature is verified before interpreting the
manifest, which pins the versioned executable URL to this repository. Requests
and redirects must remain HTTPS. Metadata and payload reads have size limits and
timeouts; malformed, unsigned, tampered, downgrade and wrong-target feeds fail
closed. Standard HTTPS request details (including app version in User-Agent and
client IP) reach GitHub; no window titles/content/layouts/preferences are sent.

## Installation safety

After confirmation, a background worker downloads to an updater-owned leaf under
%LOCALAPPDATA%\StageManagerPrototype\updates. It verifies length/hash, preflights a
writable application folder, and copies the current executable to runner.exe.
Only after verification does the UI pause enrollment and use normal finish_all
restoration and preference saving. Failure postpones the update and leaves the
application available (enrollment may need Resume). No source process is killed.

The copied runner rechecks the signature, newer-version policy, payload/hash and
PE architecture. It waits for the application and guard to exit normally, acquires
the existing instance reservation, and checks that the destination still matches
the originally confirmed executable. It copies/verifies a same-volume replacement
and uses ReplaceFileW with a backup named after the current executable plus .previous.
Portable and installed copies use this same path; installation folders must be
writable by the current user. It updates the Windows uninstall version only when
the destination matches the registered per-user install location.

The runner then launches the new app. A process-creation failure attempts to
restore the backup; a failure after the new process has started requires manual
recovery from that backup. There is no claim of health-checked runtime rollback.
Preferences, groups and recovery data remain independent of the executable folder.
Known stale staging files are cleaned during later checks after 24 hours, without
recursive deletion or traversing child reparse points. One previous executable is
retained beside the app.

## Release procedure

1. Validate the feature build manually. Complete the separate recovery checks in
   [release readiness](RELEASE-READINESS.md) before inviting general users.
2. In the feature/version PR, update Cargo.toml and Cargo.lock together and update
   release readiness with included changes, completed checks, and remaining validation.
   Mark publication and the installed-version upgrade test as pending.
3. Merge the PR, pull main, then push its matching version tag. The release workflow
   publishes the assets. Do not mark publication successful until it finishes.
4. From the previous installed release, test Check → confirm → download → restore →
   replace → restart. Record the actual publication and upgrade results afterwards
   in a follow-up documentation PR or the next work branch. Keep untested failure
   paths and OS scenarios explicitly pending.

A workflow_dispatch can retry an existing main-ancestor tag. If a previous attempt
left a draft, inspect/remove that incomplete draft before retrying creation. Never
modify published signed payloads in place; ship a new version instead.

For local packaging, use release/build-release.ps1. With the private key supplied
securely in UPDATE_SIGNING_KEY, run release-tool sign VERSION PAYLOAD DIRECTORY,
then release-tool verify DIRECTORY PAYLOAD OLDER_VERSION. Private keys and signing
environment values must not be logged. Signing is not needed just to compile/test
or produce the installer/portable archive.

## Installation, removal, and recovery

The installer defaults to %LOCALAPPDATA%\Programs\SideStage (upgrades reuse the registered folder) and creates per-user
Start menu and uninstall entries without administrator rights. It registers
Start with Windows disabled by default, preserving an existing Windows choice. It
asks the user to exit SideStage normally if the instance/guard is running.
Uninstall removes installed program files/shortcuts/registration but retains
%LOCALAPPDATA%\StageManagerPrototype preferences/groups/recovery files.

Portable users extract the ZIP into a writable folder and run the executable;
exit normally before moving/removing that folder. Neither approach should remove
a pending recovery journal. Ctrl+Alt+F12 and the existing --recover command remain
available. If necessary after closing both app and guard, restore the .exe.previous
backup manually. See README.md for the recovery safeguards and limitations.

## Validation boundaries

Tests cover signatures, tampering, versions, canonical URLs, size bounds, offline
state, opt-out/manual retry, actual native file replacement/backups, executable
architecture, Settings defaults/keyboard scrolling, and native update control
states. Memory/native file fixtures do not manipulate user windows. The local
release dry-run compiles packages and signs/verifies metadata without publishing
or executing an installer. Additional real-device/update failure scenarios remain manual; see tests/liveness/UPDATES-AND-RELEASES.md.

Manual acceptance: the user tested the installer, manual update checks, and
automatic-check toggle successfully. The user installed published v0.1.0. The user confirmed the real v0.1.0 → v0.1.1 Install and restart flow successfully.

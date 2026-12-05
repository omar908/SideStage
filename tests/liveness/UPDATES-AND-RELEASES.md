# Releases and updates: manual acceptance

Exit the old prototype normally before launching the new executable or installer.
Do not run the real --recover/smoke-test commands alongside a running sidebar.

## Before the first published feed

- Open Menu → Updates or Settings → Advanced → Check for updates. Both show the
  same status/actions. Until a signed release exists, expect an informative
  no-signed-feed message; Install must stay disabled. GitHub releases opens in
  the browser. Checking does not freeze window switching or Settings.
- Disable automatic checks in Advanced, restart, and verify the setting persists.
  Manual Check still works. Reset restores automatic checks On.
- Disconnect networking and manually Check: the window reports a retryable error,
  Check re-enables, and the sidebar remains usable. Reconnect and retry.
- Check keyboard Tab/Enter/Escape and resizing, including laptop scaling. Long
  status messages can be scrolled/copied. Repeated commands never start parallel
  downloads; opening/closing the update window does not stop management.
- The per-user installer should install without an admin prompt, create Start menu
  and uninstall entries, and offer launching the app. Windows publisher warnings
  remain expected. Installer/uninstaller must ask for normal app exit if running.
- Uninstall/reinstall retains preferences/groups. Do not delete a pending journal.

## After publishing two increasing versions

- Install/run v0.1.0, then publish a newer version (e.g. v0.1.1) through the workflow.
  Check finds it and displays availability. Current/older versions are never offered.
- Choose Install, then No: no download, source restoration or exit occurs.
- Choose Yes: controls disable while downloading/verifying. Then managed windows
  restore, app and guard exit, executable is replaced, and the new app starts.
  Preferences/custom groups remain intact and no extra app/guard instances remain.
- Verify the new version in Updates and Windows file properties. For installed
  copies the Windows uninstall entry should also show the new version.
- Repeat with a portable copy in a writable folder. Check the .exe.previous backup.
- With an unwritable folder, a changed binary, failed restoration or blocked
  replacement, the update must fail/postpone clearly rather than killing sources.
- Repeat offline, rapid Check/Install clicks, and Settings closure while checking.

No live update/installer has been run by the agent against the user's application.
Automated native replacement tests use disposable files; integrity/policy tests
use fixture signatures. The user manually confirmed installer behavior, manual
update checks, and the automatic-check toggle work. Offline, broader desktop,
and real two-version install/restart checks remain pending.

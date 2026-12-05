# SideStage branding and Windows startup

The user manually accepted the icon and startup settings before the v0.1.1 bump.
The detailed cases below remain the extended checklist; not every OS/sign-in case
has been individually reported. Test the real update from v0.1.0 after v0.1.1 is
published: a local same-version build cannot exercise a strictly newer release.

1. Exit the installed app normally. Install the new SideStage setup. Confirm the
   existing install folder is reused, SideStage.exe and Start menu/Apps names are
   correct, the old executable is removed, and groups/preferences survive.
2. Start with Windows must initially be Off. Task Manager → Startup apps should
   show SideStage disabled. Enable it there, reopen Settings, and confirm On.
3. Disable it in Settings; Task Manager should show disabled after refresh. Enable
   in Settings, then disable in Task Manager; reopening Settings must show Off.
4. Enable startup, sign out/in, and confirm one console-free sidebar. Disable and
   repeat; no sidebar should launch. Also test a folder containing spaces.
5. Collect open windows on launch defaults On, but preserves an existing opt-out.
   Toggle it independently of Start with Windows and test a normal relaunch.
6. Run a temporary portable build while the installed path is registered. A normal
   launch must preserve that registration and its enabled state. Explicitly enabling
   startup from the portable copy intentionally selects that copy instead.
7. Install again with startup enabled, then disabled: each choice must survive.
   Uninstall removes only its own startup registration and retains saved user data.
8. Check normal exit/recovery, Settings, Diagnostics, grouping, and window switching.
   Do not claim Windows 10/11 or real sign-in coverage without testing those systems.

## Implementation boundary

HKCU Run launches a quoted absolute executable with --startup. Settings reads OS
state rather than persisting another preference. The adapter owns only SideStage
values; tests use dedicated temporary registry subkeys, never real logon entries.
StartupApproved is a Windows implementation detail, not a stable public API:
known states are handled and unknown formats are preserved/reported. Task Manager
and sign-in remain necessary manual checks. Command length is limited to 260 UTF-16
code units, and background --startup checks that this copy remains registered.

References: [Microsoft Run keys](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys),
[Windows startup apps](https://support.microsoft.com/en-us/windows/experience/startup-boot/configure-startup-applications-in-windows),
[Electron's native startup adapter](https://github.com/electron/electron/blob/main/shell/browser/browser_win.cc).

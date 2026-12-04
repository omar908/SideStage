# Console-free launch checks

Exit the existing prototype normally before testing a new build. Use disposable
windows for recovery testing and keep Ctrl+Alt+F12 available.

- Launch the executable from Explorer: sidebar opens without a terminal or console flash.
- Open Settings and Diagnostics, activate/park a window, and exit normally:
  source placement and desktop reservation restore as before.
- Launch from PowerShell without arguments: no new terminal window appears.
- Run `stage-manager-prototype.exe --help | Out-Host`: help is visible and no sidebar starts.
  GUI executables may return control immediately without the pipeline; use it to wait.
- With the sidebar running, launch a second copy: its startup error is a visible
  dialog, and dismissing it leaves the original sidebar usable.
- Close the sidebar, then run the documented fixture smoke test from a terminal.
  It must retain output and recovery behavior; guard/worker processes must not
  open console windows or error dialogs. Do not kill the user's actual sources.
- Confirm the built PE subsystem is Windows GUI (2), not Windows console (3).

Automated launch-policy tests distinguish normal/demo, explicit diagnostic
commands, and background recovery workers. They do not open modal error dialogs
or manipulate real desktop windows. The user manually confirmed console-free startup, Settings/Diagnostics, window switching, and normal exit. The separate second-instance error-dialog and interactive crash/watchdog recovery checks remain pending.

# SideStage application icon

sidestage-b3-editable.svg is the user-edited source of truth. SideStage.ico is the
committed Windows build asset, with 16, 20, 24, 32, 40, 48, 64, 128, and 256 px images.
The smaller sizes use 32-bit DIBs and transparency masks; 256 px uses PNG compression.

Regenerate after editing the SVG with PowerShell: ./release/build-icon.ps1
Inkscape is needed only for regeneration (override -Inkscape if installed elsewhere).
Normal builds and CI consume the ICO and need no image tooling.

The executable, native Settings/Diagnostics/Updates windows, installer and
uninstaller share the icon. The sidebar deliberately contains no application logo.

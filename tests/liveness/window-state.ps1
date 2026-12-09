param(
    [string]$ProcessName = 'ChatGPT',
    [string]$OutputPath,
    [string]$RecoveryPath = (Join-Path $env:LOCALAPPDATA 'StageManagerPrototype\recovery.json')
)
$ErrorActionPreference = 'Stop'
# Read-only: no window messages, focus changes, process termination, or window titles.
if (-not ('SideStageWindowProbe' -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SideStageWindowProbe {
    public delegate bool Visitor(IntPtr h, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool EnumWindows(Visitor visitor, IntPtr data);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect rect);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder value, int count);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint relation);
    [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, uint attribute, out uint value, int size);
}
"@
}
$processes = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | ForEach-Object {
    [pscustomobject]@{ Id=$_.Id; Name=$_.ProcessName; Path=$_.Path }
})
$processIds = @($processes | ForEach-Object { [uint32]$_.Id })
$tracked = @()
if (Test-Path -LiteralPath $RecoveryPath) {
    $journal = Get-Content -LiteralPath $RecoveryPath -Raw | ConvertFrom-Json
    $tracked = @($journal.windows | Where-Object { $processIds -contains [uint32]$_.pid } | ForEach-Object { [uint64]$_.hwnd })
}
$rows = [System.Collections.Generic.List[object]]::new()
$visitor = [SideStageWindowProbe+Visitor]{ param($handle, $unused)
    [uint32]$sourceProcess = 0
    [void][SideStageWindowProbe]::GetWindowThreadProcessId($handle, [ref]$sourceProcess)
    $class = [Text.StringBuilder]::new(256)
    [void][SideStageWindowProbe]::GetClassName($handle, $class, $class.Capacity)
    if ($processIds -contains $sourceProcess -or $class.ToString() -eq 'Ghost') {
        $bounds = [SideStageWindowProbe+Rect]::new()
        [void][SideStageWindowProbe]::GetWindowRect($handle, [ref]$bounds)
        [uint32]$cloaked = 0
        $dwmResult = [SideStageWindowProbe]::DwmGetWindowAttribute($handle, 14, [ref]$cloaked, 4)
        $rows.Add([pscustomobject]@{
            Handle=$handle.ToInt64(); ProcessId=$sourceProcess; Class=$class.ToString()
            Visible=[SideStageWindowProbe]::IsWindowVisible($handle)
            Enabled=[SideStageWindowProbe]::IsWindowEnabled($handle)
            Minimized=[SideStageWindowProbe]::IsIconic($handle)
            Hung=[SideStageWindowProbe]::IsHungAppWindow($handle)
            Cloaked=$(if ($dwmResult -eq 0) { $cloaked } else { $null })
            Owner=[SideStageWindowProbe]::GetWindow($handle, 4).ToInt64()
            LastPopup=[SideStageWindowProbe]::GetLastActivePopup($handle).ToInt64()
            Tracked=($tracked -contains [uint64]$handle.ToInt64())
            Bounds=@($bounds.Left,$bounds.Top,$bounds.Right,$bounds.Bottom)
        })
    }
    return $true
}
[void][SideStageWindowProbe]::EnumWindows($visitor, [IntPtr]::Zero)
$result = [pscustomobject]@{ CapturedUtc=[DateTime]::UtcNow.ToString('o'); Processes=$processes; Windows=$rows.ToArray() }
$json = $result | ConvertTo-Json -Depth 6
if ($OutputPath) { $json | Set-Content -LiteralPath $OutputPath -Encoding utf8 }
$json

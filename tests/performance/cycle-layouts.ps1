param(
    [string]$Executable=(Join-Path (Get-Location) 'target\release\SideStage.exe'),
    [ValidateSet('dwm','wgc')][string]$Backend='wgc',
    [string]$OutputDirectory=(Join-Path (Get-Location) ('target\performance\toggle-'+(Get-Date -Format 'yyyyMMdd-HHmmss')))
)
$ErrorActionPreference='Stop'
$Executable=(Resolve-Path -LiteralPath $Executable).Path
if (Get-Process SideStage -ErrorAction SilentlyContinue) { throw 'SideStage is already running' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Output directory must be fresh' }
$parent=Split-Path $OutputDirectory; New-Item -ItemType Directory -Path $parent -Force | Out-Null
Add-Type @"
using System;using System.Runtime.InteropServices;using System.Text;
public static class PerfTogglePanel {
 public delegate bool Visitor(IntPtr h,IntPtr data);
 [DllImport("user32.dll")]public static extern bool EnumWindows(Visitor v,IntPtr d);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassName(IntPtr h,StringBuilder text,int n);
 [DllImport("user32.dll")]public static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,UIntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
}
"@
$argsText='--perf-benchmark {0} previews 4 45 66 "{1}"' -f $Backend,$OutputDirectory
$app=Start-Process $Executable -ArgumentList $argsText -WindowStyle Hidden -PassThru
$rows=[Collections.Generic.List[object]]::new()
try {
    $until=[DateTime]::UtcNow.AddSeconds(20)
    while (-not (Test-Path (Join-Path $OutputDirectory 'steady.json'))) {
        if ($app.HasExited -or [DateTime]::UtcNow -gt $until) { throw 'No benchmark steady marker' }
        Start-Sleep -Milliseconds 100
    }
    $script:panel=[IntPtr]::Zero
    $visitor=[PerfTogglePanel+Visitor]{param($h,$d)
        [uint32]$source=0; [void][PerfTogglePanel]::GetWindowThreadProcessId($h,[ref]$source)
        if ($source -eq $app.Id) {
            $class=[Text.StringBuilder]::new(256); [void][PerfTogglePanel]::GetClassName($h,$class,$class.Capacity)
            if ($class.ToString() -eq 'StageManagerPrototype.Panel') { $script:panel=$h }
        }
        return $true
    }
    [void][PerfTogglePanel]::EnumWindows($visitor,[IntPtr]::Zero)
    if ($panel -eq [IntPtr]::Zero) { throw 'Fixture-owned panel not found' }
    for ($i=0; $i -lt 9; $i++) {
        $icons=($i % 2 -eq 0); $command=if($icons){117}else{116}
        [UIntPtr]$result=[UIntPtr]::Zero
        if ([PerfTogglePanel]::SendMessageTimeoutW($panel,273,[UIntPtr]$command,[IntPtr]::Zero,3,5000,[ref]$result) -eq [IntPtr]::Zero) { throw 'Layout change timed out' }
        Start-Sleep -Seconds 2
        $process=Get-Process -Id $app.Id
        $rows.Add([pscustomobject]@{ Step=$i+1; Icons=$icons; PrivateMiB=$process.PrivateMemorySize64/1MB; WorkingMiB=$process.WorkingSet64/1MB; Handles=$process.HandleCount; Threads=$process.Threads.Count })
    }
    Start-Sleep -Seconds 8
    $process=Get-Process -Id $app.Id
    $rows.Add([pscustomobject]@{ Step=10; Icons=$true; PrivateMiB=$process.PrivateMemorySize64/1MB; WorkingMiB=$process.WorkingSet64/1MB; Handles=$process.HandleCount; Threads=$process.Threads.Count })
    $rows | Export-Csv (Join-Path $OutputDirectory 'toggle-samples.csv') -NoTypeInformation
    if (-not $app.WaitForExit(30000)) { throw 'Benchmark did not close normally' }
    if (-not (Test-Path (Join-Path $OutputDirectory 'finished.json'))) { throw 'Missing benchmark completion' }
    $rows | ConvertTo-Json -Compress
} finally {
    if (-not $app.HasExited) { $app.Kill(); $app.WaitForExit() }
    if (Test-Path (Join-Path $OutputDirectory 'ready.json')) {
        $ready=Get-Content (Join-Path $OutputDirectory 'ready.json') -Raw | ConvertFrom-Json
        foreach ($childId in @($ready.guard,$ready.sources | Where-Object { $_ })) {
            $child=Get-CimInstance Win32_Process -Filter "ProcessId=$childId" -ErrorAction SilentlyContinue
            if ($child -and $child.ParentProcessId -eq $app.Id -and $child.ExecutablePath -eq $Executable) { Stop-Process -Id $childId }
        }
    }
}

param(
    [string]$Executable = (Join-Path (Get-Location) 'target\release\SideStage.exe'),
    [int]$SampleSeconds = 24,
    [int]$WarmupSeconds = 8,
    [string]$OutputDirectory = (Join-Path (Get-Location) ('target\performance\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))),
    [switch]$Quick
)
$ErrorActionPreference = 'Stop'
$Executable = (Resolve-Path -LiteralPath $Executable).Path
if (Get-Process SideStage -ErrorAction SilentlyContinue) { throw 'Exit the running SideStage normally before benchmarking.' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Output directory must be fresh.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$prefPath = Join-Path $env:LOCALAPPDATA 'StageManagerPrototype\preferences.json'
$journalPath = Join-Path $env:LOCALAPPDATA 'StageManagerPrototype\recovery.json'
function Hash-OrMissing($path) { if (Test-Path -LiteralPath $path) { (Get-FileHash -LiteralPath $path).Hash } else { 'missing' } }
$before = @{ preferences=(Hash-OrMissing $prefPath); recovery=(Hash-OrMissing $journalPath) }
$logical = [Environment]::ProcessorCount
$context = [ordered]@{
    StartedUtc=[DateTime]::UtcNow.ToString('o'); Executable=$Executable
    SHA256=(Get-FileHash -LiteralPath $Executable).Hash; LogicalProcessors=$logical
    GPU=@(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,CurrentHorizontalResolution,CurrentVerticalResolution)
    TimeZoneOffsetMinutes=[TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalMinutes
    TimeZone=[TimeZoneInfo]::Local.Id
    CPU=@(Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors)
    PowerPlan=(& powercfg /getactivescheme | Out-String).Trim(); WarmupSeconds=$WarmupSeconds; SampleSeconds=$SampleSeconds
    UserFilesBefore=$before
}
$context | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $OutputDirectory 'context.json')
$cases = @(
    @{name='sources-4'; backend='sources'; layout='previews'; count=4},
    @{name='idle-previews'; backend='dwm'; layout='previews'; count=0},
    @{name='dwm-previews-4-a'; backend='dwm'; layout='previews'; count=4},
    @{name='dwm-icons-4-a'; backend='dwm'; layout='icons'; count=4},
    @{name='dwm-icons-4-b'; backend='dwm'; layout='icons'; count=4},
    @{name='dwm-previews-4-b'; backend='dwm'; layout='previews'; count=4},
    @{name='wgc-previews-4-a'; backend='wgc'; layout='previews'; count=4},
    @{name='wgc-icons-4-a'; backend='wgc'; layout='icons'; count=4},
    @{name='wgc-icons-4-b'; backend='wgc'; layout='icons'; count=4},
    @{name='wgc-previews-4-b'; backend='wgc'; layout='previews'; count=4},
    @{name='dwm-previews-16'; backend='dwm'; layout='previews'; count=16},
    @{name='dwm-icons-16'; backend='dwm'; layout='icons'; count=16}
)
if ($Quick) { $cases = @($cases[2],$cases[3]) }
$all = [Collections.Generic.List[object]]::new()
function Get-Stats([int[]]$processIds) {
    $cpu=0.0; $private=0.0; $working=0.0; $handles=0; $threads=0
    foreach ($processId in $processIds) {
        $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
        if ($process) { $cpu += $process.TotalProcessorTime.TotalSeconds; $private += $process.PrivateMemorySize64; $working += $process.WorkingSet64; $handles += $process.HandleCount; $threads += $process.Threads.Count }
    }
    [pscustomobject]@{ cpu=$cpu; private=$private/1MB; working=$working/1MB; handles=$handles; threads=$threads }
}
foreach ($case in $cases) {
    $casePath = Join-Path $OutputDirectory $case.name
    $seconds = $WarmupSeconds + $SampleSeconds + 9
    $arguments = '--perf-benchmark {0} {1} {2} {3} 66 "{4}"' -f $case.backend,$case.layout,$case.count,$seconds,$casePath
    $app = Start-Process -FilePath $Executable -ArgumentList $arguments -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $OutputDirectory ($case.name+'.stdout.txt')) -RedirectStandardError (Join-Path $OutputDirectory ($case.name+'.stderr.txt'))
    $ownedChildren = @()
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(25)
        while (-not (Test-Path (Join-Path $casePath 'ready.json'))) {
            if ($app.HasExited) { throw "Benchmark failed: $($case.name). See its stderr log." }
            if ([DateTime]::UtcNow -gt $deadline) { throw 'Benchmark startup timed out' }
            Start-Sleep -Milliseconds 100
        }
        $ready = Get-Content (Join-Path $casePath 'ready.json') -Raw | ConvertFrom-Json
        $ownedChildren = @($ready.guard,$ready.sources | Where-Object { $_ })
        if ($case.backend -ne 'sources' -and $ready.panel_visible -ne $true) { throw 'Benchmark sidebar is not visible' }
        Start-Sleep -Seconds $WarmupSeconds
        $appIds = @([int]$ready.pid) + @($ready.guard | Where-Object { $_ } | ForEach-Object { [int]$_ })
        $sourceIds = @($ready.sources | Where-Object { $_ } | ForEach-Object { [int]$_ })
        $dwmIds = @(Get-Process dwm | Where-Object { $_.SessionId -eq (Get-Process -Id $PID).SessionId } | ForEach-Object Id)
        $graphicsIds = @(Get-Process csrss | Where-Object { $_.SessionId -eq (Get-Process -Id $PID).SessionId } | ForEach-Object Id)
        $lastApp=Get-Stats $appIds; $lastSources=Get-Stats $sourceIds
        $watch=[Diagnostics.Stopwatch]::StartNew(); $lastTime=0.0
        while ($watch.Elapsed.TotalSeconds -lt $SampleSeconds -and -not $app.HasExited) {
            $counter = Get-Counter '\GPU Engine(*)\Utilization Percentage' -SampleInterval 1 -MaxSamples 1 -ErrorAction SilentlyContinue
            $valid=@($counter.CounterSamples | Where-Object { $_.Status -eq 0 })
            if ($valid.Count -eq 0) { throw "No valid GPU engine samples; refusing to report zero utilization." }
            $gpu=@{}; $engines=@{}
            foreach ($sample in $valid) {
                if ($sample.InstanceName -match '^pid_(\d+)_(luid_.+_phys_\d+_eng_\d+)_engtype_') {
                    $processId=[int]$Matches[1]; $engine=$Matches[2]; $value=[math]::Max(0,[double]$sample.CookedValue)
                    if (-not $gpu.ContainsKey($processId)) { $gpu[$processId]=0.0 }
                    $gpu[$processId]=[math]::Max($gpu[$processId],$value)
                    $engines[$engine]+=$value
                }
            }
            $now=$watch.Elapsed.TotalSeconds; $elapsed=$now-$lastTime
            $appStats=Get-Stats $appIds; $sourceStats=Get-Stats $sourceIds
            $appGpu=0.0; foreach ($id in $appIds) { $appGpu += $gpu[$id] }
            $sourceGpu=0.0; foreach ($id in $sourceIds) { $sourceGpu += $gpu[$id] }
            $dwmGpu=0.0; foreach ($id in $dwmIds) { $dwmGpu += $gpu[$id] }
            $graphicsGpu=0.0; foreach ($id in $graphicsIds) { $graphicsGpu += $gpu[$id] }
            $busy=0.0; foreach ($value in $engines.Values) { $busy=[math]::Max($busy,$value) }
            $row=[pscustomobject]@{
                Case=$case.name; Seconds=$now; GPUCounterCount=$valid.Count
                AppCPUCorePercent=100*($appStats.cpu-$lastApp.cpu)/$elapsed
                SourcesCPUCorePercent=100*($sourceStats.cpu-$lastSources.cpu)/$elapsed
                AppPrivateMiB=$appStats.private; AppWorkingMiB=$appStats.working
                AppHandles=$appStats.handles; AppThreads=$appStats.threads
                AppGPUPercent=$appGpu; SourcesGPUPercent=$sourceGpu; DwmGPUPercent=$dwmGpu; WindowsGraphicsGPUPercent=$graphicsGpu; BusiestSystemEnginePercent=$busy
            }
            $all.Add($row); $lastTime=$now; $lastApp=$appStats; $lastSources=$sourceStats
        }
        if (-not $app.WaitForExit(25000)) { throw 'Benchmark did not exit normally' }
        if ($app.ExitCode -ne 0) { throw "Benchmark exit code $($app.ExitCode)" }
        if (-not (Test-Path (Join-Path $casePath 'finished.json'))) { throw 'Missing completion marker' }
        $all | Export-Csv (Join-Path $OutputDirectory 'samples.csv') -NoTypeInformation
        $samples=@($all | Where-Object Case -eq $case.name)
        $summary=[ordered]@{ Case=$case.name; Samples=$samples.Count }
        foreach ($metric in @('AppCPUCorePercent','SourcesCPUCorePercent','AppPrivateMiB','AppWorkingMiB','AppGPUPercent','SourcesGPUPercent','DwmGPUPercent','WindowsGraphicsGPUPercent','BusiestSystemEnginePercent','AppHandles','AppThreads')) {
            $summary[$metric]=($samples | Measure-Object -Property $metric -Average).Average
        }
        $summary | ConvertTo-Json -Compress | Add-Content (Join-Path $OutputDirectory 'summary.jsonl')
        Write-Output ($summary | ConvertTo-Json -Compress)
    } finally {
        if (-not $app.HasExited) { $app.Kill(); $app.WaitForExit() }
        foreach ($childId in $ownedChildren) {
            $child=Get-CimInstance Win32_Process -Filter "ProcessId=$childId" -ErrorAction SilentlyContinue
            if ($child -and $child.ParentProcessId -eq $app.Id -and $child.ExecutablePath -eq $Executable) { Stop-Process -Id $childId }
        }
    }
}
$after=@{ preferences=(Hash-OrMissing $prefPath); recovery=(Hash-OrMissing $journalPath) }
$after | ConvertTo-Json | Set-Content (Join-Path $OutputDirectory 'user-files-after.json')
if ($before.preferences -ne $after.preferences -or $before.recovery -ne $after.recovery) { throw 'User preference/recovery files changed unexpectedly' }
Write-Output "Completed: $OutputDirectory; user files unchanged."

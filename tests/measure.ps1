param([int]$Seconds=300, [switch]$AllProcesses, [int]$IntervalMs=5000)
$ErrorActionPreference='Stop'
$apps=if($AllProcesses){Get-Process Ravenotch}else{Get-Process -Id (Get-Content "$env:TEMP\RavenotchTests\pid.txt")}
if(@($apps | Where-Object ProcessName -ne 'ravenotch').Count){throw 'Wrong test process'}
$ids=@($apps.Id)
$initial=($apps|Measure-Object CPU -Sum).Sum
$clock=[Diagnostics.Stopwatch]::StartNew()
$samples=while($clock.Elapsed.TotalSeconds -lt $Seconds){
    $stat=@(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "Name like 'Ravenotch%'" | Where-Object IDProcess -in $ids)
    if($stat.Count -ne $ids.Count){throw 'Missing Ravenotch performance counter'}
    [pscustomobject]@{
        Private=($stat|Measure-Object WorkingSetPrivate -Sum).Sum
        Resident=($stat|Measure-Object WorkingSet -Sum).Sum
        Commit=($stat|Measure-Object PrivateBytes -Sum).Sum
    }
    Start-Sleep -Milliseconds $IntervalMs
}
$final=(Get-Process -Id $ids|Measure-Object CPU -Sum).Sum
$elapsed=$clock.Elapsed.TotalSeconds
[pscustomobject]@{
    Seconds=$elapsed
    Samples=$samples.Count
    Processes=$ids.Count
    MeanMachineCPU=100*($final-$initial)/$elapsed/[Environment]::ProcessorCount
    MeanPrivateMiB=($samples|Measure-Object Private -Average).Average/1MB
    MaxPrivateMiB=($samples|Measure-Object Private -Maximum).Maximum/1MB
    MeanPrivateMB=($samples|Measure-Object Private -Average).Average/1e6
    MaxPrivateMB=($samples|Measure-Object Private -Maximum).Maximum/1e6
    MeanWorkingSetMB=($samples|Measure-Object Resident -Average).Average/1e6
    MeanCommitMB=($samples|Measure-Object Commit -Average).Average/1e6
}

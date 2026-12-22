param([int]$Seconds=300)
$ErrorActionPreference='Stop'
$id=Get-Content "$env:TEMP\RavenotchTests\pid.txt"
$app=Get-Process -Id $id
if($app.ProcessName -ne 'ravenotch'){throw 'Wrong test process'}
$initial=$app.TotalProcessorTime.TotalSeconds
$clock=[Diagnostics.Stopwatch]::StartNew()
$samples=while($clock.Elapsed.TotalSeconds -lt $Seconds){
    $stat=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$id"
    if(!$stat){ throw "Missing performance counter for PID $id" }
    $stat.WorkingSetPrivate/1MB
    Start-Sleep -Seconds 5
}
$app.Refresh()
$elapsed=$clock.Elapsed.TotalSeconds
[pscustomobject]@{
    Seconds=$elapsed
    Samples=$samples.Count
    MeanMachineCPU=100*($app.TotalProcessorTime.TotalSeconds-$initial)/$elapsed/[Environment]::ProcessorCount
    MeanPrivateMiB=($samples|Measure-Object -Average).Average
    MaxPrivateMiB=($samples|Measure-Object -Maximum).Maximum
}

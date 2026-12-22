param([string[]]$Steps = @('open','capture'))
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class RNTest {
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int msg,int w,int l);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out] int[] r);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr CreateWindowEx(uint ex,string cls,string name,uint style,int x,int y,int w,int h,IntPtr parent,IntPtr menu,IntPtr inst,IntPtr data);
 [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool UpdateWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,int flags);
}
'@
$null=[RNTest]::SetProcessDPIAware()
$out=Join-Path $env:TEMP 'RavenotchTests'
$null=New-Item -Force -ItemType Directory $out
foreach($step in $Steps){
    if($step -eq 'launch'){
        $profileDir=Join-Path $out ([Guid]::NewGuid().ToString())
        $null=New-Item -ItemType Directory $profileDir
        $profileDir | Set-Content "$out\profile.txt"
        $start=New-Object Diagnostics.ProcessStartInfo
        $start.FileName="$PSScriptRoot\..\target\release\ravenotch.exe"
        $start.UseShellExecute=$false
        $start.EnvironmentVariables['LOCALAPPDATA']=$profileDir
        $app=[Diagnostics.Process]::Start($start)
        $app.Id | Set-Content "$out\pid.txt"
        Start-Sleep -Milliseconds 1800
    }
    $app=Get-Process -Id (Get-Content "$out\pid.txt")
    if($app.ProcessName -ne "ravenotch"){throw 'Wrong test process'}
    $h=$app.MainWindowHandle
    if(!$h.ToInt64()){throw 'Window not found'}
    $r=New-Object int[] 4
    $null=[RNTest]::GetWindowRect($h,$r)
    $w=$r[2]-$r[0]
    $height=$r[3]-$r[1]
    $scale=[RNTest]::GetDpiForWindow($h)/96
    switch -Regex ($step){
        '^open$' {
            $null=[RNTest]::SetForegroundWindow($h)
            $null=[RNTest]::PostMessage($h,0x8000+45,1,0x202)
        }
        '^close$' { $null=[RNTest]::PostMessage($h,0x10,0,0) }
        '^toggle$' { $null=[RNTest]::PostMessage($h,0x312,1,0) }
        '^tog:(\d+)$' { $null=[RNTest]::PostMessage($h,0x312,1,0); Start-Sleep -Milliseconds ([int]$Matches[1]) }
        '^open:(\d+)$' { $null=[RNTest]::SetForegroundWindow($h); $null=[RNTest]::PostMessage($h,0x8000+45,1,0x202); Start-Sleep -Milliseconds ([int]$Matches[1]) }
        '^text:(.*)$' {
            foreach ($c in $Matches[1].ToUpperInvariant().ToCharArray()) {
                $null=[RNTest]::PostMessage($h,0x100,[int]$c,1)
                $null=[RNTest]::PostMessage($h,0x101,[int]$c,-1073741823)
            }
        }
        '^drag:(\d+),(\d+),(\d+),(\d+)$' {
            $x1=[int]$Matches[1]
            $y1=[int]$Matches[2]
            $x2=[int]$Matches[3]
            $y2=[int]$Matches[4]
            foreach ($i in 0..12) {
                $x=[int](($x1+($x2-$x1)*$i/12)*$scale)
                $y=[int](($y1+($y2-$y1)*$i/12)*$scale)
                $xy=$x+65536*$y
                $null=[RNTest]::SetCursorPos(($r[0]+$x),($r[1]+$y))
                $null=[RNTest]::PostMessage($h,0x200,[int]($i -gt 0),$xy)
                Start-Sleep -Milliseconds 45
                if ($i -eq 0) {
                    $null=[RNTest]::PostMessage($h,0x201,1,$xy)
                    Start-Sleep -Milliseconds 70
                }
            }
            $null=[RNTest]::PostMessage($h,0x202,0,$xy)
        }
        '^(\d+),(\d+)$' {
            $xy=[int]([int]$Matches[1]*$scale)+65536*[int]([int]$Matches[2]*$scale)
            $null=[RNTest]::SetCursorPos($r[0]+($xy -band 65535),$r[1]+($xy -shr 16))
            $null=[RNTest]::PostMessage($h,0x200,0,$xy)
            Start-Sleep -Milliseconds 90
            $null=[RNTest]::PostMessage($h,0x201,1,$xy)
            Start-Sleep -Milliseconds 75
            $null=[RNTest]::PostMessage($h,0x202,0,$xy)
        }
        '^capture(.*)$' {
            $name=$Matches[1]
            $bg=[RNTest]::CreateWindowEx(134217856,'STATIC','',2147483654,$r[0],$r[1],$w,$height,0,0,0,0)
            if(!$bg.ToInt64()){throw 'Could not create test background'}
            try {
            $null=[RNTest]::SetWindowPos($bg,$h,$r[0],$r[1],$w,$height,80)
            $null=[RNTest]::UpdateWindow($bg)
            Start-Sleep -Milliseconds 120
            $bmp=New-Object Drawing.Bitmap($w,$height)
            $g=[Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($r[0],$r[1],0,0,$bmp.Size)
            $bmp.Save("$out\view$name.png",[Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose()
            $g.Dispose()
            } finally {$null=[RNTest]::DestroyWindow($bg)}
            "$out\view$name.png ($w x $height at $($r[0]), $($r[1]))"
        }
    }
    if($step -notmatch '^(tog|open):'){ Start-Sleep -Milliseconds 680 }
}

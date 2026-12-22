$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class RNBounds {
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int key,[Out] int[] bounds,int size);
}
'@
$null=[RNBounds]::SetProcessDPIAware()
$form=New-Object Windows.Forms.Form
try {
    $form.Text="Ravenotch work area test"
    $form.ShowInTaskbar=$false
    $form.WindowState='Maximized'
    $form.Show()
    [Windows.Forms.Application]::DoEvents()
    $bounds=New-Object int[] 4
    $rc=[RNBounds]::DwmGetWindowAttribute($form.Handle,9,$bounds,16)
    [pscustomobject]@{WorkTop=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Top;MaximizedFrameTop=$bounds[1];DwmResult=$rc}
} finally {
    $form.Dispose()
}

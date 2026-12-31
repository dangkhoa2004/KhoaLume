$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class KhoaLayoutInspect {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L,T,R,B; public override string ToString() { return L+","+T+" "+R+","+B; } }
    [StructLayout(LayoutKind.Sequential)] public struct Monitor { public int Size; public Rect Bounds, Work; public uint Flags; }
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc fn, IntPtr data);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint flags);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool GetMonitorInfo(IntPtr h, ref Monitor m);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowRgnBox(IntPtr h, out Rect r);
    [DllImport("user32.dll", EntryPoint="GetWindowLongW")] public static extern int Style(IntPtr h, int index);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder b, int n);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
}
'@
$null = [KhoaLayoutInspect]::SetThreadDpiAwarenessContext([IntPtr](-4))
$rows = [Collections.Generic.List[object]]::new()
$callback = [KhoaLayoutInspect+EnumProc]{
    param($h, $unused)
    if (![KhoaLayoutInspect]::IsWindowVisible($h)) { return $true }
    $processId = 0
    $null = [KhoaLayoutInspect]::GetWindowThreadProcessId($h, [ref]$processId)
    $process = Get-Process -Id $processId -ErrorAction SilentlyContinue
    if (!$process -or $process.ProcessName -notmatch '^(chrome|claude|chatgpt|explorer|khoalume)$') { return $true }
    $title = [Text.StringBuilder]::new(180)
    $null = [KhoaLayoutInspect]::GetWindowText($h, $title, 180)
    if (!$title.Length) { return $true }
    $r = [KhoaLayoutInspect+Rect]::new()
    $region = [KhoaLayoutInspect+Rect]::new()
    $m = [KhoaLayoutInspect+Monitor]::new()
    $m.Size = [Runtime.InteropServices.Marshal]::SizeOf($m)
    $null = [KhoaLayoutInspect]::GetWindowRect($h, [ref]$r)
    $null = [KhoaLayoutInspect]::GetMonitorInfo([KhoaLayoutInspect]::MonitorFromWindow($h, 2), [ref]$m)
    $kind = [KhoaLayoutInspect]::GetWindowRgnBox($h, [ref]$region)
    $rows.Add([pscustomobject]@{ Process=$process.ProcessName; Handle=$h.ToString('X'); Zoom=[KhoaLayoutInspect]::IsZoomed($h); DPI=[KhoaLayoutInspect]::GetDpiForWindow($h); Style=('{0:X8}' -f [KhoaLayoutInspect]::Style($h,-16)); Bounds=$r.ToString(); Work=$m.Work.ToString(); Monitor=$m.Bounds.ToString(); Region="$kind $region"; Title=$title.ToString() })
    return $true
}
$null = [KhoaLayoutInspect]::EnumWindows($callback, [IntPtr]::Zero)
$rows | Format-List

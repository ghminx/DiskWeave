param(
    [Parameter(Mandatory)][string]$Executable,
    [switch]$Regression,
    [switch]$UseZip
)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
namespace DiskWeaveTest {
public static class MixedDpi {
    [StructLayout(LayoutKind.Sequential)] public struct Rect {
        public int Left, Top, Right, Bottom;
        public int Width => Right - Left;
        public int Height => Bottom - Top;
    }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    private delegate bool MonitorCallback(IntPtr handle, IntPtr dc, ref Rect rect, IntPtr state);
    private delegate bool WindowCallback(IntPtr window, IntPtr state);
    [DllImport("user32")] private static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, MonitorCallback callback, IntPtr state);
    [DllImport("user32")] private static extern bool EnumWindows(WindowCallback callback, IntPtr state);
    [DllImport("user32",CharSet=CharSet.Unicode)] private static extern int GetWindowText(IntPtr window, System.Text.StringBuilder title, int count);
    [DllImport("shcore")] private static extern int GetScaleFactorForMonitor(IntPtr monitor, out int scale);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32")] public static extern IntPtr MonitorFromWindow(IntPtr window, uint flags);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] private static extern bool AttachThreadInput(uint from, uint to, bool attach);
    [DllImport("user32")] private static extern bool BringWindowToTop(IntPtr window);
    [DllImport("kernel32")] private static extern uint GetCurrentThreadId();
    [DllImport("user32")] public static extern bool GetCursorPos(out Point point);
    [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] public static extern short GetAsyncKeyState(int key);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32")] private static extern IntPtr GetAncestor(IntPtr window, uint flags);
    [DllImport("user32",CharSet=CharSet.Unicode)] private static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int count);
    [DllImport("user32")] private static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32")] public static extern bool IsZoomed(IntPtr window);
    [DllImport("user32")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32")] private static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] private struct GuiInfo {
        public int Size, Flags;
        public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret;
        public Rect CaretBox;
    }
    [DllImport("user32")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32")] private static extern bool GetGUIThreadInfo(uint tid, ref GuiInfo info);

    public static bool Activate(IntPtr window) {
        if (GetForegroundWindow() == window) return true;
        var current = GetCurrentThreadId();
        var foreground = GetWindowThreadProcessId(GetForegroundWindow(), out uint _);
        bool attached = foreground != 0 && foreground != current && AttachThreadInput(current, foreground, true);
        try {
            BringWindowToTop(window);
            SetForegroundWindow(window);
        } finally {
            if (attached) AttachThreadInput(current, foreground, false);
        }
        Thread.Sleep(120);
        return GetForegroundWindow() == window;
    }

    public sealed class Monitor {
        public IntPtr Handle {get; set;}
        public Rect Bounds {get; set;}
        public int Scale {get; set;}
    }
    public sealed class Sample {
        public uint DPI {get; set;}
        public int Width {get; set;}
        public int Height {get; set;}
        public bool Moving {get; set;}
    }

    public static Rect ReadRect(IntPtr window) {
        if (!GetWindowRect(window, out Rect rect))
            throw new InvalidOperationException("시험 창의 위치를 확인하지 못함");
        return rect;
    }

    public static IntPtr FindWindow(int process) {
        var found = IntPtr.Zero;
        EnumWindows((window, state) => {
            GetWindowThreadProcessId(window, out uint pid);
            if (pid != process || !IsWindowVisible(window)) return true;
            var title = new System.Text.StringBuilder(32);
            GetWindowText(window, title, title.Capacity);
            if (title.ToString() != "DiskWeave") return true;
            found = window;
            return false;
        }, IntPtr.Zero);
        return found;
    }

    private static string Info(IntPtr window) {
        var name = new System.Text.StringBuilder(100);
        GetClassName(window, name, name.Capacity);
        return $"{window}/{name}/visible={IsWindowVisible(window)}";
    }

    public static List<Monitor> Monitors() {
        var result = new List<Monitor>();
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr handle, IntPtr dc, ref Rect rect, IntPtr state) => {
            if (GetScaleFactorForMonitor(handle, out int scale) == 0)
                result.Add(new Monitor {Handle = handle, Bounds = rect, Scale = scale});
            return true;
        }, IntPtr.Zero);
        return result;
    }

    public static Sample[] Drag(IntPtr window, int startX, int startY, int endX, int endY) {
        for (int attempt = 0; attempt < 25 && GetAsyncKeyState(1) < 0; attempt++)
            Thread.Sleep(50);
        if (GetForegroundWindow() != window || GetAsyncKeyState(1) < 0)
            throw new InvalidOperationException("시험 창이 활성 상태인지와 왼쪽 버튼이 놓였는지 확인");
        var hit = WindowFromPoint(new Point {X = startX, Y = startY});
        if (hit != window && GetAncestor(hit, 2) != window)
            throw new InvalidOperationException($"시험 창의 제목줄 또는 모서리를 찾지 못함 ({startX},{startY}, hit={Info(hit)}, expected={Info(window)})");
        GetCursorPos(out Point original);
        var thread = GetWindowThreadProcessId(window, out uint _);
        var gui = new GuiInfo { Size = Marshal.SizeOf<GuiInfo>() };
        var data = new List<Sample>();
        if (!SetCursorPos(startX, startY)) throw new InvalidOperationException("시험용 마우스 위치 확인 실패");
        Thread.Sleep(110);
        hit = WindowFromPoint(new Point {X = startX, Y = startY});
        if (GetForegroundWindow() != window || hit != window && GetAncestor(hit, 2) != window)
            throw new InvalidOperationException("마우스가 시험 창 위에 있지 않음");
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        try {
            var last = new Point {X = startX, Y = startY};
            for (int step = 1; step <= 90; step++) {
                GetCursorPos(out Point current);
                if (GetForegroundWindow() != window)
                    throw new InvalidOperationException("시험 창의 포커스가 다른 창으로 이동해 중지");
                if (Math.Abs(current.X - last.X) > 24 || Math.Abs(current.Y - last.Y) > 24)
                    throw new InvalidOperationException("시험 중 다른 입력을 감지해 중지");
                int x = startX + (endX - startX) * step / 90;
                int y = startY + (endY - startY) * step / 90;
                SetCursorPos(x, y);
                last = new Point {X = x, Y = y};
                for (int observation = 0; observation < (step == 90 ? 12 : 2); observation++) {
                    Thread.Sleep(10);
                    GetWindowRect(window, out Rect rect);
                    bool moving = GetGUIThreadInfo(thread, ref gui) && (gui.Flags & 2) != 0 && gui.MoveSize == window;
                    data.Add(new Sample {DPI = GetDpiForWindow(window), Width = rect.Width,
                        Height = rect.Height, Moving = moving});
                }
            }
        } finally {
            mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
            SetCursorPos(original.X, original.Y);
        }
        return data.ToArray();
    }
}}
'@

$source = (Resolve-Path -LiteralPath $Executable).Path
$fixture = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ('DiskWeave-MixedDpi-'+[guid]::NewGuid().ToString('N')))).FullName
$exe = Join-Path $fixture 'DiskWeave.exe'
$process = $null
$old = [DiskWeaveTest.MixedDpi]::SetThreadDpiAwarenessContext([IntPtr](-4))
$previousForeground = [DiskWeaveTest.MixedDpi]::GetForegroundWindow()
try {
    if ($UseZip) {
        $zip = [IO.Compression.ZipFile]::OpenRead($source)
        try { [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry('DiskWeave.exe'), $exe) }
        finally { $zip.Dispose() }
    } else { Copy-Item -LiteralPath $source -Destination $exe }
    $profile = Join-Path $fixture 'user'
    $preferences = [IO.Directory]::CreateDirectory((Join-Path $profile 'DiskWeave')).FullName
    [IO.File]::WriteAllText((Join-Path $preferences 'preferences.json'),
      '{"version":1,"enabled":false,"stay":false,"shortcut":{"modifiers":3,"key":32},"ui":{"check_updates_on_startup":false}}')
    $info = [Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute = $false
    $info.Environment['LOCALAPPDATA'] = $profile
    $process = [Diagnostics.Process]::Start($info)
    $h = [IntPtr]::Zero
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $h = [DiskWeaveTest.MixedDpi]::FindWindow($process.Id)
        if ($h -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 100 }
    } while ($h -eq [IntPtr]::Zero -and !$process.HasExited -and [DateTime]::UtcNow -lt $deadline)
    if ($h -eq [IntPtr]::Zero) { throw '시험용 DiskWeave 창을 열지 못했습니다' }
    Start-Sleep -Milliseconds 850

    $screens = @([DiskWeaveTest.MixedDpi]::Monitors() | Sort-Object {$_.Bounds.Left})
    $pair = @(for ($i=0; $i -lt $screens.Count-1; $i++) {
        if ($screens[$i].Bounds.Right -eq $screens[$i+1].Bounds.Left -and $screens[$i].Scale -ne $screens[$i+1].Scale) { $i }
    })
    if (!$pair.Count) { throw '나란히 놓인 서로 다른 배율의 화면이 필요합니다' }
    $left = $screens[$pair[0]]
    $right = $screens[$pair[0]+1]
    $y = [Math]::Max($left.Bounds.Top, $right.Bounds.Top) + 150
    $seam = $right.Bounds.Left
    $leftWidth = [int](1280*$left.Scale/100)
    $rightWidth = [int](1280*$right.Scale/100)
    $leftHeight = [int](720*$left.Scale/100)
    $rightHeight = [int](720*$right.Scale/100)
    $widthBand = 12

    function Start-Drag([int]$x,[int]$width,[int]$height,[int]$cursorX,[int]$endX) {
        if (![DiskWeaveTest.MixedDpi]::Activate($h)) { throw '시험 창을 활성화하지 못했습니다' }
        foreach ($attempt in 1..2) {
            if (![DiskWeaveTest.MixedDpi]::SetWindowPos($h,[IntPtr](-1),$x,$y,$width,$height,0x10)) { throw '창 위치 지정 실패' }
            Start-Sleep -Milliseconds 320
        }
        $rect = [DiskWeaveTest.MixedDpi]::ReadRect($h)
        if ($rect.Left -ne $x -or $rect.Top -ne $y) {
            throw "시험의 시작 위치가 올바르지 않습니다. 기대=$x,$y 실제=$($rect.Left),$($rect.Top)"
        }
        [DiskWeaveTest.MixedDpi]::Drag($h,$rect.Left+$cursorX,$rect.Top+35,$endX,$rect.Top+35)
    }

    function Check-Drag($samples,$destination,[int]$allowedTransitions,[string]$route) {
        if (!($samples | Where-Object Moving | Select-Object -First 1)) { throw 'Windows 드래그를 시작하지 못했습니다' }
        $switches = 0
        $previous = $samples[0].DPI
        foreach ($sample in $samples) {
            if ($sample.DPI -ne $previous) { $switches++; $previous=$sample.DPI }
        }
        $after = [DiskWeaveTest.MixedDpi]::ReadRect($h)
        $actualDpi = [DiskWeaveTest.MixedDpi]::GetDpiForWindow($h)
        $minWidth = ($samples.Width | Measure-Object -Minimum).Minimum
        $maxWidth = ($samples.Width | Measure-Object -Maximum).Maximum
        "$route switches=$switches dpi=$actualDpi width=$($after.Width) range=$minWidth..$maxWidth"
        if ($switches -ne $allowedTransitions -or [DiskWeaveTest.MixedDpi]::MonitorFromWindow($h,2) -ne $destination.Handle) {
            throw "$route 창을 한 번 옮겼을 때 배율 전환 횟수 또는 도착 화면이 올바르지 않습니다"
        }
        if ($minWidth -lt [Math]::Min($leftWidth,$rightWidth)-16 -or $maxWidth -gt [Math]::Max($leftWidth,$rightWidth)+16) {
            throw "$route 드래그 중 창이 두 화면의 정상 크기 범위를 벗어났습니다"
        }
        $logicalWidth = $after.Width * 96.0 / $actualDpi
        if ([Math]::Abs($logicalWidth - 1280) -gt $widthBand) { throw "$route 창의 논리 너비가 변했습니다. $logicalWidth" }
    }

    $samples = @(Start-Drag ($seam-$leftWidth-180) $leftWidth $leftHeight ([int]($leftWidth*.59)) ($right.Bounds.Right-410))
    Check-Drag $samples $right 1 '왼쪽 → 오른쪽'
    if ($Regression) {
        $samples = @(Start-Drag ($seam-180) $rightWidth $rightHeight 1130 ($seam-1600))
        Check-Drag $samples $left 1 '오른쪽 → 왼쪽'

        if ($pair[0] -gt 0) {
            $other = $screens[$pair[0]-1]
            if ($other.Scale -eq $left.Scale -and $other.Bounds.Right -eq $left.Bounds.Left) {
                $edge = $left.Bounds.Left
                $samples = @(Start-Drag ($edge-$leftWidth-180) $leftWidth $leftHeight ([int]($leftWidth*.59)) ($edge+1600))
                Check-Drag $samples $left 0 '같은 배율 화면 사이'
            }
        }

        [void][DiskWeaveTest.MixedDpi]::ShowWindow($h,3)
        Start-Sleep -Milliseconds 220
        if (![DiskWeaveTest.MixedDpi]::IsZoomed($h)) { throw '기존 창 최대화 동작이 실패했습니다' }
        [void][DiskWeaveTest.MixedDpi]::ShowWindow($h,9)
        Start-Sleep -Milliseconds 220
        if ([DiskWeaveTest.MixedDpi]::IsZoomed($h)) { throw '기존 창 복원 동작이 실패했습니다' }

        $bounds = $left.Bounds
        $resizeX = $bounds.Left + 220
        $resizeY = $bounds.Top + 150
        if (![DiskWeaveTest.MixedDpi]::SetWindowPos($h,[IntPtr](-1),$resizeX,$resizeY,$leftWidth,$leftHeight,0x10)) {
            throw '모서리 크기 조절의 시작 위치 지정 실패'
        }
        Start-Sleep -Milliseconds 350
        $before = [DiskWeaveTest.MixedDpi]::ReadRect($h)
        $resize = @([DiskWeaveTest.MixedDpi]::Drag($h,$before.Right-5,$before.Bottom-5,$before.Right+110,$before.Bottom+75))
        $after = [DiskWeaveTest.MixedDpi]::ReadRect($h)
        if (!($resize | Where-Object Moving | Select-Object -First 1) -or
            $after.Width -lt $before.Width+90 -or $after.Height -lt $before.Height+60) {
            throw '오른쪽 아래 모서리에서 가로와 세로 크기가 함께 커지지 않았습니다'
        }
        "최대화·복원·모서리 조절 확인. $($before.Width)x$($before.Height) → $($after.Width)x$($after.Height)"
    }
} finally {
    if ($process -and !$process.HasExited) {
        if ($h -ne [IntPtr]::Zero) { [void][DiskWeaveTest.MixedDpi]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero) }
        if (!$process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    if ($previousForeground -ne [IntPtr]::Zero -and [DiskWeaveTest.MixedDpi]::GetForegroundWindow() -ne $previousForeground) {
        [void][DiskWeaveTest.MixedDpi]::Activate($previousForeground)
    }
    [void][DiskWeaveTest.MixedDpi]::SetThreadDpiAwarenessContext($old)
    $actual = (Resolve-Path -LiteralPath $fixture).Path
    $expected = Join-Path ([IO.Path]::GetTempPath()) (Split-Path -Leaf $fixture)
    if ($actual -eq $expected -and (Split-Path -Leaf $actual) -match '^DiskWeave-MixedDpi-[0-9a-f]{32}$' -and
        !(Get-ChildItem -LiteralPath $actual -Recurse -Force | Where-Object {
            ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -or !$_.FullName.StartsWith($actual+'\',[StringComparison]::OrdinalIgnoreCase)
        })) {
        Remove-Item -LiteralPath $actual -Force -Recurse
    }
}

param([int]$fx = -1, [int]$fy = -1, [switch]$MoveOnly, [int]$Key = 0, [int]$Wait = 1500, [switch]$FocusOnly)
# 実機テスト用。Dwarf Fortress にクリックとキーを送る。
#
#   powershell -ExecutionPolicy Bypass -File tools\dfclick.ps1 -fx 585 -fy 292
#   powershell -ExecutionPolicy Bypass -File tools\dfclick.ps1 -Key 27        # Escape
#   powershell -ExecutionPolicy Bypass -File tools\dfclick.ps1 -FocusOnly
#
# fx fy は app_screenshot（computer-use）が返す 1202x832 のフレーム座標。
# クライアント領域の原点はフレームの (1,32) にあるので、そこを引いて ClientToScreen で画面座標にする。
#
# はまりどころ（2026-12-20 に突き止めた）:
#   ・computer-use の全画面制御（request_full_control）が入っていると、DF には何も届かない。
#     先に release_full_control してからこの道具を使う。
#   ・キーは SendInput でないと届かない。keybd_event も PostMessage も DF は読まない（SDL が raw input を使う）。
#   ・SetForegroundWindow だけでは前面にできない。AttachThreadInput で前面スレッドに繋いでから呼ぶ。
#   ・app_screenshot や zoom の直後は、最初のクリックが捨てられることがある。
#     押したいものの手前に、何も起きない場所へのクリックを1回入れると確実。

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class DFC {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref PT p);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint n, INPUT[] inputs, int size);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();

  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr dwExtraInfo; }
  [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr dwExtraInfo; }
  [StructLayout(LayoutKind.Explicit)] public struct UNION {
    [FieldOffset(0)] public MOUSEINPUT mi;
    [FieldOffset(0)] public KEYBDINPUT ki;
  }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public UNION u; }

  public static bool Focus(IntPtr h) {
    IntPtr fg = GetForegroundWindow();
    if (fg == h) return true;
    uint fgT = GetWindowThreadProcessId(fg, IntPtr.Zero);
    uint me  = GetCurrentThreadId();
    AttachThreadInput(fgT, me, true);
    ShowWindow(h, 9);          // SW_RESTORE
    BringWindowToTop(h);
    SetForegroundWindow(h);
    AttachThreadInput(fgT, me, false);
    System.Threading.Thread.Sleep(400);
    return GetForegroundWindow() == h;
  }

  public static uint SendKey(ushort vk, bool down) {
    ushort sc = (ushort)MapVirtualKey(vk, 0);
    INPUT[] a = new INPUT[1];
    a[0].type = 1;                              // INPUT_KEYBOARD
    a[0].u.ki.wVk = vk;
    a[0].u.ki.wScan = sc;
    a[0].u.ki.dwFlags = (uint)(down ? 0 : 2);   // KEYEVENTF_KEYUP
    a[0].u.ki.time = 0;
    a[0].u.ki.dwExtraInfo = IntPtr.Zero;
    return SendInput(1, a, Marshal.SizeOf(typeof(INPUT)));
  }
}
'@

$proc = Get-Process "Dwarf Fortress" -ErrorAction SilentlyContinue
if (-not $proc) { "Dwarf Fortress が起動していません"; return }
$h = $proc.MainWindowHandle
$ok = [DFC]::Focus($h)
if (-not $ok) { "前面にできませんでした" }
Start-Sleep -Milliseconds 300

if ($FocusOnly) { "focus=$ok"; return }

if ($Key -ne 0) {
  $r1 = [DFC]::SendKey([uint16]$Key, $true)
  Start-Sleep -Milliseconds 90
  $r2 = [DFC]::SendKey([uint16]$Key, $false)
  Start-Sleep -Milliseconds $Wait
  "キー $Key を送りました (SendInput down=$r1 up=$r2, focus=$ok)"
  return
}

$p = New-Object DFC+PT
$p.X = $fx - 1
$p.Y = $fy - 32
[void][DFC]::ClientToScreen($h, [ref]$p)
[void][DFC]::SetCursorPos($p.X, $p.Y - 10)
Start-Sleep -Milliseconds 150
[void][DFC]::SetCursorPos($p.X, $p.Y)
Start-Sleep -Milliseconds 350
if (-not $MoveOnly) {
  [DFC]::mouse_event(0x02, 0, 0, 0, [UIntPtr]::Zero)   # LEFTDOWN
  Start-Sleep -Milliseconds 90
  [DFC]::mouse_event(0x04, 0, 0, 0, [UIntPtr]::Zero)   # LEFTUP
}
Start-Sleep -Milliseconds $Wait
"frame($fx,$fy) -> screen($($p.X),$($p.Y)) focus=$ok"

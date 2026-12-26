$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class U {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static IntPtr At(int x, int y) { P p; p.x = x; p.y = y; return GetAncestor(WindowFromPoint(p), 2); }
  public static string Cls(IntPtr h) { var s = new StringBuilder(64); GetClassName(h, s, 64); return s.ToString(); }
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  public static IntPtr Main(uint pid) { IntPtr best = IntPtr.Zero; long a = 0; EnumWindows((h, l) => { uint q; GetWindowThreadProcessId(h, out q); R r; GetWindowRect(h, out r); long z = (long)(r.r - r.l) * (r.b - r.t); if (q == pid && IsWindowVisible(h) && z > a) { a = z; best = h; } return true; }, IntPtr.Zero); return best; }
  public static string Z() { var s = new StringBuilder(); EnumWindows((h, l) => { if (IsWindowVisible(h)) { R r; GetWindowRect(h, out r); if (r.r - r.l > 300 && r.b - r.t > 200) s.Append(Cls(h) + ((GetWindowLong(h, -20) & 8) != 0 ? "(top) " : " ")); } return true; }, IntPtr.Zero); return s.ToString(); }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2,0,0,0,UIntPtr.Zero); mouse_event(4,0,0,0,UIntPtr.Zero); }
  public static void WinD() { keybd_event(0x5B,0,0,UIntPtr.Zero); keybd_event(0x44,0,0,UIntPtr.Zero); keybd_event(0x44,0,2,UIntPtr.Zero); keybd_event(0x5B,0,2,UIntPtr.Zero); }
}
'@
[void][U]::SetProcessDPIAware()
$script:bad = 0
function Check($name, $ok) { Write-Output "DESK $(if ($ok) {'PASS'} else {'FAIL'}) $name"; if (-not $ok) { $script:bad++ } }
python -c "import sqlite3,os; c=sqlite3.connect(os.path.join(os.environ['WORKDESK_DATA_DIR'],'workdesk.sqlite')); c.execute('insert or replace into kv(key,value) values(?,?)',('desktopMode','true')); c.commit()"
$exe = "$env:LOCALAPPDATA\MyDesktop Ultra\my-workdesk.exe"
$env:WORKDESK_DESK_LOG = "$env:RUNNER_TEMP\desk.log"
$p = Start-Process $exe -ArgumentList '--minimized' -PassThru
Start-Sleep 12
$me = [U]::Main($p.Id)
$wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$r = New-Object U+R; [void][U]::GetWindowRect($me, [ref]$r)
Write-Output "DESK explorer=$([bool](Get-Process explorer -ErrorAction SilentlyContinue)) work=$wa z=$([U]::Z()) class=$([U]::Cls($me)) rect=$($r.l),$($r.t),$($r.r),$($r.b)"
Check 'fills the work area' ($r.l -eq $wa.Left -and $r.t -eq $wa.Top -and $r.r -eq $wa.Right -and $r.b -eq $wa.Bottom)
# a plain window from another process stands in for "any other app"
$other = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-Command',"Add-Type -AssemblyName System.Windows.Forms; `$f=New-Object Windows.Forms.Form; `$f.Text='OtherApp'; `$f.StartPosition='Manual'; `$f.SetBounds(200,200,400,300); `$f.Add_Shown({`$f.WindowState='Normal';`$f.Activate()}); [Windows.Forms.Application]::Run(`$f)"
Start-Sleep 6
$o = [U]::At(400, 350)
Check "other app opens on top (class $([U]::Cls($o)))" ($o -ne $me -and [U]::Cls($o) -like 'WindowsForms*')
$ex = $wa.Right - 60; $ey = $wa.Bottom - 20
Check 'WorkDesk is visible around it' ([U]::At($ex, $ey) -eq $me)
[U]::Click($ex, $ey); Start-Sleep 2
Check 'clicking WorkDesk keeps the other app on top' ([U]::At(400, 350) -eq $o)
foreach ($way in 'ToggleDesktop', 'Win+D') {
  if ($way -eq 'Win+D') { [U]::WinD() } else { (New-Object -ComObject Shell.Application).ToggleDesktop() }
  Start-Sleep 3
  $h = [U]::At(400, 350)
  Write-Output "DESK after ${way}: top=$([U]::Cls($h)) fg=$([U]::Cls([U]::GetForegroundWindow())) otherMin=$([U]::IsIconic($o)) meMin=$([U]::IsIconic($me)) z=$([U]::Z())"
  Check "$way shows WorkDesk" ($h -eq $me)
  [void][U]::ShowWindow($o, 9); [void][U]::SetForegroundWindow($o); Start-Sleep 3
  Check "other app comes back on top after $way" ([U]::At(400, 350) -eq $o)
}
if (Test-Path $env:WORKDESK_DESK_LOG) { Get-Content $env:WORKDESK_DESK_LOG | Select-Object -First 40 | ForEach-Object { "DESK log $_" } } else { 'DESK log empty' }
Stop-Process -Id $other.Id, $p.Id -Force
if ($script:bad) { throw "$script:bad desktop mode checks failed" }

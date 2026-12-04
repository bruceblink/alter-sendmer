param([Parameter(Mandatory = $true)][string]$EvidenceDirectory)

# A local stdin/stdout driver for test-desktop-native.py. It operates the real
# Windows accessibility tree and common file dialogs. No application bridge is used.
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class NativeAcceptanceWin {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref Point p);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref Point p);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int d, uint f);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint message, IntPtr w, IntPtr l);
    public static void Click(IntPtr h, int x, int y) {
        var p = new Point { X = x, Y = y }; ScreenToClient(h, ref p);
        var l = (IntPtr)((p.X & 65535) | ((p.Y & 65535) << 16));
        SendMessage(h, 0x0200, IntPtr.Zero, l);
        SendMessage(h, 0x0201, (IntPtr)1, l);
        SendMessage(h, 0x0202, IntPtr.Zero, l);
    }
    public static void Wheel(IntPtr h, int x, int y, int delta) {
        SendMessage(h, 0x020A, (IntPtr)(delta << 16), (IntPtr)((x & 65535) | ((y & 65535) << 16)));
    }
}
public static class NativeAcceptanceDisplay {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Mode {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string DeviceName;
        public ushort SpecVersion, DriverVersion, Size, DriverExtra;
        public uint Fields;
        public int PositionX, PositionY;
        public uint DisplayOrientation, DisplayFixedOutput;
        public short Color, Duplex, YResolution, TTOption, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string FormName;
        public ushort LogPixels;
        public uint BitsPerPel, PelsWidth, PelsHeight, DisplayFlags, DisplayFrequency;
        public uint ICMMethod, ICMIntent, MediaType, DitherType, Reserved1, Reserved2, PanningWidth, PanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool EnumDisplaySettings(string device, int index, ref Mode mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int ChangeDisplaySettings(ref Mode mode, uint flags);
    public static Mode Current() {
        var mode = new Mode { Size = (ushort)Marshal.SizeOf(typeof(Mode)) };
        if (!EnumDisplaySettings(null, -1, ref mode)) throw new InvalidOperationException("Cannot read the active display mode.");
        return mode;
    }
    public static Mode[] Supported() {
        var modes = new System.Collections.Generic.List<Mode>();
        for (int index = 0; index < 4096; index++) {
            var mode = new Mode { Size = (ushort)Marshal.SizeOf(typeof(Mode)) };
            if (!EnumDisplaySettings(null, index, ref mode)) break;
            modes.Add(mode);
        }
        return modes.ToArray();
    }
    public static int Apply(Mode mode, bool test) {
        mode.DriverExtra = 0;
        mode.Fields = 0x007c0000; // bits/pixel, width, height, display flags, frequency
        return ChangeDisplaySettings(ref mode, test ? 2u : 0u);
    }
}
'@
[void][NativeAcceptanceWin]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') { throw 'Windows native driver requires -Sta.' }
if (-not [Environment]::UserInteractive) { throw 'Windows native driver requires an interactive desktop.' }
$originalClipboard = [Windows.Forms.Clipboard]::GetDataObject()
$script:handle = [IntPtr]::Zero
$script:targetProcess = $null
$script:mainWindows = @{}
$script:originalDisplayMode = [NativeAcceptanceDisplay]::Current()
$script:displayChanged = $false
$script:displayEvidence = [ordered]@{
    method = 'EnumDisplaySettings / ChangeDisplaySettings; temporary mode, no registry update'
    original = $script:originalDisplayMode; changes = @(); restored = $null
}

function Installed-FontEvidence {
    $collection = [Drawing.Text.InstalledFontCollection]::new()
    try {
        $families = @()
        foreach ($family in $collection.Families) {
            try {
                $families += [ordered]@{
                    family = $family.Name
                    Regular = $family.IsStyleAvailable([Drawing.FontStyle]::Regular)
                    Bold = $family.IsStyleAvailable([Drawing.FontStyle]::Bold)
                    Italic = $family.IsStyleAvailable([Drawing.FontStyle]::Italic)
                    BoldItalic = $family.IsStyleAvailable([Drawing.FontStyle]::Bold -bor [Drawing.FontStyle]::Italic)
                }
            } finally { $family.Dispose() }
        }
        return @($families | Sort-Object { $_.family })
    } finally { $collection.Dispose() }
}

function Write-DisplayEvidence {
    $script:displayEvidence.current = [NativeAcceptanceDisplay]::Current()
    $script:displayEvidence | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 (Join-Path $EvidenceDirectory 'windows-display.json')
}

function Display-Bounds {
    return [Drawing.Rectangle]::new([NativeAcceptanceWin]::GetSystemMetrics(76), [NativeAcceptanceWin]::GetSystemMetrics(77),
        [NativeAcceptanceWin]::GetSystemMetrics(78), [NativeAcceptanceWin]::GetSystemMetrics(79))
}

function Ensure-DisplaySize([int]$Width, [int]$Height) {
    $bounds = Display-Bounds
    if ($bounds.Width -ge $Width -and $bounds.Height -ge $Height) { return }
    $supported = @([NativeAcceptanceDisplay]::Supported())
    $script:displayEvidence.supported_sizes = @($supported | ForEach-Object { "$($_.PelsWidth)x$($_.PelsHeight)@$($_.DisplayFrequency)" } | Sort-Object -Unique)
    $candidates = @($supported | Where-Object {
        $_.PelsWidth -ge $Width -and $_.PelsHeight -ge $Height -and $_.BitsPerPel -ge 32
    } | Sort-Object @{ Expression = { [long]$_.PelsWidth * $_.PelsHeight } }, @{ Expression = { -[int]$_.DisplayFrequency } })
    foreach ($mode in $candidates) {
        $tested = [NativeAcceptanceDisplay]::Apply($mode, $true)
        if ($tested -ne 0) { continue }
        $applied = [NativeAcceptanceDisplay]::Apply($mode, $false)
        $script:displayEvidence.changes += @{ requested = $mode; result = $applied; at_utc = [DateTime]::UtcNow.ToString('o') }
        if ($applied -eq 0) {
            $script:displayChanged = $true
            Start-Sleep -Milliseconds 400
            $bounds = Display-Bounds
            Write-DisplayEvidence
            if ($bounds.Width -ge $Width -and $bounds.Height -ge $Height) { return }
        }
    }
    Write-DisplayEvidence
    throw "No real supported display mode can contain the requested ${Width}x${Height} native client. Inspect windows-display.json."
}

function Roots {
    $condition = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ProcessIdProperty, $script:targetProcess.Id)
    return [Windows.Automation.AutomationElement]::RootElement.FindAll(
        [Windows.Automation.TreeScope]::Children, $condition)
}

function Main-Window {
    $targetPid = $script:targetProcess.Id
    if ($script:mainWindows.ContainsKey($targetPid)) {
        $cached = [IntPtr]$script:mainWindows[$targetPid]
        $ownerPid = [uint32]0
        [void][NativeAcceptanceWin]::GetWindowThreadProcessId($cached, [ref]$ownerPid)
        if ([NativeAcceptanceWin]::IsWindow($cached) -and $ownerPid -eq $targetPid) { return $cached }
        $script:mainWindows.Remove($targetPid)
    }
    foreach ($root in (Roots)) {
        if ($root.Current.Name -eq 'AlterSendmer' -and $root.Current.ControlType -eq [Windows.Automation.ControlType]::Window -and $root.Current.NativeWindowHandle) {
            $handle = [IntPtr]$root.Current.NativeWindowHandle
            $script:mainWindows[$targetPid] = $handle
            return $handle
        }
    }
    throw 'The native PID has no accessible AlterSendmer main window.'
}

function Elements($Root) {
    return $Root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
}

function Matches($Element, $Match) {
    $current = $Element.Current
    if ($Match.role -and $current.ControlType.ProgrammaticName -ne ('ControlType.' + $Match.role)) { return $false }
    if ($Match.name -and $current.Name -ne $Match.name) { return $false }
    if ($Match.contains -and -not $current.Name.Contains([string]$Match.contains)) { return $false }
    if ($Match.control) {
        $pattern = $null
        $supported = switch ($Match.control) {
            'toggle' { $Element.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern) }
            'choice' { $current.ControlType -eq [Windows.Automation.ControlType]::ComboBox -and ($Element.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern) -or $Element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) }
            'option' { $Element.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern) -or $Element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern) }
        }
        if (-not $supported) { return $false }
    }
    return [bool](($Match.id -and $current.AutomationId -eq $Match.id) -or $Match.name -or $Match.contains)
}

function Find-Visible($Match, $Within = $null) {
    $roots = if ($null -ne $Within) { @($Within) } else { @(Roots) }
    $matches = @()
    foreach ($root in $roots) {
        foreach ($element in (Elements $root)) {
            if (($Match.include_offscreen -or -not $element.Current.IsOffscreen) -and (Matches $element $Match)) { $matches += $element }
        }
    }
    if ($Match.id) {
        $identified = @($matches | Where-Object { $_.Current.AutomationId -eq $Match.id })
        if ($identified.Count) { $matches = $identified }
    }
    if ($matches.Count) {
        $index = if ($null -ne $Match.occurrence) { [int]$Match.occurrence } else { 0 }
        return $matches[$index]
    }
    return $null
}

function Scroll-Main([int]$Delta) {
    $rect = [NativeAcceptanceWin+Rect]::new()
    [void][NativeAcceptanceWin]::GetWindowRect($script:handle, [ref]$rect)
    # The pointer is placed in the observed workspace, never at a guessed button.
    [NativeAcceptanceWin]::Wheel($script:handle,
        $rect.Left + [int](($rect.Right - $rect.Left) * 0.75),
        $rect.Top + [int](($rect.Bottom - $rect.Top) * 0.5), $Delta)
}

function Find-Control($Match, [bool]$Scroll = $true) {
    $found = Find-Visible $Match
    if ($null -ne $found -or -not $Scroll) { return $found }
    Scroll-Main 12000
    for ($step = 0; $step -lt 40; $step++) {
        Start-Sleep -Milliseconds 70
        $found = Find-Visible $Match
        if ($null -ne $found) { return $found }
        Scroll-Main -240
    }
    return $null
}

function Required-Control($Match, [bool]$Scroll = $true) {
    $control = Find-Control $Match $Scroll
    if ($null -eq $control) { throw "Native control unavailable: $($Match | ConvertTo-Json -Compress)" }
    return $control
}

function Positioned-Choice($Match) {
    $control = Required-Control $Match
    $client = [NativeAcceptanceWin+Rect]::new()
    $origin = [NativeAcceptanceWin+Point]::new()
    if (-not [NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client) -or
        -not [NativeAcceptanceWin]::ClientToScreen($script:handle, [ref]$origin)) {
        throw 'The real native client bounds are unavailable for choice positioning.'
    }
    $width = $client.Right - $client.Left; $height = $client.Bottom - $client.Top
    $middle = $origin.Y + $height / 2
    for ($step = 0; $step -lt 20; $step++) {
        $bounds = $control.Current.BoundingRectangle
        if ($bounds.IsEmpty -or $bounds.Width -le 0 -or $bounds.Height -le 0) { throw 'The native choice has no real bounding rectangle.' }
        $center = $bounds.Y + $bounds.Height / 2
        $contained = $bounds.Left -ge $origin.X -and $bounds.Top -ge $origin.Y -and
            $bounds.Right -le ($origin.X + $width) -and $bounds.Bottom -le ($origin.Y + $height)
        if ($contained -and [Math]::Abs($center - $middle) -le $height * 0.15) { return $control }
        # Use real wheel events in the observed workspace. A partially visible
        # anchor must not open a popup beyond the native client edge.
        $delta = if ($center -gt $middle) { -120 } else { 120 }
        Scroll-Main $delta
        Start-Sleep -Milliseconds 80
        $control = Required-Control $Match $false
    }
    throw 'The native choice could not be placed fully inside the middle of the client viewport.'
}

function Activate($Control) {
    if (-not $Control.Current.IsEnabled) { throw 'The requested native control is disabled.' }
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
    } elseif ($Control.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
        $pattern.Select()
    } elseif ($Control.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
        $pattern.Expand()
    } else {
        $bounds = $Control.Current.BoundingRectangle
        if ($bounds.IsEmpty -or $bounds.Width -le 0 -or $bounds.Height -le 0) { throw 'The control has no clickable native bounds.' }
        $native = $Control.Current.NativeWindowHandle
        $handle = if ($native) { [IntPtr]$native } else { $script:handle }
        [NativeAcceptanceWin]::Click($handle, [int]($bounds.X + $bounds.Width / 2), [int]($bounds.Y + $bounds.Height / 2))
    }
}

function Read-Value($Control) {
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { return $pattern.Current.Value }
    if ($Control.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$pattern)) { return $pattern.DocumentRange.GetText(-1) }
    throw 'The native control exposes neither ValuePattern nor TextPattern; its accessible Name is not its input value.'
}

function Summary($Control) {
    $current = $Control.Current
    $result = [ordered]@{
        name = $current.Name; id = $current.AutomationId
        role = $current.ControlType.ProgrammaticName.Replace('ControlType.', '')
        enabled = $current.IsEnabled; offscreen = $current.IsOffscreen
        focused = $current.HasKeyboardFocus; process_id = $current.ProcessId
        native_window_handle = $current.NativeWindowHandle
    }
    $bounds = $current.BoundingRectangle
    if (-not $bounds.IsEmpty) { $result.bounds = @{ x = $bounds.X; y = $bounds.Y; width = $bounds.Width; height = $bounds.Height } }
    $patterns = [ordered]@{
        Invoke = [Windows.Automation.InvokePattern]::Pattern
        SelectionItem = [Windows.Automation.SelectionItemPattern]::Pattern
        ExpandCollapse = [Windows.Automation.ExpandCollapsePattern]::Pattern
        Toggle = [Windows.Automation.TogglePattern]::Pattern
    }
    $actionPatterns = @()
    foreach ($name in $patterns.Keys) {
        $available = $null
        if ($Control.TryGetCurrentPattern($patterns[$name], [ref]$available)) { $actionPatterns += $name }
    }
    $result.raw_enabled = $current.IsEnabled
    $result.action_count = $actionPatterns.Count
    $result.action_patterns = $actionPatterns
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
        $result.selected = $pattern.Current.IsSelected
    }
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
        $result.checked = $pattern.Current.ToggleState -eq [Windows.Automation.ToggleState]::On
    }
    return $result
}

function Edit-Identity($Control) {
    $current = $Control.Current
    if ($current.ControlType -ne [Windows.Automation.ControlType]::Edit -or
        $current.ProcessId -ne $script:targetProcess.Id) {
        throw 'The native edit does not belong to the target process.'
    }
    $native = [IntPtr]$current.NativeWindowHandle
    $owner = if ($native -ne [IntPtr]::Zero) { [NativeAcceptanceWin]::GetAncestor($native, 2) } else { $script:handle }
    if ($native -eq [IntPtr]::Zero -and -not $current.AutomationId) {
        throw 'The virtual native edit has no stable AutomationId.'
    }
    return @{
        processId = $current.ProcessId; id = $current.AutomationId
        native = $native; owner = $owner
    }
}

function Focused-Edit($Identity) {
    # AccessKit may replace a UIA provider object during a focus or input
    # update. Obtain the focused element from UIA again, not the old object.
    $deadline = [DateTime]::UtcNow.AddSeconds(2)
    while ([DateTime]::UtcNow -lt $deadline) {
        try {
            if ([NativeAcceptanceWin]::GetForegroundWindow() -ne $Identity.owner) {
                Start-Sleep -Milliseconds 40
                continue
            }
            $focused = [Windows.Automation.AutomationElement]::FocusedElement
            # Some UIA providers expose the focused virtual node only in
            # their refreshed subtree. Accept it only with the same exact ID,
            # process, live focus and owner checks below.
            if ($Identity.native -eq [IntPtr]::Zero -and
                ($null -eq $focused -or $focused.Current.AutomationId -cne $Identity.id)) {
                $condition = [Windows.Automation.PropertyCondition]::new(
                    [Windows.Automation.AutomationElement]::AutomationIdProperty, $Identity.id)
                $main = [Windows.Automation.AutomationElement]::FromHandle($Identity.owner)
                $matches = @($main.FindAll([Windows.Automation.TreeScope]::Descendants, $condition) |
                    Where-Object { $_.Current.HasKeyboardFocus -and $_.Current.ProcessId -eq $Identity.processId })
                if ($matches.Count -eq 1) { $focused = $matches[0] }
            }
            if ($null -ne $focused) {
                $current = $focused.Current
                if ($current.ProcessId -eq $Identity.processId -and
                    $current.ControlType -eq [Windows.Automation.ControlType]::Edit -and
                    $current.HasKeyboardFocus -and
                    $current.AutomationId -ceq $Identity.id -and
                    ([IntPtr]$current.NativeWindowHandle) -eq $Identity.native) {
                    # A native picker field has a distinct HWND; a virtual
                    # NSH field must still belong to the target main window.
                    $owner = if ($Identity.native -ne [IntPtr]::Zero) {
                        [NativeAcceptanceWin]::GetAncestor($Identity.native, 2)
                    } else {
                        $ancestor = $focused
                        while ($null -ne $ancestor -and $ancestor.Current.NativeWindowHandle -eq 0) {
                            $ancestor = [Windows.Automation.TreeWalker]::RawViewWalker.GetParent($ancestor)
                        }
                        if ($null -ne $ancestor) {
                            [NativeAcceptanceWin]::GetAncestor([IntPtr]$ancestor.Current.NativeWindowHandle, 2)
                        } else { [IntPtr]::Zero }
                    }
                    if ($owner -eq $Identity.owner) { return $focused }
                }
            }
        } catch [Windows.Automation.ElementNotAvailableException] {
            # Retry only the read. Never replay a paste or other mutation.
        }
        Start-Sleep -Milliseconds 40
    }
    throw 'The requested native edit did not retain verified keyboard focus.'
}

function Edit-Text($Control, [string]$Value, [bool]$VerifyAccepted) {
    $clipboardBefore = [Windows.Forms.Clipboard]::GetDataObject()
    $hadUnicodeText = [Windows.Forms.Clipboard]::ContainsText([Windows.Forms.TextDataFormat]::UnicodeText)
    $unicodeTextBefore = if ($hadUnicodeText) { [Windows.Forms.Clipboard]::GetText([Windows.Forms.TextDataFormat]::UnicodeText) } else { $null }
    try {
        $identity = Edit-Identity $Control
        [void][NativeAcceptanceWin]::SetForegroundWindow($identity.owner)
        $Control.SetFocus()
        $null = Focused-Edit $identity
        # NSH's UIA string ValuePattern can expose a setter without delivering
        # an input event. Use the same keyboard path as a desktop user.
        if ($Value.Length) {
            [Windows.Forms.Clipboard]::SetText($Value)
            [Windows.Forms.SendKeys]::SendWait('^a^v')
        } else {
            [Windows.Forms.SendKeys]::SendWait('^a{BACKSPACE}')
        }
        # Preserve the paste source for a bounded interval. Rejection and
        # clearing probes delegate their outcome to explicit case assertions.
        $settle = [DateTime]::UtcNow.AddSeconds(1)
        while ([DateTime]::UtcNow -lt $settle) {
            $null = Focused-Edit $identity
            Start-Sleep -Milliseconds 40
        }
        if ($VerifyAccepted) {
            $confirmed = $false
            $deadline = [DateTime]::UtcNow.AddSeconds(3)
            while ([DateTime]::UtcNow -lt $deadline) {
                $live = Focused-Edit $identity
                try {
                    $observed = [string](Read-Value $live)
                } catch [Windows.Automation.ElementNotAvailableException] {
                    Start-Sleep -Milliseconds 40
                    continue
                }
                $null = Focused-Edit $identity
                if ($observed -ceq $Value) {
                    $confirmed = $true
                    break
                }
                Start-Sleep -Milliseconds 40
            }
            if (-not $confirmed) { throw 'The complete native input value did not match the requested accepted edit.' }
        }
    } finally {
        if ($null -eq $clipboardBefore) { [Windows.Forms.Clipboard]::Clear() }
        else { [Windows.Forms.Clipboard]::SetDataObject($clipboardBefore, $true) }
        $hasUnicodeText = [Windows.Forms.Clipboard]::ContainsText([Windows.Forms.TextDataFormat]::UnicodeText)
        if ($hasUnicodeText -ne $hadUnicodeText) { throw 'The previous clipboard UnicodeText presence was not restored.' }
        if ($hadUnicodeText -and [Windows.Forms.Clipboard]::GetText([Windows.Forms.TextDataFormat]::UnicodeText) -cne $unicodeTextBefore) {
            throw 'The previous clipboard UnicodeText content was not restored.'
        }
    }
    $mechanism = if ($Value.Length) { 'Native Ctrl+A / clipboard paste' } else { 'Native Ctrl+A / BackSpace' }
    $result = @{
        dispatched = $true; focus_confirmed = $true; clipboard_restored = $true
        clipboard_restore_verified = 'UnicodeText content or its absence'
        other_clipboard_formats_verified = $false; input_mechanism = $mechanism
    }
    if ($VerifyAccepted) {
        $result.accepted = $true
        $result.exact_native_value_confirmed = $true
        $result.confirmed_utf8_bytes = [Text.Encoding]::UTF8.GetByteCount($Value)
    } else {
        $result.accepted = $null; $result.confirmed_value = $null
        $result.verification_delegated = $true; $result.bounded_settle_ms = 1000
    }
    return $result
}

function Set-Text($Control, [string]$Value) {
    return (Edit-Text $Control $Value $true)
}

function Dialog($Request) {
    $dialog = $null
    $deadline = [DateTime]::UtcNow.AddSeconds(12)
    while ([DateTime]::UtcNow -lt $deadline) {
        foreach ($root in (Roots)) {
            # Owned common dialogs can be UIA descendants of the application
            # window, rather than direct children of the desktop root.
            $windowCondition = [Windows.Automation.PropertyCondition]::new(
                [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Window)
            $candidates = @($root) + @($root.FindAll([Windows.Automation.TreeScope]::Descendants, $windowCondition))
            foreach ($candidate in $candidates) {
                $current = $candidate.Current
                $handle = [IntPtr]$current.NativeWindowHandle
                $ownerPid = [uint32]0
                [void][NativeAcceptanceWin]::GetWindowThreadProcessId($handle, [ref]$ownerPid)
                if ($current.ControlType -eq [Windows.Automation.ControlType]::Window -and
                    $handle -ne [IntPtr]::Zero -and $handle -ne $script:handle -and
                    [NativeAcceptanceWin]::IsWindow($handle) -and $ownerPid -eq $script:targetProcess.Id -and
                    $current.ProcessId -eq $script:targetProcess.Id -and -not $current.IsOffscreen) {
                    $dialog = $candidate; break
                }
            }
            if ($null -ne $dialog) { break }
        }
        if ($null -ne $dialog) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($null -eq $dialog) { throw 'A real Windows file picker did not appear.' }
    [void][NativeAcceptanceWin]::SetForegroundWindow([IntPtr]$dialog.Current.NativeWindowHandle)
    $path = [IO.Path]::GetFullPath([string]$Request.path)
    if ($Request.kind -eq 'directory') {
        [Windows.Forms.SendKeys]::SendWait('%d')
        Start-Sleep -Milliseconds 100
        $address = [Windows.Automation.AutomationElement]::FocusedElement
        if ($address.Current.ControlType -ne [Windows.Automation.ControlType]::Edit) { throw 'The native folder picker address field did not accept focus.' }
        $null = Set-Text $address $path
        [Windows.Forms.SendKeys]::SendWait('{ENTER}')
        Start-Sleep -Milliseconds 300
    } else {
        $entry = Find-Visible ([pscustomobject]@{ id = '1001'; name = 'File name:'; role = 'Edit' }) $dialog
        if ($null -eq $entry) {
            [Windows.Forms.SendKeys]::SendWait('%n')
            Start-Sleep -Milliseconds 100
            $entry = [Windows.Automation.AutomationElement]::FocusedElement
            if ($entry.Current.ControlType -ne [Windows.Automation.ControlType]::Edit) { throw 'The native file picker filename field is unavailable.' }
        }
        $null = Set-Text $entry $path
    }
    $accept = $null
    foreach ($name in @([string]$Request.accept, 'Open', 'Select Folder', 'Select folder')) {
        if (-not $name) { continue }
        $accept = Find-Visible ([pscustomobject]@{ name = $name; role = 'Button' }) $dialog
        if ($null -ne $accept) { break }
    }
    if ($null -eq $accept) { throw 'The native file picker acceptance button is unavailable.' }
    $title = $dialog.Current.Name
    $dialogHandle = $dialog.Current.NativeWindowHandle
    Activate $accept
    return @{ title = $title; kind = $Request.kind; mechanism = 'Windows common item dialog / UI Automation'; native_window_handle = $dialogHandle; process_id = $script:targetProcess.Id; discovery = 'PID-validated root or descendant Window, distinct from cached main HWND' }
}

function Capture([string]$Path) {
    [void][NativeAcceptanceWin]::ShowWindow($script:handle, 9)
    [void][NativeAcceptanceWin]::SetForegroundWindow($script:handle)
    Start-Sleep -Milliseconds 250
    $outer = [NativeAcceptanceWin+Rect]::new(); $client = [NativeAcceptanceWin+Rect]::new()
    $origin = [NativeAcceptanceWin+Point]::new()
    [void][NativeAcceptanceWin]::GetWindowRect($script:handle, [ref]$outer)
    [void][NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client)
    [void][NativeAcceptanceWin]::ClientToScreen($script:handle, [ref]$origin)
    $width = $client.Right - $client.Left; $height = $client.Bottom - $client.Top
    $bitmap = [Drawing.Bitmap]::new($outer.Right - $outer.Left, $outer.Bottom - $outer.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $cropped = $null
    try {
        $dc = $graphics.GetHdc()
        try { $printed = [NativeAcceptanceWin]::PrintWindow($script:handle, $dc, 2) }
        finally { $graphics.ReleaseHdc($dc) }
        $crop = [Drawing.Rectangle]::new($origin.X - $outer.Left, $origin.Y - $outer.Top, $width, $height)
        $cropped = $bitmap.Clone($crop, $bitmap.PixelFormat)
        $colors = [Collections.Generic.HashSet[int]]::new()
        for ($y = 20; $y -lt $height - 20; $y += 19) {
            for ($x = 20; $x -lt $width - 20; $x += 19) { [void]$colors.Add($cropped.GetPixel($x, $y).ToArgb()) }
        }
        if (-not $printed -or $colors.Count -lt 8) { throw 'The native GPU client capture is blank or unavailable.' }
        $cropped.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
        return @{
            method = 'PrintWindow, cropped to GetClientRect / ClientToScreen'
            client = @{ width = $width; height = $height; screen_x = $origin.X; screen_y = $origin.Y }
            outer = @{ x = $outer.Left; y = $outer.Top; width = $bitmap.Width; height = $bitmap.Height }
            crop_origin = @{ x = $crop.X; y = $crop.Y }; dpi = [NativeAcceptanceWin]::GetDpiForWindow($script:handle)
            display = @{ bounds = (Display-Bounds); mode = [NativeAcceptanceDisplay]::Current() }
            sampled_colors = $colors.Count
        }
    } finally {
        if ($null -ne $cropped) { $cropped.Dispose() }
        $graphics.Dispose(); $bitmap.Dispose()
    }
}

function Dispatch($Request) {
    if ($Request.op -eq 'clipboard_read') { return [Windows.Forms.Clipboard]::GetText() }
    if ($Request.op -eq 'clipboard_write') { [Windows.Forms.Clipboard]::SetText([string]$Request.value); return $true }
    $script:targetProcess = Get-Process -Id ([int]$Request.pid)
    $script:targetProcess.Refresh()
    $script:handle = Main-Window
    switch ($Request.op) {
        'tree' {
            $items = @()
            foreach ($root in (Roots)) {
                foreach ($element in (Elements $root)) {
                    $item = Summary $element
                    if ($item.name.Length -gt 100) { $item.name = '[long native text redacted]' }
                    $items += $item
                    if ($items.Count -ge 500) { break }
                }
            }
            return $items
        }
        'find' { $control = Find-Control $Request.match ([bool]$Request.scroll); if ($null -eq $control) { return $null }; return (Summary $control) }
        'activate' { Activate (Required-Control $Request.match); return $true }
        'value' { return (Read-Value (Required-Control $Request.match)) }
        'inspect_empty_edit' {
            if ($Request.match.id -ne 'receive-ticket' -or -not $Request.disabled_match) { throw 'The empty-input inspection is restricted to receive-ticket and its receive action.' }
            $control = Required-Control $Request.match
            $value = [string](Read-Value $control)
            $primary = Required-Control $Request.disabled_match
            if ($value.Length -eq 0 -and $primary.Current.IsEnabled) { throw 'The empty native receive input has an enabled receive action.' }
            return @{ empty = $value.Length -eq 0; original_utf8_bytes = [Text.Encoding]::UTF8.GetByteCount($value); mechanism = 'Native UI Automation ValuePattern / TextPattern'; real_edit_performed = $false; undo_restored = $null; clipboard_restored = $null; not_exercised = @('input_undo', 'clipboard_copy_restore') }
        }
        'set_text' { return (Set-Text (Required-Control $Request.match) ([string]$Request.value)) }
        'attempt_text' { return (Edit-Text (Required-Control $Request.match) ([string]$Request.value) $false) }
        'keys' {
            if ($Request.match) { (Required-Control $Request.match).SetFocus() }
            [void][NativeAcceptanceWin]::SetForegroundWindow($script:handle)
            [Windows.Forms.SendKeys]::SendWait([string]$Request.keys); return $true
        }
        'select' {
            $Request.match | Add-Member -NotePropertyName control -NotePropertyValue choice -Force
            Activate (Positioned-Choice $Request.match)
            if ($Request.match.id -eq 'language-select') {
                $search = $null
                $deadline = [DateTime]::UtcNow.AddSeconds(5)
                while ([DateTime]::UtcNow -lt $deadline) {
                    $search = Find-Control ([pscustomobject]@{ id = 'language-search'; role = 'Edit' }) $false
                    if ($null -ne $search) { break }
                    Start-Sleep -Milliseconds 50
                }
                if ($null -eq $search) { throw 'The native language popup did not expose its search input.' }
                $null = Set-Text $search ([string]$Request.value)
            }
            $option = $null
            $deadline = [DateTime]::UtcNow.AddSeconds(5)
            while ([DateTime]::UtcNow -lt $deadline) {
                $option = Find-Control ([pscustomobject]@{ name = [string]$Request.value; control = 'option' }) $false
                if ($null -ne $option) { break }
                Start-Sleep -Milliseconds 50
            }
            if ($null -eq $option) { throw "The native popup did not expose the requested visible option: $($Request.value)" }
            Activate $option; return $true
        }
        'toggle' {
            $Request.match | Add-Member -NotePropertyName control -NotePropertyValue toggle -Force
            $control = Required-Control $Request.match
            $summary = Summary $control
            if (-not $summary.Contains('checked')) { throw 'The native switch exposes no TogglePattern.' }
            if ($summary.checked -ne [bool]$Request.value) {
                $pattern = $control.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
                $pattern.Toggle()
            }
            return $true
        }
        'dialog' { return (Dialog $Request) }
        'capture' { return (Capture ([string]$Request.path)) }
        'resize' {
            Ensure-DisplaySize ([int]$Request.width) ([int]$Request.height)
            [void][NativeAcceptanceWin]::ShowWindow($script:handle, 9)
            $outer = [NativeAcceptanceWin+Rect]::new(); $client = [NativeAcceptanceWin+Rect]::new()
            $origin = [NativeAcceptanceWin+Point]::new()
            [void][NativeAcceptanceWin]::GetWindowRect($script:handle, [ref]$outer)
            [void][NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client)
            [void][NativeAcceptanceWin]::ClientToScreen($script:handle, [ref]$origin)
            $screen = Display-Bounds
            # Position the measured client origin at the real display origin.
            # Invisible resize borders/titlebar may extend outside that origin.
            $placed = [NativeAcceptanceWin]::SetWindowPos($script:handle, [IntPtr]::Zero,
                $screen.Left - ($origin.X - $outer.Left), $screen.Top - ($origin.Y - $outer.Top),
                [int]$Request.width + $outer.Right - $outer.Left - $client.Right,
                [int]$Request.height + $outer.Bottom - $outer.Top - $client.Bottom, 0x0014)
            if (-not $placed) { throw 'SetWindowPos rejected the requested native client geometry.' }
            Start-Sleep -Milliseconds 300
            [void][NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client)
            if ($client.Right -ne [int]$Request.width -or $client.Bottom -ne [int]$Request.height) { throw 'Native client size differs from requested pixel dimensions.' }
            $origin = [NativeAcceptanceWin+Point]::new()
            [void][NativeAcceptanceWin]::ClientToScreen($script:handle, [ref]$origin)
            $clientBounds = [Drawing.Rectangle]::new($origin.X, $origin.Y, $client.Right, $client.Bottom)
            if (-not $screen.Contains($clientBounds)) { throw 'The actual display cannot contain the complete requested native client area.' }
            return $true
        }
        'close' { return [NativeAcceptanceWin]::PostMessage($script:handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
        'scroll_top' { Scroll-Main 12000; Start-Sleep -Milliseconds 200; return $true }
        default { throw "Unsupported native operation: $($Request.op)" }
    }
}

try {
    $script:displayEvidence.installed_font_families = @(Installed-FontEvidence)
    Write-DisplayEvidence
    while ($null -ne ($line = [Console]::ReadLine())) {
        try {
            $request = $line | ConvertFrom-Json
            $value = Dispatch $request
            $response = @{ ok = $true; value = $value }
        } catch {
            $response = @{ ok = $false; error = $_.Exception.Message }
        }
        [Console]::WriteLine(($response | ConvertTo-Json -Depth 12 -Compress))
    }
} finally {
    $cleanupErrors = @()
    try {
        if ($null -eq $originalClipboard) { [Windows.Forms.Clipboard]::Clear() }
        else { [Windows.Forms.Clipboard]::SetDataObject($originalClipboard, $true) }
    } catch { $cleanupErrors += "Clipboard restoration: $($_.Exception.Message)" }
    try {
        if ($script:displayChanged) {
            $restored = [NativeAcceptanceDisplay]::Apply($script:originalDisplayMode, $false)
            if ($restored -ne 0) { throw "ChangeDisplaySettings restore returned $restored." }
            $actual = [NativeAcceptanceDisplay]::Current()
            foreach ($field in @('PelsWidth', 'PelsHeight', 'BitsPerPel', 'DisplayFlags', 'DisplayFrequency')) {
                if ($actual.$field -ne $script:originalDisplayMode.$field) { throw "The original display $field was not restored." }
            }
        }
        $script:displayEvidence.restored = $true
    } catch {
        $script:displayEvidence.restored = $false
        $cleanupErrors += "Display restoration: $($_.Exception.Message)"
    }
    Write-DisplayEvidence
    if ($cleanupErrors.Count) { throw ($cleanupErrors -join '; ') }
}

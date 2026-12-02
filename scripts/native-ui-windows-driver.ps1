param()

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
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int d, uint f);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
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
'@
[void][NativeAcceptanceWin]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') { throw 'Windows native driver requires -Sta.' }
if (-not [Environment]::UserInteractive) { throw 'Windows native driver requires an interactive desktop.' }
$originalClipboard = [Windows.Forms.Clipboard]::GetDataObject()
$script:handle = [IntPtr]::Zero
$script:targetProcess = $null

function Roots {
    $condition = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ProcessIdProperty, $script:targetProcess.Id)
    return [Windows.Automation.AutomationElement]::RootElement.FindAll(
        [Windows.Automation.TreeScope]::Children, $condition)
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
            'choice' { $Element.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern) -or $Element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern) }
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
            if (-not $element.Current.IsOffscreen -and (Matches $element $Match)) { $matches += $element }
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
    return $Control.Current.Name
}

function Summary($Control) {
    $current = $Control.Current
    $result = [ordered]@{
        name = $current.Name; id = $current.AutomationId
        role = $current.ControlType.ProgrammaticName.Replace('ControlType.', '')
        enabled = $current.IsEnabled; offscreen = $current.IsOffscreen
        focused = $current.HasKeyboardFocus
    }
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
        $result.checked = $pattern.Current.ToggleState -eq [Windows.Automation.ToggleState]::On
    }
    return $result
}

function Set-Text($Control, [string]$Value) {
    $Control.SetFocus()
    $pattern = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$pattern) -and -not $pattern.Current.IsReadOnly) {
        $pattern.SetValue($Value)
    } else {
        # Clipboard paste exercises the platform input path; no JS or host action injection.
        [Windows.Forms.Clipboard]::SetText($Value)
        [Windows.Forms.SendKeys]::SendWait('^a^v')
    }
}

function Dialog($Request) {
    $dialog = $null
    $deadline = [DateTime]::UtcNow.AddSeconds(12)
    while ([DateTime]::UtcNow -lt $deadline) {
        foreach ($candidate in (Roots)) {
            if ($candidate.Current.NativeWindowHandle -ne $script:handle.ToInt64() -and -not $candidate.Current.IsOffscreen) {
                $dialog = $candidate; break
            }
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
        Set-Text $address $path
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
        Set-Text $entry $path
    }
    $accept = $null
    foreach ($name in @([string]$Request.accept, 'Open', 'Select Folder', 'Select folder')) {
        if (-not $name) { continue }
        $accept = Find-Visible ([pscustomobject]@{ name = $name; role = 'Button' }) $dialog
        if ($null -ne $accept) { break }
    }
    if ($null -eq $accept) { throw 'The native file picker acceptance button is unavailable.' }
    $title = $dialog.Current.Name
    Activate $accept
    return @{ title = $title; kind = $Request.kind; mechanism = 'Windows common item dialog / UI Automation' }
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
    $script:handle = $script:targetProcess.MainWindowHandle
    if ($script:handle -eq [IntPtr]::Zero) { throw 'The native process has no main window.' }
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
        'set_text' { Set-Text (Required-Control $Request.match) ([string]$Request.value); return $true }
        'keys' {
            if ($Request.match) { (Required-Control $Request.match).SetFocus() }
            [void][NativeAcceptanceWin]::SetForegroundWindow($script:handle)
            [Windows.Forms.SendKeys]::SendWait([string]$Request.keys); return $true
        }
        'select' {
            $Request.match | Add-Member -NotePropertyName control -NotePropertyValue choice -Force
            Activate (Required-Control $Request.match)
            Start-Sleep -Milliseconds 120
            $option = Required-Control ([pscustomobject]@{ name = [string]$Request.value; control = 'option' }) $false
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
            $outer = [NativeAcceptanceWin+Rect]::new(); $client = [NativeAcceptanceWin+Rect]::new()
            [void][NativeAcceptanceWin]::GetWindowRect($script:handle, [ref]$outer)
            [void][NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client)
            $screen = [Windows.Forms.SystemInformation]::VirtualScreen
            [void][NativeAcceptanceWin]::SetWindowPos($script:handle, [IntPtr]::Zero, $screen.Left, $screen.Top,
                [int]$Request.width + $outer.Right - $outer.Left - $client.Right,
                [int]$Request.height + $outer.Bottom - $outer.Top - $client.Bottom, 0x0014)
            Start-Sleep -Milliseconds 300
            [void][NativeAcceptanceWin]::GetClientRect($script:handle, [ref]$client)
            if ($client.Right -ne [int]$Request.width -or $client.Bottom -ne [int]$Request.height) { throw 'Native client size differs from requested pixel dimensions.' }
            $origin = [NativeAcceptanceWin+Point]::new()
            [void][NativeAcceptanceWin]::ClientToScreen($script:handle, [ref]$origin)
            $clientBounds = [Drawing.Rectangle]::new($origin.X, $origin.Y, $client.Right, $client.Bottom)
            if (-not $screen.Contains($clientBounds)) { throw 'The actual display cannot contain the complete requested native client area.' }
            return $true
        }
        'close' { return $script:targetProcess.CloseMainWindow() }
        'scroll_top' { Scroll-Main 12000; Start-Sleep -Milliseconds 200; return $true }
        default { throw "Unsupported native operation: $($Request.op)" }
    }
}

try {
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
    if ($null -eq $originalClipboard) { [Windows.Forms.Clipboard]::Clear() }
    else { [Windows.Forms.Clipboard]::SetDataObject($originalClipboard, $true) }
}

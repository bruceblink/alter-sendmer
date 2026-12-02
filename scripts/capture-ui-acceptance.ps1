param(
    [int]$ProcessId = 0,
    [string]$OutputDirectory = '',
    [string]$LocaleCode = 'en',
    [switch]$ExerciseInput
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$output = if ($OutputDirectory) { $OutputDirectory } else { Join-Path $root 'artifacts/nsh-ui-acceptance' }

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class AlterSendmeUiCaptureNative {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    public struct Point { public int X, Y; }

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr window, out Rect rect);

    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr window, out Rect rect);

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr window);

    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);

    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr window, ref Point point);

    [DllImport("user32.dll")]
    public static extern bool ScreenToClient(IntPtr window, ref Point point);

    [DllImport("user32.dll")]
    public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(
        IntPtr window, IntPtr insertAfter, int x, int y, int width, int height, uint flags);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr window);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr window, int command);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr window, IntPtr deviceContext, uint flags);

    [DllImport("user32.dll")]
    public static extern int GetWindowLong(IntPtr window, int index);

    [DllImport("user32.dll")]
    public static extern bool GetCursorPos(out Point point);

    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);

    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extraInfo);

    public static void ScrollWindow(IntPtr window, int x, int y, int delta) {
        var packed = (x & 0xffff) | ((y & 0xffff) << 16);
        SendMessage(window, 0x020A, (IntPtr)(delta << 16), (IntPtr)packed);
    }

    public static void ClickWindow(IntPtr window, int screenX, int screenY) {
        var point = new Point { X = screenX, Y = screenY };
        ScreenToClient(window, ref point);
        var packed = (point.X & 0xffff) | ((point.Y & 0xffff) << 16);
        SendMessage(window, 0x0200, IntPtr.Zero, (IntPtr)packed);
        SendMessage(window, 0x0201, (IntPtr)1, (IntPtr)packed);
        SendMessage(window, 0x0202, IntPtr.Zero, (IntPtr)packed);
    }
}
'@
[void][AlterSendmeUiCaptureNative]::SetThreadDpiAwarenessContext([IntPtr](-4))

$process = if ($ProcessId) {
    Get-Process -Id $ProcessId
} else {
    Get-Process alter-sendmer | Select-Object -First 1
}
$window = $process.MainWindowHandle
if ($window -eq [IntPtr]::Zero) {
    throw 'AlterSendmer does not have a visible main window.'
}

New-Item -ItemType Directory -Path $output -Force | Out-Null
$originalCursor = New-Object AlterSendmeUiCaptureNative+Point
[AlterSendmeUiCaptureNative]::GetCursorPos([ref]$originalCursor) | Out-Null
$originalRect = New-Object AlterSendmeUiCaptureNative+Rect
[AlterSendmeUiCaptureNative]::GetWindowRect($window, [ref]$originalRect) | Out-Null
$originalClipboard = $null
$clipboardCaptured = $false
try {
    # Preserve all clipboard formats so the acceptance run does not overwrite user data.
    $originalClipboard = [System.Windows.Forms.Clipboard]::GetDataObject()
    $clipboardCaptured = $true
} catch {
    Write-Warning "Could not snapshot the clipboard: $($_.Exception.Message)"
}

if ($ExerciseInput -and -not $clipboardCaptured) {
    throw "Clipboard capture failed; input checks cannot safely restore it."
}

function Set-TestClipboardText([string]$Text) {
    # The receiver paste button reads the real clipboard, so deterministic state checks use text
    # injection here instead of relying on locale-specific keyboard automation.
    [System.Windows.Forms.Clipboard]::SetText($Text)
}

function Get-WindowRoot {
    # Re-read the accessibility tree after every render so element bounds and visibility are current.
    return [System.Windows.Automation.AutomationElement]::FromHandle($window)
}

# This script targets the NSH workspace, not the retired GPUI tab layout.
# Use a clean test instance for -ExerciseInput. No valid ticket is sent or received.
$catalog = Get-Content (Join-Path $root "locales/$LocaleCode/common.json") -Raw -Encoding UTF8 | ConvertFrom-Json
$fallbackCatalog = Get-Content (Join-Path $root 'locales/en/common.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$observations = [System.Collections.Generic.List[string]]::new()
$screenshots = [System.Collections.Generic.List[object]]::new()

function Localized([string]$Key) {
    foreach ($source in @($catalog, $fallbackCatalog)) {
        $value = $source
        foreach ($part in $Key.Split('.')) {
            if ($null -eq $value) { break }
            $value = $value.$part
        }
        if ($value -is [string] -and $value.Length -gt 0) { return $value }
    }
    throw "Missing UI label: $Key"
}

function Find-VisibleElement([string]$Name, [string]$Id = '', [bool]$AllowText = $false) {
    $tree = Get-WindowRoot
    if ($Id) {
        $byId = New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
        $control = $tree.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $byId)
        if ($null -ne $control) { return $control }
    }
    $byName = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $matches = $tree.FindAll([System.Windows.Automation.TreeScope]::Descendants, $byName)
    foreach ($control in $matches) {
        if ($AllowText -or $control.Current.ControlType -ne [System.Windows.Automation.ControlType]::Text) {
            return $control
        }
    }
    return $null
}

function Find-NamedElement([string]$Name, [string]$Id = '', [bool]$AllowText = $false) {
    $control = Find-VisibleElement $Name $Id $AllowText
    if ($null -ne $control) { return $control }
    # NSH only publishes painted controls to UIA. Search the scrollable main area
    # from its top when a semantic target is completely outside the viewport.
    for ($attempt = 0; $attempt -lt 40; $attempt++) {
        $bounds = (Get-WindowRoot).Current.BoundingRectangle
        $delta = if ($attempt -eq 0) { 12000 } else { -240 }
        [AlterSendmeUiCaptureNative]::ScrollWindow($window,
            [int]($bounds.Left + $bounds.Width * 0.75),
            [int]($bounds.Top + $bounds.Height * 0.5), $delta)
        Start-Sleep -Milliseconds 150
        $control = Find-VisibleElement $Name $Id $AllowText
        if ($null -ne $control) { return $control }
    }
    throw "No semantic element named '$Name' after bounded viewport search. Check -LocaleCode and the NSH build."
}

function Find-NamedControl([string]$Key, [string]$Id = '') {
    return Find-NamedElement (Localized $Key) $Id
}

function Bring-IntoView($Control) {
    $pattern = $null
    if ($Control.TryGetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern, [ref]$pattern)) {
        $pattern.ScrollIntoView()
        Start-Sleep -Milliseconds 200
    }
    for ($attempt = 0; $attempt -lt 30; $attempt++) {
        $rootBounds = (Get-WindowRoot).Current.BoundingRectangle
        $bounds = $Control.Current.BoundingRectangle
        if ($bounds.Width -gt 0 -and $bounds.Height -gt 0 -and
            $bounds.Top -ge ($rootBounds.Top + 40) -and $bounds.Bottom -le ($rootBounds.Bottom - 15)) {
            return
        }
        $delta = if ($bounds.Top -lt ($rootBounds.Top + 40)) { 360 } else { -360 }
        [AlterSendmeUiCaptureNative]::ScrollWindow($window,
            [int]($rootBounds.Left + $rootBounds.Width * 0.75),
            [int]($rootBounds.Top + $rootBounds.Height * 0.5), $delta)
        Start-Sleep -Milliseconds 150
    }
    throw "Control could not be brought into the viewport: $($Control.Current.Name)"
}

function Click-Named([string]$Key, [string]$Id = '') {
    $control = Find-NamedControl $Key $Id
    Bring-IntoView $control
    if (-not $control.Current.IsEnabled) { throw "Control is disabled: $Key" }
    $invoke = $null
    if ($control.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$invoke)) {
        $invoke.Invoke()
    } else {
        $bounds = $control.Current.BoundingRectangle
        [AlterSendmeUiCaptureNative]::ClickWindow($window,
            [int]($bounds.Left + $bounds.Width / 2), [int]($bounds.Top + $bounds.Height / 2))
    }
    Start-Sleep -Milliseconds 350
}

function Input-Value($Control) {
    $value = $null
    if (-not $Control.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) {
        throw 'NSH ticket input does not expose a readable ValuePattern.'
    }
    return $value.Current.Value
}

function Resize-Client([int]$Width, [int]$Height) {
    # Win32 resizes the outer frame, so preserve the current non-client border when targeting GPUI client pixels.
    [AlterSendmeUiCaptureNative]::ShowWindow($window, 9) | Out-Null
    $outer = New-Object AlterSendmeUiCaptureNative+Rect
    $client = New-Object AlterSendmeUiCaptureNative+Rect
    [AlterSendmeUiCaptureNative]::GetWindowRect($window, [ref]$outer) | Out-Null
    [AlterSendmeUiCaptureNative]::GetClientRect($window, [ref]$client) | Out-Null
    $frameWidth = ($outer.Right - $outer.Left) - ($client.Right - $client.Left)
    $frameHeight = ($outer.Bottom - $outer.Top) - ($client.Bottom - $client.Top)
    [AlterSendmeUiCaptureNative]::SetWindowPos(
        $window,
        [IntPtr]::Zero,
        0,
        0,
        $Width + $frameWidth,
        $Height + $frameHeight,
        0x0016
    ) | Out-Null
    Start-Sleep -Milliseconds 450
    [AlterSendmeUiCaptureNative]::GetClientRect($window, [ref]$client) | Out-Null
    if (($client.Right - $client.Left) -ne $Width -or ($client.Bottom - $client.Top) -ne $Height) {
        throw "Client resize did not reach ${Width}x${Height}. Check display scaling."
    }
}

function Test-ScreenshotContent($Bitmap) {
    # Sample the content area rather than trusting PrintWindow's success flag for GPU surfaces.
    $colors = [System.Collections.Generic.HashSet[int]]::new()
    for ($y = 50; $y -lt ($Bitmap.Height - 30); $y += 17) {
        for ($x = 30; $x -lt ($Bitmap.Width - 30); $x += 17) {
            [void]$colors.Add($Bitmap.GetPixel($x, $y).ToArgb())
            if ($colors.Count -ge 8) { return $true }
        }
    }
    return $false
}

function Save-WindowScreenshot([string]$Name) {
    # Ask DWM for the test window surface so screenshots remain valid when another app is foreground.
    [AlterSendmeUiCaptureNative]::ShowWindow($window, 9) | Out-Null
    Start-Sleep -Milliseconds 200
    $rect = New-Object AlterSendmeUiCaptureNative+Rect
    [AlterSendmeUiCaptureNative]::GetWindowRect($window, [ref]$rect) | Out-Null
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap($width, $height)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $deviceContext = $graphics.GetHdc()
        try {
            $printed = [AlterSendmeUiCaptureNative]::PrintWindow($window, $deviceContext, 2)
        } finally {
            $graphics.ReleaseHdc($deviceContext)
        }
        $method = 'PrintWindow'
        if (-not $printed -or -not (Test-ScreenshotContent $bitmap)) {
            $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
            $windowBounds = New-Object System.Drawing.Rectangle($rect.Left, $rect.Top, $width, $height)
            if (-not $screen.Contains($windowBounds)) {
                throw 'Window capture needs a desktop large enough to contain the complete window.'
            }
            $wasTopmost = ([AlterSendmeUiCaptureNative]::GetWindowLong($window, -20) -band 8) -ne 0
            try {
                [AlterSendmeUiCaptureNative]::SetWindowPos(
                    $window, [IntPtr](-1), 0, 0, 0, 0, 0x0013
                ) | Out-Null
                [AlterSendmeUiCaptureNative]::SetForegroundWindow($window) | Out-Null
                Start-Sleep -Milliseconds 200
                $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
                $method = 'CopyFromScreen'
            } finally {
                $restoreOrder = if ($wasTopmost) { [IntPtr](-1) } else { [IntPtr](-2) }
                [AlterSendmeUiCaptureNative]::SetWindowPos(
                    $window, $restoreOrder, 0, 0, 0, 0, 0x0013
                ) | Out-Null
            }
        }
        if (-not (Test-ScreenshotContent $bitmap)) {
            throw "Window capture produced a blank surface: $Name"
        }
        $client = New-Object AlterSendmeUiCaptureNative+Rect
        $origin = New-Object AlterSendmeUiCaptureNative+Point
        [void][AlterSendmeUiCaptureNative]::GetClientRect($window, [ref]$client)
        [void][AlterSendmeUiCaptureNative]::ClientToScreen($window, [ref]$origin)
        $crop = [Drawing.Rectangle]::new($origin.X - $rect.Left, $origin.Y - $rect.Top,
            $client.Right - $client.Left, $client.Bottom - $client.Top)
        $clientBitmap = $bitmap.Clone($crop, $bitmap.PixelFormat)
        $path = Join-Path $output $Name
        try {
            if (-not (Test-ScreenshotContent $clientBitmap)) { throw "Client capture produced a blank surface: $Name" }
            $clientBitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally { $clientBitmap.Dispose() }
        $screenshots.Add([ordered]@{
            file = $Name; sha256 = (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant()
            method = "$method cropped to GetClientRect / ClientToScreen"
            client = @{ width = $crop.Width; height = $crop.Height; screen_x = $origin.X; screen_y = $origin.Y }
            crop_origin = @{ x = $crop.X; y = $crop.Y }
            outer = @{ x = $rect.Left; y = $rect.Top; width = $width; height = $height }
            dpi = [AlterSendmeUiCaptureNative]::GetDpiForWindow($window)
        })
        $observations.Add("$Name captured with $method")
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
    Write-Host "Captured $path"
}

try {
    [AlterSendmeUiCaptureNative]::SetForegroundWindow($window) | Out-Null
    foreach ($dimensions in @(@(1024, 720), @(760, 560))) {
        $width = $dimensions[0]; $height = $dimensions[1]
        Resize-Client $width $height
        Click-Named 'workspace.title' 'nav-workspace'
        Save-WindowScreenshot "nsh-workspace-${width}x${height}.png"
        $ticket = Find-NamedControl 'receiver.ticketLabel'
        Bring-IntoView $ticket
        $ticket.SetFocus()
        Start-Sleep -Milliseconds 200
        if (-not (Find-NamedControl 'receiver.ticketLabel').Current.HasKeyboardFocus) {
            throw 'The ticket input did not accept keyboard focus.'
        }
        Save-WindowScreenshot "nsh-receive-${width}x${height}.png"
        Click-Named 'history.title' 'nav-history'
        Save-WindowScreenshot "nsh-history-${width}x${height}.png"
        Click-Named 'preferences.title' 'nav-settings'
        Save-WindowScreenshot "nsh-settings-${width}x${height}.png"
        $observations.Add("workspace, receive input, history and settings captured at ${width}x${height}")
    }
    Resize-Client 1024 720
    Click-Named 'preferences.title' 'nav-settings'
    if ($null -eq (Find-VisibleElement (Localized 'language.select') 'language-select')) {
        Click-Named 'workspace.advancedSettings' 'settings-more'
    }
    Click-Named 'language.select'
    Save-WindowScreenshot 'nsh-language-options.png'
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
    Start-Sleep -Milliseconds 200

    if ($ExerciseInput) {
        Click-Named 'workspace.title' 'nav-workspace'
        $ticket = Find-NamedControl 'receiver.ticketLabel'
        Bring-IntoView $ticket
        if (-not [string]::IsNullOrEmpty((Input-Value $ticket))) {
            throw '-ExerciseInput requires an empty ticket field in a clean test instance.'
        }
        $ticket.SetFocus()
        [System.Windows.Forms.SendKeys]::SendWait('{TAB}')
        Start-Sleep -Milliseconds 200
        if ((Find-NamedControl 'receiver.ticketLabel').Current.HasKeyboardFocus) {
            throw 'Tab did not move focus away from the ticket input.'
        }
        [System.Windows.Forms.SendKeys]::SendWait('+{TAB}')
        Start-Sleep -Milliseconds 200
        if (-not (Find-NamedControl 'receiver.ticketLabel').Current.HasKeyboardFocus) {
            throw 'Shift+Tab did not return focus to the ticket input.'
        }
        # The compact composer exposes secondary actions through its native menu.
        if ($null -eq (Find-VisibleElement (Localized 'receiver.pasteFromClipboard') 'paste_ticket')) {
            Click-Named 'workspace.receiveOptions' 'receive-options'
        }
        Set-TestClipboardText 'not-a-ticket'
        Click-Named 'receiver.pasteFromClipboard' 'paste_ticket'
        if ((Input-Value (Find-NamedControl 'receiver.ticketLabel')) -ne 'not-a-ticket') {
            throw 'Pasted ticket did not synchronize to the native input.'
        }
        $maximumTicket = 'x' * 16384
        Set-TestClipboardText $maximumTicket
        Click-Named 'receiver.pasteFromClipboard' 'paste_ticket'
        if ((Input-Value (Find-NamedControl 'receiver.ticketLabel')) -cne $maximumTicket) {
            throw 'A ticket at the 16384-byte limit was rejected or truncated.'
        }
        Set-TestClipboardText ('x' * 16385)
        Click-Named 'receiver.pasteFromClipboard' 'paste_ticket'
        if ((Input-Value (Find-NamedControl 'receiver.ticketLabel')) -cne $maximumTicket) {
            throw 'Oversized paste changed the previously accepted input.'
        }
        $expectedError = (Localized 'receiver.ticketTooLong').Replace('{{max}}', '16384')
        $errorControl = Find-NamedElement $expectedError '' $true
        Bring-IntoView $errorControl
        Save-WindowScreenshot 'nsh-ticket-limit.png'
        $ticket = Find-NamedControl 'receiver.ticketLabel'
        Bring-IntoView $ticket
        $ticket.SetFocus()
        [System.Windows.Forms.SendKeys]::SendWait('^a{BACKSPACE}')
        Start-Sleep -Milliseconds 350
        if (-not [string]::IsNullOrEmpty((Input-Value (Find-NamedControl 'receiver.ticketLabel')))) {
            throw 'The test ticket could not be cleared after input acceptance.'
        }
        $observations.Add('Ticket keyboard navigation, clipboard synchronization, complete 16384-byte input and oversized rejection verified')
    }
    $revision = (& git -C $root rev-parse HEAD).Trim()
    $dirty = -not [string]::IsNullOrWhiteSpace((& git -C $root status --porcelain | Out-String))
    [ordered]@{
        captured_at_utc = [DateTime]::UtcNow.ToString('o')
        source_revision = $revision
        source_dirty = $dirty
        platform = [Environment]::OSVersion.VersionString
        locale = $LocaleCode
        screenshots = @($screenshots)
        observations = @($observations)
        exclusions = @('Real transfer and cancellation', 'Other operating systems', 'High DPI', 'Installer and updater')
    } | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $output 'capture-report.json') -Encoding UTF8
} finally {
    [AlterSendmeUiCaptureNative]::SetWindowPos($window, [IntPtr]::Zero,
        $originalRect.Left, $originalRect.Top,
        $originalRect.Right - $originalRect.Left, $originalRect.Bottom - $originalRect.Top, 0x0014) | Out-Null
    [AlterSendmeUiCaptureNative]::SetCursorPos($originalCursor.X, $originalCursor.Y) | Out-Null
    if ($clipboardCaptured -and $ExerciseInput) {
        try {
            if ($null -eq $originalClipboard) { [System.Windows.Forms.Clipboard]::Clear() }
            else { [System.Windows.Forms.Clipboard]::SetDataObject($originalClipboard) }
        } catch { Write-Warning "Could not restore the clipboard: $($_.Exception.Message)" }
    }
}

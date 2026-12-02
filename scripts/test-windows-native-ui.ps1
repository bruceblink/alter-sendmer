param(
    [Parameter(Mandatory = $true)]
    [string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

[ordered]@{
    image = $env:ImageOS
    image_version = $env:ImageVersion
    user_interactive = [Environment]::UserInteractive
    apartment_state = [Threading.Thread]::CurrentThread.GetApartmentState().ToString()
    virtual_screen = [System.Windows.Forms.SystemInformation]::VirtualScreen.ToString()
    source_revision = (& git -C $root rev-parse HEAD).Trim()
} | ConvertTo-Json | Set-Content (Join-Path $OutputDirectory 'environment.json') -Encoding UTF8

if (-not [Environment]::UserInteractive) { throw 'Native UI acceptance requires an interactive desktop.' }
if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') {
    throw 'Run this script with powershell -Sta so native clipboard checks are available.'
}

# Hosted CI starts with a clean user profile. This wrapper never erases an existing app profile.
$appProcess = Start-Process -FilePath (Join-Path $root 'target/debug/alter-sendmer.exe') `
    -WorkingDirectory $root -PassThru `
    -RedirectStandardOutput (Join-Path $OutputDirectory 'stdout.log') `
    -RedirectStandardError (Join-Path $OutputDirectory 'stderr.log')
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        $appProcess.Refresh()
        if ($appProcess.HasExited) { throw "Native application exited with code $($appProcess.ExitCode)." }
        if ($appProcess.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($appProcess.MainWindowHandle)
            $condition = New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::NameProperty, 'Transfer workspace')
            if ($null -ne $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
                $ready = $true
                break
            }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $ready) { throw 'The English NSH workspace did not become accessible within 30 seconds.' }
    & (Join-Path $PSScriptRoot 'capture-ui-acceptance.ps1') -ProcessId $appProcess.Id `
        -OutputDirectory $OutputDirectory -LocaleCode en -ExerciseInput
} finally {
    $appProcess.Refresh()
    if (-not $appProcess.HasExited) {
        [void]$appProcess.CloseMainWindow()
        if (-not $appProcess.WaitForExit(5000)) { Stop-Process -Id $appProcess.Id -Force }
    }
    $appProcess.Dispose()
}

param(
    [Parameter(Mandatory = $true)]
    [string]$OutputDirectory,
    [string]$LocaleCode = 'en',
    [ValidateSet('dark', 'light', 'system')]
    [string]$Theme = 'dark'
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

$profilePath = Join-Path ([IO.Path]::GetFullPath($OutputDirectory)) 'isolated-profile'
if (Test-Path $profilePath) { throw 'Use a fresh capture directory; an isolated profile already exists.' }
$catalog = Get-Content (Join-Path $root "locales/$LocaleCode/common.json") -Raw -Encoding UTF8 | ConvertFrom-Json
New-Item -ItemType Directory -Path (Join-Path $profilePath 'config') | Out-Null
$utf8 = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllText((Join-Path $profilePath 'config/locale'), $LocaleCode, $utf8)
[IO.File]::WriteAllText((Join-Path $profilePath 'config/theme'), $Theme, $utf8)
$originalProfile = $env:ALTER_SENDMER_PROFILE_DIR
$originalSize = $env:ALTER_SENDMER_WINDOW_SIZE
$originalAccessibility = $env:GPUI_A11Y_ACTIVE
$appProcess = $null
$forcedExit = $false
try {
    $env:ALTER_SENDMER_PROFILE_DIR = $profilePath
    $env:ALTER_SENDMER_WINDOW_SIZE = '1024x720'
    $env:GPUI_A11Y_ACTIVE = '1'
    $appProcess = Start-Process -FilePath (Join-Path $root 'target/debug/alter-sendmer.exe') `
        -WorkingDirectory $root -PassThru `
        -RedirectStandardOutput (Join-Path $OutputDirectory 'stdout.log') `
        -RedirectStandardError (Join-Path $OutputDirectory 'stderr.log')
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        $appProcess.Refresh()
        if ($appProcess.HasExited) { throw "Native application exited with code $($appProcess.ExitCode)." }
        if ($appProcess.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($appProcess.MainWindowHandle)
            $condition = New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::NameProperty, [string]$catalog.workspace.title)
            if ($null -ne $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
                $ready = $true
                break
            }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $ready) { throw 'The requested NSH workspace did not become accessible within 30 seconds.' }
    & (Join-Path $PSScriptRoot 'capture-ui-acceptance.ps1') -ProcessId $appProcess.Id `
        -OutputDirectory $OutputDirectory -LocaleCode $LocaleCode -ExerciseInput
} finally {
    $env:ALTER_SENDMER_PROFILE_DIR = $originalProfile
    $env:ALTER_SENDMER_WINDOW_SIZE = $originalSize
    $env:GPUI_A11Y_ACTIVE = $originalAccessibility
    if ($null -ne $appProcess) {
        $appProcess.Refresh()
        if (-not $appProcess.HasExited) {
            [void]$appProcess.CloseMainWindow()
            if (-not $appProcess.WaitForExit(12000)) {
                $forcedExit = $true
                Stop-Process -Id $appProcess.Id -Force
                [void]$appProcess.WaitForExit(3000)
            }
        }
        [ordered]@{ pid = $appProcess.Id; forced = $forcedExit; exit_code = $appProcess.ExitCode } |
            ConvertTo-Json | Set-Content (Join-Path $OutputDirectory 'native-exit.json') -Encoding UTF8
        $appProcess.Dispose()
    }
}
if ($forcedExit) { throw 'The native application did not exit after its window-close request.' }

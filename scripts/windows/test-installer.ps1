# Exercise the real per-user shell integration on a clean Windows runner.
$ErrorActionPreference = 'Stop'
$setup = Join-Path $PSScriptRoot '..\..\dist\Foldo-Setup.exe'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Kite'
$exe = Join-Path $installDir 'Kite.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Foldo.lnk'
$legacyShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Kite.lnk'
$appPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\Kite.exe'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kite'
$uninstaller = Join-Path $installDir 'Uninstall.exe'

function Invoke-SilentInstaller([string]$Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/S' -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "$Path failed with exit code $($process.ExitCode)"
    }
}

foreach ($path in @($installDir, $shortcut, $legacyShortcut, $appPath, $uninstallKey)) {
    if (Test-Path -LiteralPath $path) { throw "Refusing to overwrite existing Kite state: $path" }
}
try {
    Invoke-SilentInstaller $setup
    # Simulate a prior Kite install at the same path, then upgrade it.
    Move-Item -LiteralPath $shortcut -Destination $legacyShortcut
    Set-ItemProperty -LiteralPath $uninstallKey -Name DisplayName -Value 'Kite'
    Invoke-SilentInstaller $setup
    foreach ($file in @('Kite.exe', 'kensaku-cli.exe', 'kensaku-daemon.exe', 'Uninstall.exe')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installDir $file) -PathType Leaf)) {
            throw "Missing installed file: $file"
        }
    }
    if (Test-Path -LiteralPath $legacyShortcut) { throw 'Old Kite shortcut was not migrated' }
    if ((Get-ItemPropertyValue -LiteralPath $uninstallKey -Name DisplayName) -ne 'Foldo') {
        throw 'Incorrect installed display name'
    }
    if (-not (Test-Path -LiteralPath $shortcut)) { throw 'Missing Start menu shortcut' }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if ($link.TargetPath -ne $exe -or $link.WorkingDirectory -ne $installDir) {
        throw 'Incorrect Start menu shortcut target or working directory'
    }
    if ((Get-Item -LiteralPath $appPath).GetValue('') -ne $exe) { throw 'Incorrect App Paths registration' }
    if ((Get-ItemPropertyValue -LiteralPath $uninstallKey -Name UninstallString) -ne "`"$uninstaller`"") {
        throw 'Incorrect uninstall command'
    }
}
finally {
    if (Test-Path -LiteralPath $uninstaller) { Invoke-SilentInstaller $uninstaller }
}
foreach ($path in @($shortcut, $legacyShortcut, $appPath, $uninstallKey, $installDir)) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left behind: $path" }
}

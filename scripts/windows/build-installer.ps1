param(
    [Parameter(Mandatory)][string]$Staging,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$OutputPath,
    [switch]$SkipKensaku
)

$ErrorActionPreference = 'Stop'
$compiler = Get-Command makensis -CommandType Application -ErrorAction SilentlyContinue
if (-not $compiler -and ${env:ProgramFiles(x86)}) {
    $compiler = Get-Command "${env:ProgramFiles(x86)}\NSIS\makensis.exe" -ErrorAction SilentlyContinue
}
if (-not $compiler) {
    throw 'Install NSIS 3 (choco install nsis) to build Foldo-Setup.exe.'
}

$prefix = if ($env:OS -eq 'Windows_NT') { '/' } else { '-' }
$source = (Resolve-Path -LiteralPath $Staging).Path
$outputFile = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)
$options = @(
    "${prefix}V2"
    "${prefix}WX"
    "${prefix}DVERSION=$Version"
    "${prefix}DSTAGING=$source"
    "${prefix}DOUTPUT=$outputFile"
)
if ($SkipKensaku) { $options += "${prefix}DSKIP_KENSAKU" }
& $compiler.Source @options (Join-Path $PSScriptRoot 'kite.nsi')
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $outputFile -PathType Leaf)) {
    throw 'Failed to build Foldo-Setup.exe'
}

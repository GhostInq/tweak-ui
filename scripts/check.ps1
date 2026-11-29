<#
The gate before work is called done: formatting, clippy with warnings denied, every test in debug (the fork's debug
assertions panic only there). Stops at the first failure.

  scripts\check.ps1
#>
Set-Location (Join-Path $PSScriptRoot '..')
# A missing cargo leaves $LASTEXITCODE at 0, so it would pass.
Get-Command cargo -ErrorAction Stop | Out-Null
$steps = @(
    @('fmt', '--all', '--', '--check'),
    @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'),
    @('test', '--workspace', '--quiet')
)
foreach ($step in $steps) {
    "> cargo $($step -join ' ')"
    & cargo @step
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
'all checks passed'

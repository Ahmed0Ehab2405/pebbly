$ErrorActionPreference = 'Stop'
# A cooperative stop lets the watcher clear its own activity before exiting.
Set-Content -LiteralPath (Join-Path $PSScriptRoot 'desktop-bridge.stop') -Value 'stop'
Write-Output 'Desktop watcher will clear its activity and stop after the current local request finishes (up to about 30 seconds).'

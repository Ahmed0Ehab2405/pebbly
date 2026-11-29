[CmdletBinding()]
param([switch]$Probe)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'pebbly-chatgpt.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Put the built pebbly-chatgpt.exe beside this script.' }
if ($Probe) { & $exe --probe; return }
$stopFile = Join-Path $PSScriptRoot 'desktop-bridge.stop'
if (Test-Path -LiteralPath $stopFile) { Remove-Item -LiteralPath $stopFile }
Start-Process -FilePath $exe -ArgumentList '--watch' -WorkingDirectory $PSScriptRoot -WindowStyle Hidden
Write-Output 'Desktop watcher started. Allow ChatGPT Desktop Bridge in Pebbly if asked. It monitors accessible ChatGPT/Work status only.'

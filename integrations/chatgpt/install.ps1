# Register only for the current Windows user. Does not change Pebbly's settings.
[CmdletBinding()]
param(
    [ValidatePattern('^[a-p]{32}$')][string]$ExtensionId,
    [ValidateSet('Chrome', 'Edge', 'Brave')][string]$Browser = 'Brave',
    [switch]$Remove
)
$ErrorActionPreference = 'Stop'
$vendor = switch ($Browser) {
    'Edge' { 'Microsoft\Edge' }
    'Chrome' { 'Google\Chrome' }
    'Brave' { 'BraveSoftware\Brave-Browser' }
}
$key = "HKCU:\Software\$vendor\NativeMessagingHosts\bar.pebbly.chatgpt"
if ($Remove) {
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key }
    Write-Output 'Native host registration removed. Disable/remove the extension too.'
    return
}
if (!$ExtensionId) { throw 'Pass the ID shown on the browser extensions page with -ExtensionId.' }
$node = (Get-Command node.exe -ErrorAction Stop).Source
$hostScript = Join-Path $PSScriptRoot 'host.cjs'
# cmd expands % and treats several characters specially even within quoted commands.
# Reject unsafe install locations rather than constructing executable shell text from them.
foreach ($p in @($node, $hostScript, $PSScriptRoot)) {
    if ($p -match '[^\x20-\x7E]|[%"!&|<>^]') { throw 'Use an ASCII path without shell metacharacters for Node and the integration.' }
}
$launcher = Join-Path $PSScriptRoot "native-host-$Browser.cmd"
$manifest = Join-Path $PSScriptRoot "native-host-$Browser.json"
"@echo off`r`n`"$node`" `"$hostScript`" %*`r`n" | Set-Content -LiteralPath $launcher -Encoding ascii
@{
    name = 'bar.pebbly.chatgpt'
    description = 'Pebbly local ChatGPT status bridge'
    path = $launcher
    type = 'stdio'
    allowed_origins = @("chrome-extension://$ExtensionId/")
} | ConvertTo-Json | Set-Content -LiteralPath $manifest -Encoding utf8NoBOM
New-Item -Path $key -Force | Out-Null
Set-Item -LiteralPath $key -Value $manifest
Write-Output "Registered for $Browser. Enable the extension and allow ChatGPT Bridge in Pebbly."

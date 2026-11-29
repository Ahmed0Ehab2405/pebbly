[CmdletBinding()]
param([switch]$Remove, [string]$HooksFile)
$ErrorActionPreference = 'Stop'
if (!$HooksFile) {
    $hookHome = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $env:USERPROFILE '.codex' }
    $HooksFile = Join-Path $hookHome 'hooks.json'
}
$exe = Join-Path $PSScriptRoot 'pebbly-chatgpt.exe'
if (!$Remove -and !(Test-Path -LiteralPath $exe)) { throw 'Build/copy pebbly-chatgpt.exe beside this script first.' }
if ($exe -match '["\r\n]') { throw 'The executable path contains unsupported characters.' }
$events = @('SessionStart','SessionEnd','UserPromptSubmit','PreToolUse','PermissionRequest','PostToolUse','PreModelRequest','PostModelRequest','PreCompact','PostCompact','SubagentStart','SubagentStop','Stop','Interrupt')
$config = if (Test-Path -LiteralPath $HooksFile) { Get-Content -LiteralPath $HooksFile -Raw | ConvertFrom-Json -AsHashtable } else { [ordered]@{} }
if ($config -isnot [System.Collections.IDictionary]) { throw 'hooks.json is not an object; refusing to replace it.' }
if (!$config.Contains('hooks')) { $config['hooks'] = [ordered]@{} }
if ($config['hooks'] -isnot [System.Collections.IDictionary]) { throw 'Existing hooks is not an object; refusing to replace it.' }
# Recognize only our exact executable command and --hook argument; preserve all
# unrelated handlers, groups, options and events. A backup precedes every write.
foreach ($event in @($config['hooks'].Keys)) {
    $groups = @()
    foreach ($group in @($config['hooks'][$event])) {
        if ($group -isnot [System.Collections.IDictionary] -or !$group.Contains('hooks')) { $groups += ,$group; continue }
        $before = @($group['hooks'])
        $kept = @($before | Where-Object { $_['type'] -ne 'command' -or $_['command'] -notmatch '(?i)[\\/]pebbly-chatgpt\.exe"? --hook$' })
        if ($kept.Count -eq $before.Count) { $groups += ,$group }
        elseif ($kept.Count) { $group['hooks'] = $kept; $groups += ,$group }
    }
    if ($groups.Count) { $config['hooks'][$event] = $groups } else { $config['hooks'].Remove($event) }
}
if (!$Remove) {
    foreach ($event in $events) {
        $handler = [ordered]@{ type = 'command'; command = "`"$exe`" --hook"; timeout = 3 }
        $config['hooks'][$event] = @(@($config['hooks'][$event]) + @([ordered]@{ hooks = @($handler) }) | Where-Object { $null -ne $_ })
    }
}
$fullPath = [IO.Path]::GetFullPath($HooksFile)
[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($fullPath)) | Out-Null
if (Test-Path -LiteralPath $fullPath) { Copy-Item -LiteralPath $fullPath -Destination "$fullPath.pebbly-backup-$(Get-Date -Format 'yyyyMMdd-HHmmss-ffff')" }
$json = ConvertTo-Json -InputObject $config -Depth 50
[IO.File]::WriteAllText($fullPath, $json, [Text.UTF8Encoding]::new($false))
if ($Remove) { Write-Output 'Pebbly Work hooks removed. Unrelated hooks were preserved.' }
else { Write-Output 'Work hooks configured. In ChatGPT desktop open Settings > Hooks (or Review hooks) and review/trust the Pebbly definitions. They emit {} only and never approve, deny or change tools. Restart/resume a local task if needed. Keep the desktop watcher running.' }

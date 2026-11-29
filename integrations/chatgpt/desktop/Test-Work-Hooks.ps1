$ErrorActionPreference = 'Stop'
$fixture = Join-Path ([IO.Path]::GetTempPath()) "pebbly-hook-test-$([guid]::NewGuid().ToString('N'))"
[IO.Directory]::CreateDirectory($fixture) | Out-Null
try {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Install-Work-Hooks.ps1') -Destination $fixture
    [IO.File]::WriteAllText((Join-Path $fixture 'pebbly-chatgpt.exe'), 'fixture only; never executed')
    $config = Join-Path $fixture 'hooks.json'
    $original = '{"description":"keep me","hooks":{"PreToolUse":[{"matcher":"custom","hooks":[{"type":"command","command":"custom.exe --flag","timeout":19}]},{"matcher":"empty","hooks":[]}]}}'
    [IO.File]::WriteAllText($config, $original)
    $installer = Join-Path $fixture 'Install-Work-Hooks.ps1'
    & $installer -HooksFile $config | Out-Null
    & $installer -HooksFile $config | Out-Null
    $saved = Get-Content -LiteralPath $config -Raw | ConvertFrom-Json -AsHashtable
    if ($saved.description -ne 'keep me') { throw 'Lost unrelated metadata' }
    if ($saved.hooks.PreToolUse.Count -ne 3) { throw 'Install was not idempotent or dropped an unrelated group' }
    if ($saved.hooks.PreToolUse[0].hooks[0].command -ne 'custom.exe --flag') { throw 'Changed an unrelated handler' }
    if ($saved.hooks.Stop -isnot [array] -or $saved.hooks.Stop[0].hooks -isnot [array]) { throw 'Config groups/handlers must remain JSON arrays' }
    & $installer -HooksFile $config -Remove | Out-Null
    $restored = Get-Content -LiteralPath $config -Raw | ConvertFrom-Json -AsHashtable
    if ($restored.hooks.Count -ne 1 -or $restored.hooks.PreToolUse.Count -ne 2) { throw 'Removal damaged unrelated hooks' }
    if (@(Get-ChildItem -LiteralPath $fixture -Filter '*.pebbly-backup-*').Count -lt 3) { throw 'Missing backups' }
    Write-Output 'Work hook installer: preserve / idempotent / arrays / remove / backup checks passed.'
} finally {
    # Delete only individual generated files, then the now-empty fixture directory.
    Get-ChildItem -LiteralPath $fixture -File | ForEach-Object { Remove-Item -LiteralPath $_.FullName }
    Remove-Item -LiteralPath $fixture
}

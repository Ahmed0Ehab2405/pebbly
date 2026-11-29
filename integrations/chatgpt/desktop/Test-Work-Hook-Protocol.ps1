param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
$fixture = Join-Path ([IO.Path]::GetTempPath()) "pebbly-hook-protocol-$([guid]::NewGuid().ToString('N'))"
[IO.Directory]::CreateDirectory($fixture) | Out-Null
$savedLocalAppData = $env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA = $fixture
    $events = @(
        @{ hook_event_name='UserPromptSubmit'; session_id='test-session'; turn_id='one'; prompt='PRIVATE_PROMPT' },
        @{ hook_event_name='PreToolUse'; session_id='test-session'; turn_id='one'; tool_use_id='a'; tool_name='Bash'; tool_input=@{command='cargo test PRIVATE_SECRET'} },
        @{ hook_event_name='PermissionRequest'; session_id='test-session'; turn_id='one'; tool_name='Bash' },
        @{ hook_event_name='PostToolUse'; session_id='test-session'; turn_id='one'; tool_use_id='a'; tool_name='Bash'; tool_response=@{exit_code=1; output='PRIVATE_OUTPUT'} },
        @{ hook_event_name='Stop'; session_id='test-session'; turn_id='one'; last_assistant_message='PRIVATE_ANSWER' }
    )
    foreach ($event in $events) {
        $reply = ($event | ConvertTo-Json -Depth 10 -Compress) | & $Exe --hook
        if ($LASTEXITCODE -ne 0 -or ($reply -join '').Trim() -ne '{}') { throw 'Hook must exit zero with only empty JSON; never decide or add context.' }
    }
    $mailbox = Join-Path $fixture 'Pebbly\chatgpt-hooks'
    $files = @(Get-ChildItem -LiteralPath $mailbox -Filter '*.json')
    if ($files.Count -ne 1) { throw 'Expected one opaque per-session mailbox file' }
    $raw = Get-Content -LiteralPath $files[0].FullName -Raw
    $state = $raw | ConvertFrom-Json
    if ($state.phase -ne 'ended' -or $state.revision -ne 5 -or $state.failures -ne 1) { throw 'Reducer/atomic replacement did not preserve state' }
    if ($raw -match 'PRIVATE_|test-session|cargo test') { throw 'Private payload leaked into the mailbox' }
    $invalidReply = 'not-json' | & $Exe --hook
    if (($invalidReply -join '').Trim() -ne '{}' -or $LASTEXITCODE -ne 0) { throw 'Malformed hook input must fail open without affecting the task' }
    Write-Output 'Native hook protocol: atomic updates / privacy / failures / neutral stdout checks passed.'
} finally {
    $env:LOCALAPPDATA = $savedLocalAppData
    # No recursive deletion: remove only files we just created and empty directories.
    $mailbox = Join-Path $fixture 'Pebbly\chatgpt-hooks'
    if (Test-Path -LiteralPath $mailbox) {
        Get-ChildItem -LiteralPath $mailbox -File | ForEach-Object { Remove-Item -LiteralPath $_.FullName }
        Remove-Item -LiteralPath $mailbox
        Remove-Item -LiteralPath (Join-Path $fixture 'Pebbly')
    }
    Remove-Item -LiteralPath $fixture
}

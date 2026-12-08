#Requires -Version 7.5
<#
.SYNOPSIS
  Call zt MCP tools from a book-digest script. Dot-source it: . (Join-Path $PSScriptRoot 'zt-calls.ps1')

.DESCRIPTION
  Invoke-Zt runs an array of zt calls and returns the JSON result of each read call, in order.
  It throws when the command fails or a call returns `N error`.

  The helper writes UTF-8. PowerShell decodes a child's output with [Console]::OutputEncoding,
  which is the console's code page (GBK on this machine) unless a script sets it. Decoded as GBK,
  a Chinese excerpt can swallow a quote and break the JSON, so this file sets UTF-8 for every
  script that loads it.
#>
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

# zt-check (tools/zt-check, installed by scripts/install-zt-check.ps1) is the one Card quality
# check: the Card language/structural rules R2 to R21 and the Card layer rules I, E, F, L. Invoke-ZtCheck takes
# the parameter names the scripts use (-Json, -Model, -Addresses, -Cards, -Log, -Book, -Rules,
# -Setting, -Level, -RequireExplain, -SkipShared, -MaxSentences, ...) and returns zt-check's
# lines: one per fault, then `faults: N`. It throws when zt-check does not run.
$script:ZtCheck = (Get-Command zt-check -ErrorAction SilentlyContinue).Source
function Invoke-ZtCheck {
    param(
        [string]$Json = '', [string]$Model = '', [string]$Addresses = '', [string]$Cards = '', [string]$Log = '',
        [string]$Book = '', [string]$Rules = '', [string]$Setting = '', [string]$Level = '',
        [switch]$RequireExplain, [switch]$SkipShared,
        [int]$MaxSentences = 12, [int]$MaxChars = 400, [int]$MaxSteps = 6, [int]$MaxExplainSentences = 16,
        [int]$MaxExplainChars = 600, [int]$MinIdeaChars = 40, [int]$MaxIdeaChars = 300, [int]$MinReason = 8
    )
    if (-not $script:ZtCheck) { throw 'zt-check is not installed: run scripts\install-zt-check.ps1' }
    $a = if ($Json) { @('--json', $Json) } elseif ($Model) { @('--model', $Model) } elseif ($Addresses) { @('--addresses', $Addresses) } else { @('--cards', $Cards) }
    if ($Log) { $a += @('--log', $Log) }
    if ($Book) { $a += @('--book', $Book) }
    if ($Rules) { $a += @('--rules', $Rules) }
    if ($Setting) { $a += @('--setting', $Setting) }
    if ($Level) { $a += @('--level', $Level) }
    if ($RequireExplain) { $a += '--require-explain' }
    if ($SkipShared) { $a += '--skip-shared' }
    $a += @('--max-sentences', $MaxSentences, '--max-chars', $MaxChars, '--max-steps', $MaxSteps,
        '--max-explain-sentences', $MaxExplainSentences, '--max-explain-chars', $MaxExplainChars,
        '--min-idea-chars', $MinIdeaChars, '--max-idea-chars', $MaxIdeaChars, '--min-reason', $MinReason)
    $out = @(& $script:ZtCheck @a 2>&1 | ForEach-Object { [string]$_ })
    if (-not @($out | Where-Object { $_ -match '^faults: \d+$' }).Count) { throw "zt-check did not run: $($out -join ' | ')" }
    $out
}

$script:ZtRepoHelper = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\skills\zt\scripts\zt-mcp.ps1')).ProviderPath
$script:ZtHelper = $script:ZtRepoHelper

# Direct reads. Starting the helper costs a new pwsh and a new `zt mcp` per call (about 0.8 s). A
# batch of read-only calls goes instead to one long-lived `zt mcp` per PowerShell process (per
# runspace), with the helper's read output and its stop-at-first-error rule. Other fixture batches
# go directly to the same `zt-digest open-call` the repo helper runs, when available. A replacement
# helper (a test's fault or race seam) gets every call. ZT_CALLS_DIRECT=0 also routes all calls there.
$script:ZtReadTools = @('list_workspaces', 'list_trees', 'get_tree', 'get_card', 'get_model', 'get_hub', 'list_hubs', 'list_links', 'list_broken_links', 'search_cards')
$script:ZtDirectOk = [bool](Select-String -LiteralPath $script:ZtHelper -SimpleMatch 'zt-calls: direct reads' -Quiet)
$script:ZtServer = $null
function Close-ZtServer {
    $server = $script:ZtServer.process
    $script:ZtServer = $null
    if ($server) { try { $server.StandardInput.Close(); if (-not $server.WaitForExit(3000)) { $server.Kill() } } catch { } }
}
function Start-ZtServer {
    $zt = (Get-Command zt -ErrorAction Stop).Source
    $start = [Diagnostics.ProcessStartInfo]::new($zt, 'mcp')
    $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true
    $start.UseShellExecute = $false
    $start.StandardInputEncoding = [Text.UTF8Encoding]::new($false); $start.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
    $server = [Diagnostics.Process]::Start($start)
    # stderr is not read; a full stderr pipe must not block the server.
    $server.BeginErrorReadLine()
    $script:ZtServer = @{ process = $server; config = [string]$env:ZT_CONFIG_DIR; next = 1 }
    Send-ZtServer @{ jsonrpc = '2.0'; id = 0; method = 'initialize'; params = @{ protocolVersion = '2025-06-18' } }
    $null = Receive-ZtServer 0
    Send-ZtServer @{ jsonrpc = '2.0'; method = 'notifications/initialized' }
}
function Send-ZtServer($message) {
    $server = $script:ZtServer.process
    if ($server.HasExited) { throw [IO.IOException]::new('zt mcp exited') }
    $server.StandardInput.WriteLine(($message | ConvertTo-Json -Depth 50 -Compress))
    $server.StandardInput.Flush()
}
function Receive-ZtServer($id) {
    $server = $script:ZtServer.process
    while ($null -ne ($line = $server.StandardOutput.ReadLine())) {
        $reply = $line | ConvertFrom-Json -AsHashtable -DateKind String
        if ($reply.id -eq $id) { return $reply }
    }
    throw [IO.IOException]::new('zt mcp closed')
}
function Invoke-ZtDirect($calls) {
    if (-not $script:ZtServer -or $script:ZtServer.process.HasExited -or $script:ZtServer.config -cne [string]$env:ZT_CONFIG_DIR) { Close-ZtServer; Start-ZtServer }
    $values = [Collections.Generic.List[object]]::new()
    for ($i = 0; $i -lt $calls.Count; $i++) {
        $id = $script:ZtServer.next++
        Send-ZtServer @{ jsonrpc = '2.0'; id = $id; method = 'tools/call'; params = @{ name = $calls[$i].tool; arguments = ($calls[$i].arguments ?? @{}) } }
        $reply = Receive-ZtServer $id
        $text = ($reply.result.content | ForEach-Object { $_.text }) -join "`n"
        if ($reply.error -or $reply.result.isError) {
            $message = $reply.error.message ?? $text
            try { $message = ($message | ConvertFrom-Json -AsHashtable).error ?? $message } catch { }
            throw "zt-mcp failed: $i error $($message -replace '\s*\r?\n\s*', ' ')"
        }
        # As the helper: a read prints its result as compact JSON, and Invoke-Zt returns objects only.
        if ($text.TrimStart().StartsWith('{')) { $values.Add(($text | ConvertFrom-Json -DateKind String)) }
    }
    , $values.ToArray()
}

function Invoke-Zt($calls) {
    $calls = @($calls)
    $direct = $script:ZtDirectOk -and $env:ZT_CALLS_DIRECT -ne '0' -and
        (Resolve-Path -LiteralPath $script:ZtHelper -ErrorAction SilentlyContinue).ProviderPath -eq $script:ZtRepoHelper
    if ($direct -and $calls.Count -and
        -not @($calls | Where-Object { $_.tool -cnotin $script:ZtReadTools }).Count -and
        (ConvertTo-Json -InputObject $calls -Depth 10 -Compress) -notmatch '@@\d') {
        # A read changes nothing, so a batch that hit a dead server runs again on a new one.
        try { $values = Invoke-ZtDirect $calls } catch [IO.IOException] { Close-ZtServer; $values = Invoke-ZtDirect $calls }
        return $values
    }
    # open-call: Invoke-Zt is the tests' fixture path (only tests dot-source this file), which builds Topic
    # trees and hubs; every digest step writes through zt-digest itself, in the Literature scope
    # (docs/literature-only-digest-design.md).
    $json = $calls | ConvertTo-Json -Depth 10 -AsArray
    $exe = if ($direct) {
        $program = if ($env:ZT_DIGEST) { $env:ZT_DIGEST } else { 'zt-digest' }
        (Get-Command $program -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source
    }
    if ($exe -and (-not $IsWindows -or [IO.Path]::GetExtension($exe) -eq '.exe')) {
        $start = [Diagnostics.ProcessStartInfo]::new($exe, 'open-call -')
        $start.WorkingDirectory = $ExecutionContext.SessionState.Path.CurrentFileSystemLocation.ProviderPath
        $start.UseShellExecute = $false
        $start.RedirectStandardInput = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $utf8 = [Text.UTF8Encoding]::new($false)
        $start.StandardInputEncoding = $utf8
        $start.StandardOutputEncoding = $utf8
        $start.StandardErrorEncoding = $utf8
        $proc = $null
        try {
            $proc = [Diagnostics.Process]::Start($start)
            $output = $proc.StandardOutput.ReadToEndAsync()
            $errors = $proc.StandardError.ReadToEndAsync()
            try { $proc.StandardInput.Write([string]$json) } finally { $proc.StandardInput.Close() }
            $stdout = $output.GetAwaiter().GetResult()
            $stderr = $errors.GetAwaiter().GetResult()
            $proc.WaitForExit()
            $code = $proc.ExitCode
        } catch {
            throw "zt-mcp failed: $($_.Exception.Message)"
        } finally {
            if ($proc) {
                $proc.StandardOutput.Dispose()
                $proc.StandardError.Dispose()
                $proc.Dispose()
            }
        }
        if ($stderr) { [Console]::Error.Write($stderr) }
        $reader = [IO.StringReader]::new($stdout)
        $lines = @(while ($null -ne ($line = $reader.ReadLine())) { $line })
    } else {
        $lines = @($json | pwsh -NoProfile -File $script:ZtHelper open-call -)
        $code = $LASTEXITCODE
    }
    if ($code -ne 0) { throw "zt-mcp failed: $($lines -join ' | ')" }
    foreach ($line in $lines) {
        if ($line -match '^\d+ (\{.*)$') { $Matches[1] | ConvertFrom-Json -DateKind String }
        elseif ($line -match '^\d+ error (.*)$') { throw "zt: $($Matches[1])" }
    }
}

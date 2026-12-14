#Requires -Version 7.5
<#
.SYNOPSIS
  The digest layers' deterministic steps (layer-steps.ps1, #175): one script call runs a whole chain and prints
  one compact JSON line.

.DESCRIPTION
  A stand-in zt-digest answers the tool's commands from a small table, so the suite proves the step's own
  behaviour without an archive, a model or a provider:
  - `start` claims a bounded block, runs each held unit's start (digest, link) or the layer's plan
    (events, findings, explain, terms), lists the DeepSeek jobs and saves units, starts and jobs;
  - a claim that fails is tried three times, and a claim line that lost its units is answered from the ledger
    by owner;
  - the Cards layer's `start` claims and finishes a block in one command;
  - `apply` writes the explanation drafts and lists the fix jobs;
  - `finish` records every held unit's checked completion, faults the rest, runs the layer's apply/report and
    the ledger gate, and stops with the owner's typed `card_locked` refusal.
#>
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$here = $PSScriptRoot
$script = Join-Path (Split-Path $here -Parent) 'layer-steps.ps1'
$failed = 0
$ok = 0
function Assert([bool]$condition, [string]$name) {
    if ($condition) { $script:ok++; Write-Host "ok: $name" } else { $script:failed++; Write-Host "FAIL: $name" }
}
$scratch = Join-Path ([IO.Path]::GetTempPath()) "layer-steps-test-$PID"
if (Test-Path $scratch) { Remove-Item -Recurse -Force $scratch }
$tool = Join-Path $scratch 'fake-zt-digest.ps1'
$out = Join-Path $scratch 'out'
New-Item -ItemType Directory -Force $out | Out-Null
$calls = Join-Path $scratch 'calls.txt'
$count = Join-Path $scratch 'claim-count.txt'
$toolBody = @'
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Rest)
$ErrorActionPreference = 'Stop'
$args2 = $Rest
$flat = $args2 -join ' '
Add-Content -LiteralPath $env:LS_CALLS -Value $flat -Encoding utf8
$cmd = "$($args2[0]) $($args2[1])"
$layer = ''
if (($args2 -join ' ') -match '-Layer (\w+)') { $layer = $Matches[1]; Set-Content -LiteralPath $env:LS_LAYER -Value $layer }
elseif (Test-Path -LiteralPath $env:LS_LAYER) { $layer = (Get-Content -LiteralPath $env:LS_LAYER -Raw).Trim() }
function Units([string]$l) {
    switch ($l) {
        'digest' { return @(@{ id = 'digest/g001@1'; layer = 'digest'; token = 1; input_hash = 'ih-1' }, @{ id = 'digest/g002@1'; layer = 'digest'; token = 2; input_hash = 'ih-2' }) }
        'link' {
            if ($env:LS_LINK_JOBS) { return @(1..4 | ForEach-Object { @{ id = ('link/g{0:D3}@1' -f $_); layer = 'link'; token = 1; input_hash = "ih-l$_" } }) }
            return @(@{ id = 'link/g001@1'; layer = 'link'; token = 1; input_hash = 'ih-l1' })
        }
        'events' {
            # autor2004will: one start claims the whole queue, 20 Event units.
            if ($env:LS_EVENT_UNITS) { return @(1..[int]$env:LS_EVENT_UNITS | ForEach-Object { @{ id = ('events/g{0:D3}@1' -f $_); layer = 'events'; token = $_; input_hash = "ih-e$_" } }) }
            return @(@{ id = 'events/g001@1'; layer = 'events'; token = 1; input_hash = 'ih-e1' })
        }
        'findings' { return @(@{ id = 'findings/g001@1'; layer = 'findings'; token = 1; input_hash = 'ih-f1' }) }
        'explain' { return @(@{ id = 'explain/g001-m0000@1'; layer = 'explain'; token = 1; input_hash = 'ih-x1'; inputs = @{ model = 'Key/2|c' } }) }
        'terms' { return @(@{ id = 'terms/book@1'; layer = 'terms'; token = 1; input_hash = 'ih-t1' }) }
    }
    return @()
}
switch -Regex ($cmd) {
    '^ledger reclaim' {
        if ($env:LS_RELEASE_FAIL) { Write-Output 'zt-digest ledger: recent activity'; exit 1 }
        if ($env:LS_RELEASE_RECENT) {
            $rf = Join-Path $env:LS_OUT 'release-recent-count.txt'
            $k = 0
            if (Test-Path -LiteralPath $rf) { $k = [int](Get-Content -LiteralPath $rf -Raw) }
            $k++
            Set-Content -LiteralPath $rf -Value $k
            if ($k -le [int]$env:LS_RELEASE_RECENT) {
                Write-Output (ConvertTo-Json -Compress -Depth 6 @{ schema_version = 1; reclaimed = @(); blocked = @(); skipped = @(@{ unit = 'digest/g001@1'; reason = 'claim_recent' }) })
                exit 0
            }
        }
        if ($env:LS_RELEASED) { Set-Content -LiteralPath $env:LS_RELEASED -Value 'released' }
        Write-Output (ConvertTo-Json -Compress -Depth 6 @{ schema_version = 1; reclaimed = @(@{ unit = 'digest/g001@1'; state = 'ready'; released = $true }); blocked = @(); skipped = @() })
        exit 0
    }
    '^ledger next' {
        if ($env:LS_HELD_RELEASE -and -not (Test-Path -LiteralPath $env:LS_RELEASED)) { Write-Output (ConvertTo-Json -Compress @{ schema_version = 1; layer = $layer; units = @() }); exit 0 }
        $n = 0
        if (Test-Path -LiteralPath $env:LS_COUNT) { $n = [int](Get-Content -LiteralPath $env:LS_COUNT -Raw) }
        $n++
        Set-Content -LiteralPath $env:LS_COUNT -Value $n
        if ($env:LS_CLAIM_FAIL -and $n -le [int]$env:LS_CLAIM_FAIL) { Write-Output 'zt-digest ledger: archive changed while checking preparation'; exit 1 }
        if ($env:LS_CLAIM_STRING) { Write-Output (ConvertTo-Json -Compress @{ schema_version = 1; layer = $layer; units = "(2 units claimed)" }); exit 0 }
        if ($env:LS_NO_UNITS) { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; layer = $layer; units = @() }); exit 0 }
        $got = @(Units $layer)
        if ($env:LS_PAGES -and [int]$env:LS_PAGES -gt 1) {
            $extra = @()
            for ($p = 2; $p -le [int]$env:LS_PAGES; $p++) {
                foreach ($u in $got) {
                    $gnum = [int]([regex]::Match($u.id, 'g(\d+)').Groups[1].Value) + (($p - 1) * $got.Count)
                    $extra += @{ id = ($u.id -replace 'g\d+', ('g{0:D3}' -f $gnum)); layer = $u.layer; token = $u.token; input_hash = "$($u.input_hash)-p$p" }
                }
            }
            $got = $got + $extra
        }
        Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; layer = $layer; units = $got })
        exit 0
    }
    '^ledger status' {
        $held = ($args2 -join ' ') -match '-Held'
        $u = @(Units $layer)
        if ($env:LS_HELD_RELEASE -and -not $held -and -not (Test-Path -LiteralPath $env:LS_RELEASED)) { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; units = @($u | ForEach-Object { @{ id = $_.id; token = $_.token; state = 'claimed' } }) }); exit 0 }
        if ($held) { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; units = $u }) }
        else {
            $tokOverride = if ($env:LS_STATE_TOKEN) { [int]$env:LS_STATE_TOKEN } else { $null }
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; units = @($u | ForEach-Object { @{ id = $_.id; token = $(if ($null -ne $tokOverride) { $tokOverride } else { $_.token }); state = $(if ($env:LS_STATE) { $env:LS_STATE } else { 'done' }); input_hash = $_.input_hash } }) })
        }
        exit 0
    }
    '^ledger gate' {
        if ($env:LS_GATE_UNREADABLE) { Write-Output 'zt-digest ledger: sqlite busy'; exit 1 }
        $open = if ($env:LS_GATE_OPEN) { [int]$env:LS_GATE_OPEN } else { 0 }
        if ($env:LS_GATE_AFTER_FAIL -and (Test-Path -LiteralPath $env:LS_GATE_AFTER_FAIL)) { $open = 1 }
        Write-Output (ConvertTo-Json -Compress @{ complete = ($open -eq 0); counts = @{ total = 2 + $open; done = 2; failed = 0; open = $open } })
        exit 0
    }
    '^ledger fail' {
        $flat = $args2 -join ' '
        Add-Content -LiteralPath $env:LS_CALLS -Value "FAULT $flat" -Encoding utf8
        if ($env:LS_GATE_AFTER_FAIL) { Set-Content -LiteralPath $env:LS_GATE_AFTER_FAIL -Value 'failed' }
        if ($flat -match 'card_locked|check_failed') { Write-Output (ConvertTo-Json -Compress @{ state = 'failed' }) } else { Write-Output (ConvertTo-Json -Compress @{ state = 'retry' }) }
        exit 0
    }
    '^group-start|^link-start' {
        $isLink = $flat -match '^link-start'
        $kind = if ($isLink) { 'link_start_batch' } else { 'group_start_batch' }
        $uFile = [regex]::Match($flat, '-UnitsFile\s+(\S+)').Groups[1].Value
        $inUnits = if ($uFile -and (Test-Path -LiteralPath $uFile)) { @(Get-Content -LiteralPath $uFile -Raw -Encoding utf8 | ConvertFrom-Json -Depth 16) } else { @() }
        if ($env:LS_START_FAIL -and [int]$env:LS_START_FAIL -gt 3) {
            $errRes = @($inUnits | ForEach-Object { @{ unit = $_.id; token = $_.token; group = [int]([regex]::Match($_.id, 'g(\d+)').Groups[1].Value); status = 'error'; error = 'read_view_changed: failed after 3 retries' } })
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = $kind; ok = $false; units = $errRes.Count; started = 0; failed = $errRes.Count; not_run = 0; results = $errRes; file = '' })
            exit 0
        }
        $entries = @(); $fullUnits = @()
        foreach ($u in $inUnits) {
            $n = [int]([regex]::Match($u.id, 'g(\d+)').Groups[1].Value)
            $g = '{0:D3}' -f $n
            if ($env:LS_LINK_JOBS) {
                $job = Join-Path $env:LS_OUT "job-$g.json"
                $draft = "C:/s/link-draft-g$g.json"
                Set-Content -LiteralPath $job -Value (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; expected_jobs = 1; jobs = @(@{ id = "link-g$g-t1"; kind = 'link'; gaps = [int]$env:LS_LINK_GAPS; files = @('C:/s/link-prefix.md', "C:/s/link-g$g.md", "C:/s/link-job-g$g.md"); prompt = "write $draft"; output = $draft; permissions = @{ archive_read = $true; archive_write = $false } }) }) -Encoding utf8
            } else {
                $job = Join-Path $env:LS_OUT "job-$g.json"
                $draft = Join-Path $env:LS_OUT "draft-$g.json"
                Set-Content -LiteralPath $job -Value (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; jobs = @(@{ id = "j$n"; files = @(); prompt = 'p' }); expected_jobs = 1 }) -Encoding utf8
            }
            $entry = @{ unit = $u.id; token = $u.token; group = $n; status = 'started'; job = $job; draft = $draft; input_hash = "$($u.input_hash)"; expected_jobs = 1; recovered = $false }
            $entries += $entry
            $fullUnits += @{ unit = $u.id; token = $u.token; group = $n; status = 'started'; result = @{ schema_version = 1; job = $job; draft = $draft; expected_jobs = 1; recovered = $false } }
        }
        $batchFile = Join-Path $env:LS_OUT "$kind.json"
        Set-Content -LiteralPath $batchFile -Value (ConvertTo-Json -Compress -Depth 12 @{ schema_version = 1; kind = $kind; units = $fullUnits }) -Encoding utf8
        Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = $kind; ok = $true; units = $entries.Count; started = $entries.Count; failed = 0; not_run = 0; results = $entries; file = $batchFile })
        exit 0
    }
    '^group-finish|^link-finish' {
        $isLink = $flat -match '^link-finish'
        $kind = if ($isLink) { 'link_finish_batch' } else { 'digest_finish_batch' }
        $uFile = [regex]::Match($flat, '-UnitsFile\s+(\S+)').Groups[1].Value
        $inUnits = if ($uFile -and (Test-Path -LiteralPath $uFile)) { @(Get-Content -LiteralPath $uFile -Raw -Encoding utf8 | ConvertFrom-Json -Depth 16) } else { @() }
        if ($env:LS_LOCK) {
            $first = $inUnits[0]
            $res = @(@{ unit = $first.id; token = $first.token; status = 'failed'; code = 'card_locked'; cause = 'the Literature tree Key is locked by the owner'; recorded = $true })
            if ($inUnits.Count -gt 1) {
                $res += @($inUnits[1..($inUnits.Count - 1)] | ForEach-Object { @{ unit = $_.id; token = $_.token; status = 'not_run' } })
            }
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = $kind; ok = $false; units = $res.Count; done = 0; failed = 1; not_run = ($res.Count - 1); stop_reason = 'card_locked'; code = 'card_locked'; error = 'card_locked'; message = 'the Literature tree Key is locked by the owner'; refusal = @{ code = 'card_locked'; tree = 'Key'; lock_id = 'lk-1'; message = 'the Literature tree Key is locked by the owner' }; results = $res })
            exit 2
        }
        $res = @()
        foreach ($u in $inUnits) {
            $n = [int]([regex]::Match($u.id, 'g(\d+)').Groups[1].Value)
            if ($isLink) {
                $res += @{ unit = $u.id; token = $u.token; group = $n; status = 'done'; disposition = 'linked'; changed = @('Key/1|a', 'Key/1|b'); counts = @{ owned = 3; gaps = 2; skipped = 1; linked = 1; linked_from = 0; already_linked = 1; no_link = 1 }; quality = @{ rules = 'L1,L2'; faults = 0; checked = 3 } }
            } else {
                $res += @{ unit = $u.id; token = $u.token; group = $n; status = 'done'; disposition = 'verified'; owned = 1 }
            }
        }
        Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = $kind; ok = $true; units = $res.Count; done = $res.Count; partial = 0; retry = 0; failed = 0; not_run = 0; results = $res })
        exit 0
    }
    '^finish-batch' {
        if ($env:LS_REFUSE) { Write-Output 'zt-digest finish-batch: refused by archive'; exit 2 }
        if ($env:LS_BATCH_LOCK) {
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = 'finish_batch'; units = 2; done = 0; failed = 1; not_run = 1; claimed = 2; stop_reason = 'card_locked'; code = 'card_locked'; error = 'card_locked'; message = 'the Literature tree Key is locked by the owner'; refusal = @{ code = 'card_locked'; tree = 'Key'; lock_id = 'lk-2'; message = 'the Literature tree Key is locked by the owner' }; results = @(@{ unit = "$layer/g001@1"; token = 1; status = 'failed'; code = 'card_locked' }, @{ unit = "$layer/g002@1"; token = 2; status = 'not_run' }) })
            exit 2
        }
        $claimed = 0
        $results = @(@{ unit = 'cards/g001@1'; token = 1; status = 'done'; disposition = 'verified' }, @{ unit = 'cards/g002@1'; token = 2; status = 'done'; disposition = 'verified' })
        if ($flat -match '-Layer cards') {
            $pages = if ($env:LS_PAGES) { [int]$env:LS_PAGES } else { 1 }
            $results = @(1..($pages * 2) | ForEach-Object { @{ unit = ('cards/g{0:D3}@1' -f $_); token = $_; status = 'done'; disposition = 'verified' } })
            $claimed = $results.Count
        }
        if ($flat -match '-UnitsFile\s+(\S+)') {
            $asked = @(Get-Content -LiteralPath $Matches[1] -Raw -Encoding utf8 | ConvertFrom-Json -Depth 16)
            $results = @($asked | ForEach-Object { @{ unit = $_.id; token = [int]$_.token; status = 'done'; disposition = 'verified' } })
        } elseif ($flat -match '-Units ([^ ]+)') {
            $asked = @($Matches[1] -split ',')
            $results = @($asked | ForEach-Object { $p = $_ -split ':'; @{ unit = $p[0]; token = [int]$p[1]; status = 'done'; disposition = 'verified' } })
        }
        Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = 'finish_batch'; units = $results.Count; done = $results.Count; claimed = $claimed; results = $results })
        exit 0
    }
    '^event |^finding ' {
        if (($args2 -join ' ') -match '-Step plan') {
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; step = 'plan'; candidates = 3; groups = 1; jobs = @(@{ id = 'ev-01'; files = @(); prompt = 'p' }) })
        }
        elseif (($args2 -join ' ') -match '-Step report') {
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; step = 'report'; jobs = 1; created = 1; merged = 0; linked = 1; refused = 0 })
        }
        else { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; step = 'apply'; applied_jobs = 1; created = 1; merged = 0; linked = 1; refused = @(); pending_jobs = 0 }) }
        exit 0
    }
    '^model ' {
        if (($args2 -join ' ') -match 'explain-apply') { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; applied = 2; refused = @(); blocked = @(); jobs = @(@{ id = 'x+2'; files = @(); prompt = 'p'; continue = 'x1' }) }) }
        elseif (($args2 -join ' ') -match 'explain-report') { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ models = @(@{ model = 'Key/2|c' }) }) }
        else { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; parts = 3; jobs = @(@{ id = 'x1'; files = @(); prompt = 'p' }) }) }
        exit 0
    }
    '^terms ' {
        if (($args2 -join ' ') -match '-Step apply') {
            if ($env:LS_TERMS_LOCK) {
                Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $false; code = 'card_locked'; error = 'card_locked'; message = 'the Literature tree Key is locked by the owner'; refusal = @{ code = 'card_locked'; tree = 'Key'; lock_id = 'lk-t1'; message = 'the Literature tree Key is locked by the owner' } })
                exit 2
            }
            if ($env:LS_TERMS_FAIL) {
                Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $false; error = $env:LS_TERMS_FAIL })
                exit 1
            }
            if ($env:LS_TERMS_VERIFY_ERR) {
                Write-Output 'zt-digest terms: completed Terms Card changed'
                exit 1
            }
            if ($env:LS_TERMS_UNREADABLE) {
                Write-Output '{"ok":true,"stat'
                exit 0
            }
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; state = 'done'; terms = 2; with_avoid = 1; card = 'Key/1|a' })
        }
        elseif (($args2 -join ' ') -match '-Step merge') { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; parts = 3; rows = 40; distinct = 31; jobs = @(@{ id = 'terms-merge'; files = @(); prompt = 'm' }) }) }
        else { Write-Output (ConvertTo-Json -Compress -Depth 8 @{ ok = $true; jobs = @(@{ id = 'terms'; files = @(); prompt = 'p' }) }) }
        exit 0
    }
}
Write-Output (ConvertTo-Json -Compress @{ ok = $true })
exit 0
'@
Set-Content -LiteralPath $tool -Value $toolBody -Encoding utf8
$env:LS_CALLS = $calls
$env:LS_COUNT = $count
$env:LS_OUT = $out
$env:LS_LAYER = (Join-Path $scratch 'layer.txt')
$env:LS_PAGES = '1'

function Step([string[]]$argv) {
    Remove-Item -LiteralPath $count -ErrorAction SilentlyContinue
    $text = & pwsh -NoProfile -File $script @argv 2>&1
    $code = $LASTEXITCODE
    $lines = @($text | ForEach-Object { "$_".Trim() } | Where-Object { $_ })
    $line = if ($lines.Count) { $lines[-1] } else { '' }
    $json = if ($line.StartsWith('{')) { $line | ConvertFrom-Json -Depth 16 } else { $null }
    [pscustomobject]@{ code = $code; json = $json; last = $line; text = (@($text) -join ' | ') }
}
# #180: every step of the script answers one compact line: at most 400 characters, a boolean top-level `ok`, and
# the detail file it names exists.
function Assert-Line([object]$r, [string]$name) {
    Assert ($r.last.Length -gt 0 -and $r.last.Length -le 400) "compact ${name}: the last line is at most 400 characters ($($r.last.Length))"
    Assert ($r.json -and $r.json.ok -is [bool]) "compact ${name}: the last line has a boolean top-level ok"
    Assert ($r.json -and $r.json.detail -and (Test-Path -LiteralPath $r.json.detail)) "compact ${name}: the line names its detail file and it exists"
}
$common = @('-Out', $out, '-Tool', $tool)

# 1. start: the digest layer claims two units, runs each group-start, lists both jobs.
$start = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest', '-Lease', '7200') + $common)
Assert-Line $start 'digest start'
Assert ($start.json -and $start.json.ok -eq $true -and $start.json.units -eq 2 -and $start.json.jobs -eq 2 -and $start.json.gate_complete -eq $true) "digest start: two units claimed and two jobs listed ($($start.text))"
Assert (-not $start.json.PSObject.Properties['gate'] -and [int]$start.json.units -eq 2) 'digest start: the line carries no nested gate and its units are one count'
$units = Get-Content -Raw (Join-Path $out 'layer-steps\digest\units.json') | ConvertFrom-Json
$jobs = Get-Content -Raw (Join-Path $out 'layer-steps\digest\jobs.json') | ConvertFrom-Json
Assert (@($units).Count -eq 2 -and @($jobs).Count -eq 2 -and @($jobs)[0].unit -eq 'digest/g001@1' -and @($jobs)[0].token -eq 1) 'digest start: units and jobs carry each job''s own unit and token'
$all = Get-Content -LiteralPath $calls -Raw
Assert (($all -split "`n" | Where-Object { $_ -match '^ledger next .*-Layer digest -All -Brief -Owner digest -Lease 7200' }).Count -eq 1) 'digest start: one -All claim command carries the owner and the two-hour lease'
Assert (($all -split "`n" | Where-Object { $_ -match '^group-start .*-UnitsFile ' }).Count -eq 1) 'digest start: one batch group-start runs for all held groups'

# 2. finish: all held units complete in one batch command, then the gate.
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$finish = Step (@('-Step', 'finish', '-Layer', 'digest', '-Owner', 'digest') + $common)
Assert-Line $finish 'digest finish'
Assert ($finish.json -and $finish.json.ok -eq $true -and [int]$finish.json.done -eq 2 -and -not $finish.json.PSObject.Properties['failed'] -and $finish.json.gate_complete -eq $true) "digest finish: both units complete and the gate settles ($($finish.text))"
$finishDetail = Get-Content -LiteralPath $finish.json.detail -Raw | ConvertFrom-Json
Assert (@($finishDetail.detail.results).Count -eq 2 -and @($finishDetail.detail.results)[0].unit -eq 'digest/g001@1') 'digest finish: the detail file keeps each unit''s own result'
$fin = Get-Content -LiteralPath $calls -Raw
Assert (($fin -split "`n" | Where-Object { $_ -match '^group-finish .*-UnitsFile ' }).Count -eq 1 -and ($fin -split "`n" | Where-Object { $_ -match '^ledger gate .*-Layer digest -Brief' }).Count -eq 1) 'digest finish: one batch group-finish runs, then the brief gate'

# 3. the Cards layer drains the whole queue in one finish-batch -All command, and propagates typed Lock refusals.
$cards = Step (@('-Step', 'start', '-Layer', 'cards', '-Owner', 'cards', '-Lease', '7200') + $common)
Assert-Line $cards 'cards start'
Assert ($cards.json -and $cards.json.ok -eq $true -and $cards.json.claimed -eq 2 -and $cards.json.done -eq 2) "cards start: one finish-batch -All claims and records the queue ($($cards.text))"
$cardCalls = Get-Content -LiteralPath $calls -Raw
$env:LS_PAGES = '3'
$pages = Step (@('-Step', 'start', '-Layer', 'cards', '-Owner', 'cards retry 2', '-Lease', '7200') + $common)
$env:LS_PAGES = '1'
Assert ($pages.json.ok -eq $true -and $pages.json.claimed -eq 6 -and $pages.json.done -eq 6) "cards queue: one start finishes every unit ($($pages.text))"
$env:LS_REFUSE = '1'
$refused = Step (@('-Step', 'start', '-Layer', 'cards', '-Owner', 'cards retry 3', '-Lease', '7200') + $common)
$env:LS_REFUSE = ''
Assert ($refused.json.ok -eq $false -and "$($refused.json.error)" -match 'refused') "cards queue: a refused command fails the step ($($refused.text))"
$env:LS_BATCH_LOCK = '1'
$cardsLocked = Step (@('-Step', 'start', '-Layer', 'cards', '-Owner', 'cards lock test', '-Lease', '7200') + $common)
$env:LS_BATCH_LOCK = ''
Assert ($cardsLocked.json.ok -eq $false -and $cardsLocked.json.code -eq 'card_locked' -and $cardsLocked.json.tree -eq 'Key' -and $cardsLocked.json.lock_id -eq 'lk-2') "cards queue: a typed Lock stops immediately with ok:false and refusal metadata ($($cardsLocked.text))"
Assert ($cardCalls -match 'finish-batch .*-Layer cards -All -Owner cards -Lease 7200') 'cards start: the claim-and-finish command uses -All with owner and lease'

# 4. the owner's Lock stops the finish step with the typed refusal and preserves lock metadata.
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_LOCK = '1'
$locked = Step (@('-Step', 'finish', '-Layer', 'digest', '-Owner', 'digest') + $common)
$env:LS_LOCK = ''
Assert-Line $locked 'digest finish locked'
Assert ($locked.json -and $locked.json.ok -eq $false -and $locked.json.code -eq 'card_locked' -and $locked.json.unit -eq 'digest/g001@1' -and $locked.json.tree -eq 'Key' -and $locked.json.lock_id -eq 'lk-1' -and $locked.json.message) "digest finish: the Lock stops the step with the typed refusal ($($locked.text))"

# 5. events: start plans the block and lists its job; finish applies, reports and records in one batch call.
$env:LS_NO_UNITS = ''
$events = Step (@('-Step', 'start', '-Layer', 'events', '-Owner', 'events') + $common)
Assert-Line $events 'events start'
Assert ($events.json -and $events.json.ok -eq $true -and $events.json.units -eq 1 -and $events.json.jobs -eq 1 -and $events.json.plan_candidates -eq 3 -and $events.json.plan_groups -eq 1) "events start: the plan runs and its job is listed ($($events.text))"
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$evFinish = Step (@('-Step', 'finish', '-Layer', 'events', '-Owner', 'events') + $common)
$evCalls = Get-Content -LiteralPath $calls -Raw
Assert-Line $evFinish 'events finish'
Assert ($evFinish.json -and $evFinish.json.ok -eq $true -and $evFinish.json.done -eq 1 -and -not $evFinish.json.PSObject.Properties['failed']) "events finish: the held unit's checked completion is recorded ($($evFinish.text))"
Assert ($evCalls -match 'event -Step apply -Staging .* -Apply' -and $evCalls -match 'event -Step report' -and $evCalls -match 'finish-batch .*-UnitsFile ') 'events finish: apply, report and the checked completion run in that one step'

# 5b. events finish of a whole queue (20 units): one finish-batch -UnitsFile call finishes all 20 units, and
#     a typed Lock inside finish-batch propagates ok:false immediately with intact refusal metadata.
$env:LS_EVENT_UNITS = '20'
Remove-Item -LiteralPath $env:LS_COUNT -ErrorAction SilentlyContinue
$evStart = Step (@('-Step', 'start', '-Layer', 'events', '-Owner', 'events') + $common)
Assert ($evStart.json -and $evStart.json.units -eq 20) "events start: the whole queue of 20 is held ($($evStart.text))"
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$evQueue = Step (@('-Step', 'finish', '-Layer', 'events', '-Owner', 'events') + $common)
$queueCalls = @((Get-Content -LiteralPath $calls) | Where-Object { $_ -match '^finish-batch' })
Assert-Line $evQueue 'events finish of 20'
Assert ($evQueue.json -and $evQueue.json.ok -eq $true -and $evQueue.json.done -eq 20 -and -not $evQueue.json.PSObject.Properties['failed']) "events finish: all 20 held units are recorded ($($evQueue.text))"
Assert ($queueCalls.Count -eq 1) "events finish: one finish-batch -UnitsFile call for all 20 units ($($queueCalls -join ' / '))"
$env:LS_BATCH_LOCK = '1'
$evLocked = Step (@('-Step', 'finish', '-Layer', 'events', '-Owner', 'events') + $common)
$env:LS_BATCH_LOCK = ''
$env:LS_EVENT_UNITS = ''
Assert ($evLocked.json.ok -eq $false -and $evLocked.json.code -eq 'card_locked' -and $evLocked.json.tree -eq 'Key' -and $evLocked.json.lock_id -eq 'lk-2') "events finish: typed Lock from finish-batch propagates ok:false ($($evLocked.text))"

# 6. explain: apply lists the fix jobs, and finish records the block.
$env:LS_NO_UNITS = ''
$ex = Step (@('-Step', 'start', '-Layer', 'explain', '-Owner', 'explain', '-Limits', '-MaxSentences 12 -MaxChars 400', '-MaxParts', '5') + $common)
Assert-Line $ex 'explain start'
Assert ($ex.json -and $ex.json.ok -eq $true -and $ex.json.units -eq 1 -and $ex.json.jobs -eq 1 -and $ex.json.plan_parts -eq 3) "explain start: the plan lists one explanation job ($($ex.text))"
$exCalls = Get-Content -LiteralPath $calls -Raw
Assert ($exCalls -match 'model -Step explain .*-MaxSentences 12 -MaxChars 400.*-Models Key/2\|c.*-MaxParts 5') 'explain start: the compile limits, the claimed models and the part cap reach the plan'
$apply = Step (@('-Step', 'apply', '-Layer', 'explain', '-Owner', 'explain', '-Limits', '-MaxSentences 12') + $common)
Assert-Line $apply 'explain apply'
Assert ($apply.json -and $apply.json.ok -eq $true -and $apply.json.jobs -eq 1 -and $apply.json.applied -eq 2 -and -not $apply.json.refused) "explain apply: the drafts are applied and the fix job is listed ($($apply.text))"
$fix = Get-Content -Raw (Join-Path $out 'layer-steps\explain\apply-jobs.json') | ConvertFrom-Json
Assert (@($fix).Count -eq 1 -and (Get-Content -Raw (Join-Path $out 'layer-steps\explain\apply-jobs.json')) -match 'continue.*x1' -and @($fix)[0].unit -eq 'explain/g001-m0000@1') 'explain apply: the fix job keeps its continue and the block''s unit'

# 7. terms: start plans the explorers, apply lists the one merge job, finish applies the table and completes the unit.
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$terms = Step (@('-Step', 'start', '-Layer', 'terms', '-Owner', 'terms') + $common)
$merge = Step (@('-Step', 'apply', '-Layer', 'terms', '-Owner', 'terms') + $common)
Assert-Line $merge 'terms merge'
Assert ($merge.json -and $merge.json.ok -eq $true -and $merge.json.jobs -eq 1 -and $merge.json.parts -eq 3 -and $merge.json.rows -eq 40 -and $merge.json.distinct -eq 31) "terms apply: the merge round lists the one merge job and the explorer counts ($($merge.text))"
$mergeJobs = Get-Content -Raw (Join-Path $out 'layer-steps\terms\apply-jobs.json') | ConvertFrom-Json
Assert (@($mergeJobs).Count -eq 1 -and @($mergeJobs)[0].id -eq 'terms-merge' -and @($mergeJobs)[0].unit -eq 'terms/book@1' -and @($mergeJobs)[0].token -eq 1) 'terms apply: the merge job carries the claimed unit and token'
# Test box run 2026-11-01 (hart1995firms, mode terms): a list of one job was saved as a bare object, and the Haiku
# manager, told to read a JSON array, started nothing. A job list is a JSON array whatever its length.
foreach ($name in @('layer-steps\terms\apply-jobs.json', 'layer-steps\terms\jobs.json', 'layer-steps\terms\units.json', 'layer-steps\explain\apply-jobs.json')) {
    $text = (Get-Content -Raw (Join-Path $out $name)).TrimStart()
    Assert ($text.StartsWith('[')) "a saved list is a JSON array, even with one entry ($name starts with '$($text.Substring(0, 1))')"
}
$termsFinish = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
Assert-Line $terms 'terms start'
Assert-Line $termsFinish 'terms finish'
Assert ($terms.json -and $terms.json.ok -eq $true -and $termsFinish.json -and $termsFinish.json.ok -eq $true -and $termsFinish.json.done -eq 1 -and $termsFinish.json.terms -eq 2 -and $termsFinish.json.card -eq 'Key/1|a' -and $termsFinish.json.with_avoid -eq 1) "terms: the plan and the apply complete the one unit, and the line carries the words-to-avoid count ($($termsFinish.text))"
$tCalls = Get-Content -LiteralPath $calls -Raw
Assert ($tCalls -match 'terms -Step plan -Staging .*-Token 1' -and $tCalls -match 'terms -Step merge -Staging .*-Token 1' -and $tCalls -match 'terms -Step apply -Staging .*-Token 1 -Apply') 'terms: the apply carries the claimed unit''s token'

# 7b. terms: the start forwards a positive explorer budget to plan.
$planCalls = @(Get-Content -LiteralPath $calls | Where-Object { $_ -like 'terms -Step plan *' })
Assert ($planCalls.Count -eq 1 -and $planCalls[0] -eq "terms -Step plan -Staging $out -Token 1") 'terms start: the default omits -ExploreChars from plan'

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$termsOverride = Step (@('-Step', 'start', '-Layer', 'terms', '-Owner', 'terms', '-ExploreChars', '45000') + $common)
$planCalls = @(Get-Content -LiteralPath $calls | Where-Object { $_ -like 'terms -Step plan *' })
Assert ($termsOverride.json.ok -eq $true -and $planCalls.Count -eq 1 -and $planCalls[0] -eq "terms -Step plan -Staging $out -Token 1 -ExploreChars 45000") 'terms start: forwards -ExploreChars 45000 to plan'

# 8. a claim that fails is tried three times, and a claim line without its units asks the ledger.
$env:LS_CLAIM_FAIL = '2'
$retry = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest retry 9') + $common)
$env:LS_CLAIM_FAIL = ''
Assert-Line $retry 'claim retry'
Assert ($retry.json -and $retry.json.ok -eq $true -and $retry.json.units -eq 2) "claim retry: two refused claims are tried again and the block is still claimed ($($retry.text))"
$env:LS_CLAIM_STRING = '1'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$lost = Step (@('-Step', 'start', '-Layer', 'explain', '-Owner', 'explain retry 9') + $common)
$env:LS_CLAIM_STRING = ''
Assert ($lost.json -and $lost.json.ok -eq $true -and $lost.json.units -eq 1) "lost claim line: the step reads its held units from the ledger by owner ($($lost.text))"
$lostCalls = Get-Content -LiteralPath $calls -Raw
Assert ($lostCalls -match 'ledger status -Out .* -Held explain retry 9') 'lost claim line: the fallback is the ledger read by owner'

# 9. no ready unit is an empty block, never an error.
$env:LS_NO_UNITS = '1'
$empty = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest retry 10') + $common)
$env:LS_NO_UNITS = ''
Assert-Line $empty 'empty claim'
Assert ($empty.json -and $empty.json.ok -eq $true -and -not $empty.json.units -and -not $empty.json.jobs) "empty claim: a block with no ready unit is an empty success ($($empty.text))"

# 9b. #180: the Link layer answers the block''s gap and quality totals, never the per-unit rows.
$linkStart = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $linkStart 'link start'
$linkFinish = Step (@('-Step', 'finish', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $linkFinish 'link finish'
Assert ($linkFinish.json.done -eq 1 -and $linkFinish.json.link_gaps -eq 2 -and $linkFinish.json.link_linked -eq 1 -and $linkFinish.json.link_already_linked -eq 1 -and $linkFinish.json.link_changed -eq 2 -and $linkFinish.json.link_scheduled -eq 1) "link finish: the block''s gap, link and change totals are flat fields ($($linkFinish.text))"
Assert (-not $linkFinish.json.PSObject.Properties['results'] -and -not $linkFinish.json.PSObject.Properties['link_quality_faults']) 'link finish: no per-unit results, and a zero fault count stays out of the line'
Assert (Test-Path -LiteralPath (Join-Path $out 'layer-steps\link\drive-lines\finish.json')) 'link finish: the per-unit results and the gate are in its detail file'

# 10. #180: the live run's failure. A start whose gate names eight unresolved units answers counts only, never a
# unit list a manager could retype as prose.
$env:LS_GATE_OPEN = '8'
$wide = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest retry 11') + $common)
$env:LS_GATE_OPEN = ''
Assert-Line $wide 'wide gate'
Assert ($wide.json.gate_open -eq 8 -and -not $wide.json.gate_complete -and -not $wide.json.PSObject.Properties['unresolved']) 'wide gate: eight open units answer one count, never the gate''s unit list'

# scheiner2022baghdad (2026-11-04): -Queue claims every page and saves one job file per manager.
$env:LS_PAGES = '2'
$queue = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest', '-Lease', '7200') + $common)
$env:LS_PAGES = '1'
Assert-Line $queue 'queue'
Assert ($queue.json.units -eq 4 -and $queue.json.jobs -eq 4 -and $queue.json.chunks -eq 1) "queue: one start claims every page ($($queue.text))"
$chunk = Join-Path $out 'layer-steps\digest\jobs-001.json'
Assert ((Test-Path -LiteralPath $chunk) -and @(Get-Content -LiteralPath $chunk -Raw | ConvertFrom-Json).Count -eq 4) 'queue: the manager job file lists every job'

# docs/digest-job-size-proposal.md: one Link job holds three groups, and each group keeps its own draft and unit.
$env:LS_LINK_JOBS = '1'
$env:LS_PAGES = '1'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_LINK_GAPS = '5'
$joined = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $joined 'start (joined Link jobs)'
$joinedJobs = @(Get-Content -LiteralPath (Join-Path $out 'layer-steps/link/jobs.json') -Raw -Encoding utf8 | ConvertFrom-Json -Depth 16)
Assert ([int]$joined.json.units -eq 4 -and [int]$joined.json.jobs -eq 2 -and $joinedJobs.Count -eq 2) "four groups make two jobs ($($joined.last))"
Assert (@($joinedJobs[0].files).Count -eq 7 -and @($joinedJobs[0].files | Where-Object { $_ -match 'link-prefix' }).Count -eq 1) 'a joined job lists the shared prefix once and each group''s two files'
Assert ($joinedJobs[0].prompt -match 'link-draft-g001' -and $joinedJobs[0].prompt -match 'link-draft-g002' -and $joinedJobs[0].prompt -match 'link-draft-g003') 'the prompt names the draft of each group'
Assert ($joinedJobs[0].unit -eq 'link/g001@1' -and $joinedJobs[0].id -eq 'link-g001-g003-t1') 'a joined job carries its first unit'
Assert (@($joinedJobs[1].files).Count -eq 3 -and $joinedJobs[1].id -like 'link-g004-*') 'the last group stays a plain job'
$env:LS_LINK_GAPS = '20'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$sized = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert ([int]$sized.json.units -eq 4 -and [int]$sized.json.jobs -eq 4) "a job stops at 30 gaps: groups of 20 gaps each run alone ($($sized.last))"
Remove-Item Env:LS_LINK_JOBS, Env:LS_LINK_GAPS
$env:LS_PAGES = '1'

# morony2005iraq, 2026-11-06: a stopped run's Link units stayed claimed, the start got no unit, answered ok, and the
# stage went on with no Link written. A start begins the layer, so it releases what a stopped run held.
$env:LS_RELEASED = Join-Path $scratch 'released.txt'
$env:LS_HELD_RELEASE = '1'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$held = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $held 'start (a stopped run held the units)'
Assert ([int]$held.json.units -gt 0) "a start claims again the units a stopped run held ($($held.last))"
Assert ((Get-Content -LiteralPath $calls -Raw) -match 'ledger reclaim -Out .* -Release') 'the start released the held units'
Remove-Item -LiteralPath $env:LS_RELEASED -ErrorAction SilentlyContinue
$env:LS_RELEASE_FAIL = '1'
$refused = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $refused 'start (a refused release)'
Assert ($refused.json.ok -eq $false -and $refused.json.step -eq 'release') "a refused release fails the step, never an empty success ($($refused.last))"
Remove-Item Env:LS_RELEASE_FAIL
# brandimarti2026reorganizing, 2026-11-10: a retried start met the claims its own failed try had taken a minute
# before; the release was refused as claim_recent and the stage went on with no reading note written. A release
# refused only because the claim is recent waits out the quiet window once and tries again.
Remove-Item -LiteralPath $env:LS_RELEASED -ErrorAction SilentlyContinue
$env:LS_RELEASE_RECENT = '1'
$env:ZT_RELEASE_WAIT_SECONDS = '0'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$recent = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert-Line $recent 'start (a recent claim)'
Assert ($recent.json.ok -eq $true -and [int]$recent.json.units -gt 0) "a release refused as claim_recent waits and claims again ($($recent.last))"
Assert ((@((Get-Content -LiteralPath $calls) | Where-Object { $_ -match '^ledger reclaim' })).Count -ge 2) 'the recent claim was released on the second try'
Remove-Item -LiteralPath (Join-Path $out 'release-recent-count.txt') -ErrorAction SilentlyContinue
# thompson1914calculus, 2026-11-21: the writer of the failed try was still working, so the claim was recent again after
# one wait; the start waits again (up to five windows) instead of failing and leaving the group claimed.
Remove-Item -LiteralPath $env:LS_RELEASED -ErrorAction SilentlyContinue
$env:LS_RELEASE_RECENT = '3'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$recent3 = Step (@('-Step', 'start', '-Layer', 'link', '-Owner', 'link') + $common)
Assert ($recent3.json.ok -eq $true -and [int]$recent3.json.units -gt 0) "a claim recent three times running is released after the third wait ($($recent3.last))"
Assert ((@((Get-Content -LiteralPath $calls) | Where-Object { $_ -match '^ledger reclaim' })).Count -ge 4) 'the claim was released on the fourth try'
Remove-Item Env:LS_RELEASE_RECENT, Env:LS_HELD_RELEASE, Env:LS_RELEASED, Env:ZT_RELEASE_WAIT_SECONDS
Remove-Item -LiteralPath (Join-Path $out 'release-recent-count.txt') -ErrorAction SilentlyContinue

# brandimarti2026reorganizing, 2026-11-10: group-start answered read_view_changed (a parallel run changed the
# archive while the earlier-Card context was read) and the step failed with its claims held. The start command
# is tried three times before the step fails.
$env:LS_START_FAIL = '1'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$transient = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest', '-Lease', '7200') + $common)
Assert-Line $transient 'digest start (a transient group-start)'
Assert ($transient.json.ok -eq $true -and [int]$transient.json.units -eq 2 -and [int]$transient.json.jobs -eq 2) "a transient read_view_changed group-start succeeds inside the batch ($($transient.last))"
Remove-Item -LiteralPath (Join-Path $out 'start-fail-count.txt') -ErrorAction SilentlyContinue
$env:LS_START_FAIL = '5'
$hard = Step (@('-Step', 'start', '-Layer', 'digest', '-Owner', 'digest', '-Lease', '7200') + $common)
Assert ($hard.json.ok -eq $false -and $hard.json.step -eq 'digest start') "a batch start that fails after 3 retries fails the step ($($hard.last))"
Remove-Item Env:LS_START_FAIL

# 11. terms finish failure semantics (swarm-term-discovery-proposal §3.5.4 / A6):
#     - failure returns ok:false, reads post-fail gate AFTER Fail-Unit, and omits hardcoded 'check_failed'
#     - unreadable output reconciles against ledger Unit-States before faulting
#     - card_locked stops with ok:false and intact lock metadata without calling ledger fail
$termsStart2 = Step (@('-Step', 'start', '-Layer', 'terms', '-Owner', 'terms') + $common)
Assert ($termsStart2.json.ok -eq $true) "terms finish tests setup: start ok ($($termsStart2.last))"

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$gateMarker = Join-Path $scratch 'terms-failed-gate.txt'
Remove-Item -LiteralPath $gateMarker -ErrorAction SilentlyContinue
$env:LS_GATE_AFTER_FAIL = $gateMarker
$env:LS_TERMS_FAIL = 'read_view_changed: archive revision advanced'
$termsFail = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_TERMS_FAIL = ''
$env:LS_GATE_AFTER_FAIL = ''
Assert-Line $termsFail 'terms finish failure'
Assert ($termsFail.json.ok -eq $false -and $termsFail.json.step -eq 'terms apply' -and "$($termsFail.json.error)" -match 'read_view_changed') "terms finish failure: returns ok:false with cause ($($termsFail.last))"
$tfDetail = Get-Content -LiteralPath $termsFail.json.detail -Raw | ConvertFrom-Json
Assert ($tfDetail.detail.gate.complete -eq $false -and [int]$tfDetail.detail.gate.counts.open -eq 1) "terms finish failure: gate is read AFTER Fail-Unit and reflects open=1"
Assert (@($tfDetail.detail.results)[0].status -eq 'retry') "terms finish failure: transient error stays retryable (not hardcoded check_failed -> failed)"
$tfCalls = @(Get-Content -LiteralPath $calls)
$failIdx = ($tfCalls | Select-String -Pattern '^FAULT ledger fail' | Select-Object -First 1).LineNumber
$gateIdx = ($tfCalls | Select-String -Pattern '^ledger gate' | Select-Object -First 1).LineNumber
Assert ($failIdx -and $gateIdx -and $failIdx -lt $gateIdx) "terms finish failure: ledger fail runs before ledger gate (fail=$failIdx, gate=$gateIdx)"
$faultLine = ($tfCalls | Where-Object { $_ -match '^FAULT ledger fail' } | Select-Object -First 1)
Assert ($faultLine -and $faultLine -notmatch 'check_failed') "terms finish failure: ledger fail does not hardcode check_failed ($faultLine)"

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_TERMS_UNREADABLE = '1'
$env:LS_STATE = 'done'
$termsReconciled = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_TERMS_UNREADABLE = ''
$env:LS_STATE = ''
Assert-Line $termsReconciled 'terms finish ledger reconcile'
Assert ($termsReconciled.json.ok -eq $true -and [int]$termsReconciled.json.done -eq 1 -and $termsReconciled.json.gate_complete -eq $true) "terms finish unreadable reply: reconciles done unit from ledger ($($termsReconciled.last))"
$trDetail = Get-Content -LiteralPath $termsReconciled.json.detail -Raw | ConvertFrom-Json
Assert (@($trDetail.detail.results)[0].from -eq 'ledger') "terms finish unreadable reply: records from=ledger"
Assert (-not ((Get-Content -LiteralPath $calls -Raw) -match 'ledger fail')) "terms finish unreadable reply: does not fault already-committed unit"

# 11b. Astra audit regressions:
#      - explicit Rust verification failure on an already-done unit MUST NOT be erased by reconciliation
#      - truncated reply with a DIFFERENT completed token MUST NOT be reconciled as this caller's success
#      - unreadable gate on no-unit finish MUST fail (ok:false) rather than stripping complete:false to ok:true
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_TERMS_VERIFY_ERR = '1'
$env:LS_STATE = 'done'
$termsVerifyErr = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_TERMS_VERIFY_ERR = ''
$env:LS_STATE = ''
Assert-Line $termsVerifyErr 'terms finish verify error'
Assert ($termsVerifyErr.json.ok -eq $false -and "$($termsVerifyErr.json.error)" -match 'completed Terms Card changed') "terms finish verify error: preserves Rust integrity refusal on done unit ($($termsVerifyErr.last))"

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_TERMS_UNREADABLE = '1'
$env:LS_STATE = 'done'
$env:LS_STATE_TOKEN = '2'
$termsWrongTok = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_TERMS_UNREADABLE = ''
$env:LS_STATE = ''
$env:LS_STATE_TOKEN = ''
Assert-Line $termsWrongTok 'terms finish wrong token'
Assert ($termsWrongTok.json.ok -eq $false) "terms finish unreadable reply: refuses to reconcile a different token's completion ($($termsWrongTok.last))"

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
Set-Content -LiteralPath (Join-Path $out 'layer-steps\terms\units.json') -Value '[]' -Encoding utf8
$env:LS_GATE_UNREADABLE = '1'
$termsBadGate = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_GATE_UNREADABLE = ''
Assert-Line $termsBadGate 'terms finish unreadable gate'
Assert ($termsBadGate.json.ok -eq $false -and $termsBadGate.json.step -eq 'gate') "terms finish no-unit unreadable gate: fails instead of returning empty ok:true ($($termsBadGate.last))"
$null = Step (@('-Step', 'start', '-Layer', 'terms', '-Owner', 'terms') + $common)

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:LS_TERMS_LOCK = '1'
$termsLocked = Step (@('-Step', 'finish', '-Layer', 'terms', '-Owner', 'terms') + $common)
$env:LS_TERMS_LOCK = ''
Assert-Line $termsLocked 'terms finish locked'
Assert ($termsLocked.json.ok -eq $false -and $termsLocked.json.code -eq 'card_locked' -and $termsLocked.json.tree -eq 'Key' -and $termsLocked.json.lock_id -eq 'lk-t1') "terms finish lock: returns typed card_locked refusal ($($termsLocked.last))"
Assert (-not ((Get-Content -LiteralPath $calls -Raw) -match 'ledger fail')) "terms finish lock: does not call ledger fail on lock refusal"

Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
Write-Host ''
Write-Host "layer-steps: $ok passed, $failed failed"
if ($failed) { exit 1 } else { exit 0 }










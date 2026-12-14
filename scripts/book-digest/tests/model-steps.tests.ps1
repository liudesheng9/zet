#Requires -Version 7.5
<#
.SYNOPSIS
  The model layer's deterministic steps (model-steps.ps1, #177): one script call runs a whole chain and prints
  one compact JSON line.

.DESCRIPTION
  A stand-in zt-digest answers the tool's commands from a small table, so the suite proves the step's own
  behaviour without an archive, a model or a provider:
  - `start` forwards options to native `model-start` and preserves the compact plan and detail file;
  - `brief`, `derive`, `review`, `split` and `close` each run their one compiler command and save its jobs;
  - `fill` passes one manifest and its renewal claims to the compiler and rejects empty selections;
  - `finish` records the named units' checked completions in one command and reads the layer gate;
  - a failed tool command is one `ok:false` line, never a half-written step.
#>
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$here = $PSScriptRoot
$script = Join-Path (Split-Path $here -Parent) 'model-steps.ps1'
$failed = 0
$ok = 0
function Assert([bool]$condition, [string]$name) {
    if ($condition) { $script:ok++; Write-Host "ok: $name" } else { $script:failed++; Write-Host "FAIL: $name" }
}
$scratch = Join-Path ([IO.Path]::GetTempPath()) "model-steps-test-$PID"
if (Test-Path $scratch) { Remove-Item -Recurse -Force $scratch }
$tool = Join-Path $scratch 'fake-zt-digest.ps1'
$out = Join-Path $scratch 'out'
$work = Join-Path $out 'models\m-Key_2_c'
New-Item -ItemType Directory -Force $out | Out-Null
$calls = Join-Path $scratch 'calls.txt'
$toolBody = @'
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Rest)
$ErrorActionPreference = 'Stop'
$flat = $Rest -join ' '
Add-Content -LiteralPath $env:MS_CALLS -Value $flat -Encoding utf8
$cmd = "$($Rest[0]) $($Rest[1])"
function Emit($Value) { $Value | ConvertTo-Json -Compress -Depth 16; exit 0 }
switch -Regex ($cmd) {
    '^model-start ' {
        if ($env:MS_START_FAILURE -eq 'exit') { Write-Output 'zt-digest model-start: the archive is unreachable'; exit 1 }
        if ($env:MS_START_FAILURE -eq 'shape') { Emit @{ ok = $true } }
        $laneIndex = [array]::IndexOf($Rest, '-Lane')
        $suffix = if ($laneIndex -ge 0) { ".$($Rest[$laneIndex + 1])" } else { '' }
        $workDir = $Rest[([array]::IndexOf($Rest, '-Work') + 1)]
        $outDir = $Rest[([array]::IndexOf($Rest, '-Out') + 1)]
        $detailDir = Join-Path $outDir 'models\drive-lines'
        New-Item -ItemType Directory -Force $workDir, $detailDir | Out-Null
        $detailPath = Join-Path $detailDir "start$suffix.json"
        if ($env:MS_START_FAILURE -eq 'release') {
            $refusal = @{ ok = $false; step = 'release'; code = 'held'; error = 'held claim could not be released' }
            @{ line = $refusal; detail = @{ blocked = @(@{ unit = 'models/g001-m0000@1'; reason = 'held' }) } } |
                ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $detailPath -Encoding utf8
            $refusal.detail = $detailPath
            $refusal | ConvertTo-Json -Compress
            exit 2
        }
        $units = @(
            @{ id = 'models/g001-m0000@1'; token = 1; input_hash = 'ih-1'; inputs = @{ header = 'Key/2|c' } },
            @{ id = 'models/g002-m0001@1'; token = 1; input_hash = 'ih-2'; inputs = @{ model = 'Key/3|c' } },
            @{ id = 'models/g003-m0002@1'; token = 1; input_hash = 'ih-3'; inputs = @{ header = 'Key/4|c' } }
        )
        $models = @(
            @{ address = 'Key/2|c'; level = 'formal'; parts = 0; issues = 0 },
            @{ address = 'Key/3|c'; level = 'concept'; form = 'theory'; parts = 0; issues = 0 },
            @{ address = 'Key/4|c'; level = 'formal'; parts = 4; issues = 0 }
        )
        $batches = @(@{ kind = 'concept'; models = @('Key/3|c') }, @{ kind = 'formal'; models = @('Key/2|c') })
        $plan = 'concept:3|c;formal:2|c'
        if ($env:MS_START_PLAN -eq 'empirical') {
            $batches = @(@{ kind = 'empirical'; models = @('Key/2|c') })
            $plan = 'empirical:2|c'
        }
        if ($env:MS_START_PLAN -eq 'long') { $plan = 'formal:' + ('2|longaddress,' * 40) + '9|a' }
        if ($env:MS_NO_UNITS -eq '1') { $units = @(); $models = @(); $batches = @(); $plan = '' }
        $line = @{
            ok = $true; units = $units.Count; claimed = $units.Count; models = $models.Count
            batches = $batches.Count; plan = $plan; gate_complete = ($units.Count -eq 0); gate_open = $units.Count
        }
        ConvertTo-Json -InputObject $units -Depth 16 | Set-Content -LiteralPath (Join-Path $workDir "units$suffix.json") -Encoding utf8
        ConvertTo-Json -InputObject $models -Depth 16 | Set-Content -LiteralPath (Join-Path $workDir "models$suffix.json") -Encoding utf8
        ConvertTo-Json -InputObject $batches -Depth 16 | Set-Content -LiteralPath (Join-Path $workDir "batches$suffix.json") -Encoding utf8
        @{ line = $line; detail = @{ units = $units; models = $models; batches = $batches } } |
            ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $detailPath -Encoding utf8
        $line.detail = $detailPath
        Emit $line
    }
    '^ledger gate' { Emit @{ schema_version = 1; layer = 'models'; complete = $true; counts = @{ total = 3; done = 3; failed = 0; open = 0 } } }
    '^ledger hold' {
        $null = $flat -match ' -Units (\S+)'; $list = $Matches[1]
        Emit @{ schema_version = 1; held = @($list.Split(',') | ForEach-Object { $i = $_.LastIndexOf(':'); @{ unit = $_.Substring(0, $i); token = [int]$_.Substring($i + 1) } }); released = @(); renewals = 3; seconds = 0 }
    }
    '^finish-batch' {
        if ($env:MS_FINISH_LOCK -eq '1') {
            Write-Output (ConvertTo-Json -Compress -Depth 8 @{ schema_version = 1; kind = 'finish_batch'; units = 2; done = 0; failed = 1; not_run = 1; stop_reason = 'card_locked'; code = 'card_locked'; error = 'card_locked'; message = 'the Literature tree Key is locked by the owner'; refusal = @{ code = 'card_locked'; tree = 'Key'; lock_id = 'lk-m1'; message = 'the Literature tree Key is locked by the owner' }; results = @(@{ unit = 'models/g001-m0000@1'; token = 1; status = 'failed'; code = 'card_locked' }, @{ unit = 'models/g002-m0001@1'; token = 1; status = 'not_run' }) })
            exit 2
        }
        $null = $flat -match ' -Units (\S+)'; $list = $Matches[1]
        $results = @($list.Split(',') | ForEach-Object { $i = $_.LastIndexOf(':'); @{ unit = $_.Substring(0, $i); token = [int]$_.Substring($i + 1); status = 'done'; disposition = 'verified' } })
        Emit @{ schema_version = 1; kind = 'finish_batch'; units = $results.Count; done = $results.Count; results = $results }
    }
    '^model ' {
        if ($env:MS_FAIL -and $flat -match $env:MS_FAIL) { Write-Output "zt-digest model: the compiler refused"; exit 1 }

        if ($flat -match '-Step fill') {
            if ($env:MS_GARBLED_FILL -eq '1') { Write-Output 'fill returned no readable batch'; exit 0 }
            $batchPath = $Rest[([Array]::IndexOf($Rest, '-BatchesFile') + 1)]
            $renewPath = $Rest[([Array]::IndexOf($Rest, '-RenewUnits') + 1)]
            $batches = Get-Content -LiteralPath $batchPath -Raw | ConvertFrom-Json -NoEnumerate
            $claims = Get-Content -LiteralPath $renewPath -Raw | ConvertFrom-Json -NoEnumerate
            $expectedJobs = Join-Path (Split-Path $batchPath -Parent) 'jobs.m-Key_2_c.json'
            if ($batches -isnot [Array] -or $batches.Count -ne 1 -or
                ($batches[0].models -join ',') -ne 'Key/2|c,Key/3|c' -or
                $claims -isnot [Array] -or ($claims.id -join ',') -ne 'models/g001-m0000@1,models/g002-m0001@1' -or
                @($claims | Where-Object { $_.token -ne 1 }).Count) {
                Write-Output 'incorrect fill selection or renewal claims'
                exit 1
            }
            if ($batches[0].jobs_file -ne $expectedJobs) { Write-Output 'incorrect fill jobs_file'; exit 1 }
            $result = @{
                ok = $true; plans = 2; derive = $true; review = $true
                statuses = 'Key/2|c:planned;Key/3|c:planned'; deferred = 'Key/3|c:waiting'
                jobs = @(@{ id = 'j1'; files = @(); prompt = 'p' })
            }
            if ($env:MS_MIXED_FILL -eq '1') {
                $result.ok = $false
                $result.plans = 1
                $result.failed = 'Key/3|c'
                $result.statuses = 'Key/2|c:planned;Key/3|c:failed'
                $result.deferred = ''
                $result.jobs = @(@{ id = 'Key_2_c:f01'; files = @(); prompt = 'fill Key/2|c' })
                @{
                    ok = $false; step = 'fill'
                    batches = @(@{ work = $batches[0].work; status = 'failed'; rc = 1; jobs_file = $batches[0].jobs_file; result = $result })
                } | ConvertTo-Json -Compress -Depth 16
                exit 1
            }
            Emit @{ ok = $true; step = 'fill'; batches = @(@{ work = $batches[0].work; status = 'ok'; result = $result }) }
        }
        if ($flat -match '-Step report') { Emit @{ ok = $true; step = 'report'; models = @(@{ model = 'Key/2|c'; status = 'done'; parts = 4; faults = @{} }) } }
        if ($flat -match '-Step close') {
            if ($env:MS_CLOSE_JOBS -eq '1') { Emit @{ ok = $true; step = 'close'; jobs = @(@{ id = 'Key_2_c:f01+9'; continue = 'Key_2_c:f01'; files = @('D:\x\follow.md') }); faults = 1; unowned = @(); report = $null } }
            Emit @{ ok = $true; step = 'close'; jobs = @(); faults = 0; unowned = @(); report = @{ models = @(@{ model = 'Key/2|c'; status = 'done'; parts = 4; faults = @{} }) } }
        }
        Emit @{ ok = $true; step = ($flat -replace '.*-Step ([a-z-]+).*', '$1'); jobs = @(@{ id = 'j1'; files = @(); prompt = 'p' }) }
    }
    '^term-cards' { Emit @{ ok = $true } }
}
Emit @{ ok = $true }
'@
Set-Content -LiteralPath $tool -Value $toolBody -Encoding utf8
$env:MS_CALLS = $calls

function Step([string[]]$argv) {
    $text = & pwsh -NoProfile -File $script @argv 2>&1
    $code = $LASTEXITCODE
    $line = @($text | Where-Object { "$_".Trim().StartsWith('{') }) | Select-Object -Last 1
    $json = if ($line) { $line | ConvertFrom-Json -Depth 16 } else { $null }
    [pscustomobject]@{ code = $code; json = $json; text = (@($text) -join ' | ') }
}
$common = @('-Out', $out, '-Tool', $tool)

# 1. start invokes the native command once and forwards its artifacts and full plan.
$start = Step (@('-Step', 'start', '-CitationKey', 'Key', '-Take', '8', '-Owner', 'models block 1') + $common)
Assert ($start.json -and $start.json.ok -eq $true -and $start.json.claimed -eq 3 -and $start.json.units -eq 3 -and $start.json.models -eq 3 -and $start.json.batches -eq 2 -and $start.json.plan -eq 'concept:3|c;formal:2|c') "start: forwards the block counts and plan ($($start.text))"
$startCalls = @(Get-Content -LiteralPath $calls)
Assert ($startCalls.Count -eq 1 -and $startCalls[0] -match '^model-start -Out .* -Work .*models\\drive -Owner models block 1 -Take 8 -Lease 7200 .* -CitationKey Key$') 'start: one native command carries the drive directory, owner, two-hour lease and Citation key'
Assert ($start.text.Length -le 400 -and (Test-Path -LiteralPath $start.json.detail)) 'start: the compact reply links to the native detail file'
$models = Get-Content -Raw (Join-Path $out 'models\drive\models.json') | ConvertFrom-Json
Assert (@($models).Count -eq 3 -and @($models | Where-Object { $_.address -eq 'Key/3|c' })[0].form -eq 'theory' -and @($models | Where-Object { $_.address -eq 'Key/4|c' })[0].parts -eq 4) 'start: each named model keeps its form, level, parts and issues, so the module can plan the batch'
$units = Get-Content -Raw (Join-Path $out 'models\drive\units.json') | ConvertFrom-Json
Assert (@($units).Count -eq 3 -and @($units)[0].id -eq 'models/g001-m0000@1') 'start: the claimed units are saved for the block''s steps'

# 1b. model lanes (atkinson2015lectures): a lane's start keeps the other lanes' claims and saves its block files
# under its own name, so blocks running side by side never read each other's units.
$before = (Get-Content -LiteralPath $calls -Raw).Length
$lane = Step (@('-Step', 'start', '-CitationKey', 'Key', '-Take', '8', '-Owner', 'models l2 block 1', '-Lane', 'l2', '-KeepClaims') + $common)
$laneCalls = (Get-Content -LiteralPath $calls -Raw).Substring($before)
Assert ($lane.json.ok -eq $true -and $laneCalls -match '^model-start .* -Lane l2 -KeepClaims' -and $lane.json.detail -like '*start.l2.json') "lanes: model-start preserves the lane and its claims ($($lane.text))"
Assert ((Test-Path (Join-Path $out 'models\drive\units.l2.json')) -and (Test-Path (Join-Path $out 'models\drive\batches.l2.json'))) 'lanes: the lane saves its block files under its own name'
$kept = Get-Content -Raw (Join-Path $out 'models\drive\units.json') | ConvertFrom-Json
Assert (@($kept).Count -eq 3) 'lanes: another lane''s block files stay as they were'

# 2. brief: one compiler command, its jobs saved for the writers.
$brief = Step (@('-Step', 'brief', '-Work', $work, '-Models', 'Key/2|c,Key/5|c', '-MaxSentences', '10') + $common)
Assert ($brief.json -and $brief.json.ok -eq $true -and $brief.json.jobs -eq 1 -and $brief.json.file -like '*drive*jobs.m-Key_2_c.json') "brief: the brief job is listed and saved ($($brief.text))"
$briefCalls = Get-Content -LiteralPath $calls -Raw
Assert ($briefCalls -match 'model -Step brief -Work .* -Staging .* -Models Key/2\|c,Key/5\|c -MaxSentences 10 ') 'brief: the models and the compile limits reach the one compiler command'
Assert ($briefCalls -match 'ledger hold .* -Units models/g001-m0000@1:1,models/g002-m0001@1:1,models/g003-m0002@1:1') 'brief: the step renews the block''s claims before it runs the chain'
# Live run 2026-10-29 (hart1995firms): two batches run side by side; a shared drive\jobs.json let the second
# batch's brief overwrite the first's before its writers read it, so five formal models got no brief.
$otherWork = Join-Path $out 'models\m-Key_3_c'
$otherBrief = Step (@('-Step', 'brief', '-Work', $otherWork, '-Models', 'Key/3|c') + $common)
Assert ($otherBrief.json -and $brief.json -and $otherBrief.json.file -ne $brief.json.file -and (Test-Path -LiteralPath $brief.json.file) -and (Test-Path -LiteralPath $otherBrief.json.file)) "brief: each batch saves its jobs in its own file, so a parallel batch never overwrites them ($($brief.json.file) / $($otherBrief.json.file))"


# 3. Fill submits the explicit selection and its claims to one compiler invocation.
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$fillArgs = @('-Step', 'fill', '-Work', $work, '-Models', 'Key/2|c,Key/3|c',
    '-Units', 'models/g001-m0000@1:1,models/g002-m0001@1:1,models/g003-m0002@1:1') + $common
$fill = Step $fillArgs
$fillCalls = @(Get-Content -LiteralPath $calls)
Assert ($fill.json -and $fill.json.ok -eq $true -and $fill.json.plans -eq 2) "fill: reads the compiler batch result ($($fill.text))"
Assert ($fill.json.deferred -eq '3|c:waiting' -and $fill.json.statuses -eq '2|c:planned;3|c:planned') 'fill: carries short model addresses and the defer disposition'
Assert ($fill.json.derive -eq $true -and $fill.json.review -eq $true -and $fill.json.jobs -eq 1 -and (Test-Path -LiteralPath $fill.json.file)) 'fill: publishes the compiler jobs and continuation flags'
Assert ($fillCalls.Count -eq 1 -and $fillCalls[0] -match '^model -Step fill -Staging .* -BatchesFile .*fill-batches\..*\.json -RenewUnits .*fill-units\..*\.json -MaxSentences 12 ' -and $fillCalls[0] -notmatch ' -Work ') 'fill: one compiler call carries the batch manifest and claim file'

# A5. A failed sibling leaves the clean model's job available to the writers.
$env:MS_MIXED_FILL = '1'
$mixedFill = Step $fillArgs
$env:MS_MIXED_FILL = ''
Assert ($mixedFill.code -eq 0 -and $mixedFill.json.ok -eq $true -and $mixedFill.json.partial -eq $true -and $mixedFill.json.jobs -eq 1) "mixed fill: the clean job survives a compiler exit of 1 ($($mixedFill.text))"
Assert ($mixedFill.json.failed -eq 'Key/3|c' -and $mixedFill.json.statuses -eq '2|c:planned;3|c:failed') 'mixed fill: reports the failed sibling and both short statuses'
$mixedJobs = $null
if ($mixedFill.json.file -and (Test-Path -LiteralPath $mixedFill.json.file -PathType Leaf)) {
    $mixedJobs = Get-Content -LiteralPath $mixedFill.json.file -Raw | ConvertFrom-Json -NoEnumerate
}
Assert ($mixedJobs -is [Array] -and $mixedJobs.Count -eq 1 -and $mixedJobs[0].id -eq 'Key_2_c:f01' -and $mixedJobs[0].prompt -eq 'fill Key/2|c') 'mixed fill: the reply file contains only the clean job'

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
foreach ($emptyModels in @(@(), @('-Models', ''), @('-Models', ' , '))) {
    $badSelection = Step (@('-Step', 'fill', '-Work', $work) + $emptyModels + $common)
    Assert ($badSelection.json.ok -eq $false -and $badSelection.json.error -match 'non-empty -Models' -and -not (Test-Path -LiteralPath $calls)) 'fill: missing or empty selection fails before the compiler runs'
}

# 4. Explain forwards the full selection supplied by the workflow, including resumed models.
$explain = Step (@('-Step', 'explain', '-Work', $work, '-Models', 'Key/2|c,Key/4|c', '-Batch', '-SkipRenew') + $common)
Assert ($explain.json.ok -eq $true -and (Get-Content -LiteralPath $calls -Raw) -match 'model -Step explain .* -Models Key/2\|c,Key/4\|c -Batch') 'explain: forwards both the admitted and resumed model'

# 4. derive, review, split (with a need), close (its report), report: each is one command.
$derive = Step (@('-Step', 'derive', '-Work', $work) + $common)
Assert ($derive.json -and $derive.json.ok -eq $true -and $derive.json.jobs -eq 1) "derive: the derivation job is listed ($($derive.text))"
$review = Step (@('-Step', 'review', '-Work', $work, '-Changed') + $common)
Assert ($review.json -and $review.json.ok -eq $true -and (Get-Content -LiteralPath $calls -Raw) -match 'model -Step review -Work .* -Changed') "review: -Changed reaches the one review command ($($review.text))"
$split = Step (@('-Step', 'split', '-Work', $work, '-Need', 'Key/2|c=3') + $common)
Assert ($split.json -and $split.json.ok -eq $true -and (Get-Content -LiteralPath $calls -Raw) -match 'model -Step split -Work .* -Need Key/2\|c=3') "split: the composers' needs reach the one split command ($($split.text))"
$env:MS_CLOSE_JOBS = '1'
$closeJobs = Step (@('-Step', 'close', '-Work', $work) + $common)
$env:MS_CLOSE_JOBS = ''
Assert ($closeJobs.json -and $closeJobs.json.ok -eq $true -and $closeJobs.json.jobs -eq 1 -and $closeJobs.json.faults -eq 1 -and -not $closeJobs.json.report) "close: a round that sends follow-ups lists them and writes no report ($($closeJobs.text))"
$close = Step (@('-Step', 'close', '-Work', $work) + $common)
Assert ($close.json -and $close.json.ok -eq $true -and -not $close.json.jobs -and $close.json.report_models -eq 1 -and $close.json.statuses -eq '2|c:done') "close: the round that sends nothing back carries the batch report ($($close.text))"
$report = Step (@('-Step', 'report', '-Work', $work) + $common)
Assert ($report.json -and $report.json.ok -eq $true -and @($report.json.models).Count -eq 1) "report: one report per model of the batch ($($report.text))"

# 5. A garbled fill batch fails.
$env:MS_GARBLED_FILL = '1'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$garbled = Step $fillArgs
$env:MS_GARBLED_FILL = ''
Assert ($garbled.json.ok -eq $false -and $garbled.json.step -eq 'fill' -and @(Get-Content -LiteralPath $calls).Count -eq 1) "garbled fill: one failed batch with no fallback calls ($($garbled.text))"

# 6. finish: every named unit's checked completion in one command, then the gate.
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$finish = Step (@('-Step', 'finish', '-Units', 'models/g001-m0000@1:1,models/g002-m0001@1:1') + $common)
$finishCalls = Get-Content -LiteralPath $calls -Raw
Assert ($finish.json -and $finish.json.ok -eq $true -and $finish.json.done -eq 2 -and $finish.json.gate_complete -eq $true -and -not $finish.json.failed) "finish: both units complete and the gate settles ($($finish.text))"
Assert ($finishCalls -match 'finish-batch -Out .* -Units models/g001-m0000@1:1,models/g002-m0001@1:1' -and $finishCalls -notmatch 'model-finish ') 'finish: one finish-batch command runs each unit''s own verifier'
$env:MS_FINISH_LOCK = '1'
$lockedFinish = Step (@('-Step', 'finish', '-Units', 'models/g001-m0000@1:1,models/g002-m0001@1:1') + $common)
$env:MS_FINISH_LOCK = ''
Assert ($lockedFinish.json -and $lockedFinish.json.ok -eq $false -and $lockedFinish.json.code -eq 'card_locked' -and $lockedFinish.json.unit -eq 'models/g001-m0000@1' -and $lockedFinish.json.tree -eq 'Key' -and $lockedFinish.json.lock_id -eq 'lk-m1') "finish: a typed Lock from finish-batch stops with ok:false and refusal metadata ($($lockedFinish.text))"

# 6. a step whose command fails is one ok:false line, never a half-written step.
$env:MS_FAIL = '-Step fill'
$bad = Step $fillArgs
$env:MS_FAIL = ''
Assert ($bad.json -and $bad.json.ok -eq $false -and $bad.json.step -eq 'fill') "fail: a failed command answers one ok:false line with its step ($($bad.text))"

# 7. A native empty claim succeeds. Transport, reply-shape and release errors fail the step.
$env:MS_NO_UNITS = '1'
$empty = Step (@('-Step', 'start', '-CitationKey', 'Key', '-Take', '8', '-Owner', 'models block 2') + $common)
$env:MS_NO_UNITS = ''
Assert ($empty.json -and $empty.json.ok -eq $true -and -not $empty.json.claimed -and -not $empty.json.units -and $empty.json.gate_complete -eq $true) "empty claim: no ready unit is an empty success with the gate ($($empty.text))"
foreach ($failure in @('exit', 'shape', 'release')) {
    $env:MS_START_FAILURE = $failure
    $badStart = Step (@('-Step', 'start', '-CitationKey', 'Key') + $common)
    $failedStep = if ($failure -eq 'release') { 'release' } else { 'start' }
    Assert ($badStart.code -eq 0 -and $badStart.json.ok -eq $false -and $badStart.json.step -eq $failedStep) "start: $failure is reported as a failed step ($($badStart.text))"
}
$env:MS_START_FAILURE = ''


# 8. #181: a start whose -CitationKey is empty falls back to the prepared run's manifest.json, so a resume's model
# listing is the book's Models, never every Model of the Workspace.
$manOut = Join-Path $scratch 'out-manifest'
New-Item -ItemType Directory -Force $manOut | Out-Null
[IO.File]::WriteAllText((Join-Path $manOut 'manifest.json'), '{"citation_key":"ManifestKey"}', [Text.UTF8Encoding]::new($false))
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$manStart = Step (@('-Step', 'start', '-Take', '8', '-Owner', 'models block 4', '-Out', $manOut, '-Tool', $tool))
Assert ($manStart.json -and $manStart.json.ok -eq $true -and (Get-Content -LiteralPath $calls -Raw) -match 'model-start .* -CitationKey ManifestKey') "manifest key: model-start names the prepared run's Citation key when the step names none ($($manStart.text))"

# 9. The optional selection, lease and batching controls reach the native command.
$customWork = Join-Path $scratch 'custom work'
Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$env:MS_START_PLAN = 'empirical'
$custom = Step (@('-Step', 'start', '-Work', $customWork, '-CitationKey', 'Key', '-Lease', '3600',
    '-Level', 'empirical', '-Only', 'Key/2|c', '-SkipForms', 'theory', '-Rebuild',
    '-PerConcept', '3', '-PerSonnet', '6', '-PerEmpirical', '1', '-Lane', 'custom') + $common)
$env:MS_START_PLAN = ''
$customCalls = @(Get-Content -LiteralPath $calls)
Assert ($custom.json.ok -and $custom.json.plan -eq 'empirical:2|c' -and (Test-Path -LiteralPath (Join-Path $customWork 'batches.custom.json'))) 'start: preserves the native plan and custom work directory'
Assert ($customCalls.Count -eq 1 -and $customCalls[0] -match ' -Lease 3600 -PerConcept 3 -PerSonnet 6 -PerEmpirical 1 -CitationKey Key -Only Key/2\|c -SkipForms theory -Level empirical -Lane custom -Rebuild$') 'start: forwards all optional selection, lease and batching controls'

Remove-Item -LiteralPath $calls -ErrorAction SilentlyContinue
$customBrief = Step (@('-Step', 'brief', '-Work', $customWork, '-Lane', 'custom', '-Models', 'Key/2|c') + $common)
Assert ($customBrief.json.ok -and (Get-Content -LiteralPath $calls -Raw) -match 'ledger hold .* -Units models/g001-m0000@1:1,models/g002-m0001@1:1,models/g003-m0002@1:1') 'brief: renews the claims published in the custom work directory'
$customFinish = Step (@('-Step', 'finish', '-Work', $customWork, '-Lane', 'custom', '-Units', 'models/g001-m0000@1:1') + $common)
Assert ($customFinish.json.ok -and $customFinish.json.done -eq 1 -and (Get-Content -LiteralPath $calls -Raw) -match 'finish-batch -Out .* -Units models/g001-m0000@1:1') 'finish: settles the selected claim from the custom work directory'

$env:MS_START_PLAN = 'long'
$longStart = Step (@('-Step', 'start', '-CitationKey', 'Key', '-Lane', 'long') + $common)
$env:MS_START_PLAN = ''
Assert ($longStart.json.ok -eq $false -and $longStart.json.error -like 'line_overflow*' -and $longStart.text.Length -le 400) 'start: an oversized plan fails within the compact reply limit'
$longDetail = Get-Content -LiteralPath $longStart.json.detail -Raw | ConvertFrom-Json
Assert ($longDetail.line.plan.Length -gt 400 -and $longDetail.line.plan.EndsWith('9|a')) 'start: overflow preserves the full native plan in the detail file'


# 9. Live run 2026-10-26 (staging4): a line over 400 characters was answered as `{ok:true, detail}`, which the module
# read as a fill with no jobs, so six models stayed unwritten. An overflow is now a failed step, never a silent
# success.
$helper = Join-Path $PSScriptRoot '..\step-line.ps1'
$over = & pwsh -NoProfile -Command ". '$helper'; Send-StepLine @{ ok = `$true; jobs = 24; planned = ('x' * 500) } -Name 'big' -Out '$scratch'" | Select-Object -Last 1
$overJson = $over | ConvertFrom-Json
Assert ($overJson.ok -eq $false -and $overJson.error -match '^line_overflow' -and $overJson.detail -and $over.Length -le 400) "overflow: a line over 400 characters fails the step with line_overflow and names its detail file ($over)"
# hansen2021demand-appendix (2026-11-10): the finalize plan's line came to 407 characters, its card list path written
# with the long-path prefix \\?\ (doubled by JSON). The prefix carries nothing in a line and is left out.
$long = '\\?\D:\zt-digest\hansen2021demand-appendix\finalize\fix-cards.txt'
$fitted = & pwsh -NoProfile -Command ". '$helper'; Send-StepLine @{ ok = `$true; list = '$long'; pad = ('y' * 250) } -Name 'fit' -Out '$scratch'" | Select-Object -Last 1
$fittedJson = $fitted | ConvertFrom-Json
Assert ($fittedJson.ok -eq $true -and $fittedJson.list -eq 'D:\zt-digest\hansen2021demand-appendix\finalize\fix-cards.txt') "a long-path prefix is left out of a step line, so the line fits ($fitted)"

Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
Write-Host ''
Write-Host "model-steps: $ok passed, $failed failed"
if ($failed) { exit 1 } else { exit 0 }














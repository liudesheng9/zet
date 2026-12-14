#Requires -Version 7.5
<#
.SYNOPSIS
  The mathematics stages' deterministic command chains, one step per call (#178). A DeepSeek job runs one step
  and replies with its last line, so no Claude relay runs a single command.

  pwsh -NoProfile -File math-steps.ps1 -Step <step> -Out <staging> [-UnitsPerJob 4] [-Supply examples] [-MainResults 7]

  index           the statement finder's DeepSeek jobs over the prepared sections   -> math\drive\index-jobs.json
  skeleton        the index from the finder's checked answers, the math prompt files and the unit and Theory
                  Card skeleton, in one process                                    -> {index, docs, skeleton}
  notation        the notation job (symbol candidates)                             -> math\drive\notation-jobs.json
  notation-apply  the Book notation table from the answer                          -> {ok, symbols, card}
  boundary        one job per -UnitsPerJob units: hypothesis roles and contrast pairs
                                                                                   -> math\drive\boundary-jobs.json
  boundary-apply  the parts from the answers, and one review job per supplied batch
                                                                                   -> math\drive\boundary-review-jobs.json
  boundary-settle delete each supplied part a review judged wrong
  proof           one proof-review job per -UnitsPerJob formal results             -> math\drive\proof-jobs.json
  proof-apply     write each fixed proof body that keeps every Link, then settle the proof obligations
  proof-repair    write the fixes that keep their Links and settle when no repair is needed, or emit one job
                  per batch with a fix refused for dropped Links                  -> math\drive\proof-repair-jobs.json
  theory          one job per four Theory Cards                                    -> math\drive\theory-jobs.json
  theory-apply    rewrite each Theory Card from the answers
  check           run the math audit and settle its ledger unit                    -> math-audit.json

  Each step prints one compact JSON line. A step a tool command failed answers {ok:false, step, error} and
  exits 0: its caller reads the line and stops the stage with its reason. Files stay under <staging>\math\drive.
#>
param(
    [Parameter(Mandatory)][ValidateSet('index', 'skeleton', 'notation', 'notation-apply', 'boundary', 'boundary-apply', 'boundary-settle', 'proof', 'proof-apply', 'proof-repair', 'theory', 'theory-apply', 'check', 'layer-state', 'settle')][string]$Step,
    [Parameter(Mandatory)][string]$Out,
    # layer-state and settle: the mathematics layer whose ledger obligations they read or complete.
    [ValidateSet('boundary', 'proof')][string]$Layer = '',
    [ValidateRange(1, 64)][int]$UnitsPerJob = 4,
    [ValidateSet('none', 'examples', 'examples+answers')][string]$Supply = 'examples',
    [ValidateRange(1, 64)][int]$MainResults = 7,
    [ValidateRange(2000, 200000)][int]$IndexChars = 30000,
    [string]$Tool = 'zt-digest'
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
. (Join-Path $PSScriptRoot 'step-line.ps1')
$Out = $Out.TrimEnd('\', '/')
$Work = Join-Path $Out 'math'
$Drive = Join-Path $Work 'drive'
New-Item -ItemType Directory -Force $Drive | Out-Null
$LineName = $Step

# One command: its last JSON line (or $null), its exit code and the tail of its output.
function Run([string[]]$CommandArgs) {
    $text = & $Tool @CommandArgs 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $line = @($text | Where-Object { $_.Trim().StartsWith('{') }) | Select-Object -Last 1
    $json = $null
    if ($line) { try { $json = $line | ConvertFrom-Json -Depth 64 } catch { $json = $null } }
    [pscustomobject]@{ code = $code; json = $json; tail = (@($text) | Select-Object -Last 3) -join ' | ' }
}
function Save($Path, $Value) {
    $list = @($Value)
    # -InputObject keeps a one-entry list an array (piping unwraps it to a bare object; see book-steps.ps1 Save).
    $text = if ($list.Count) { ConvertTo-Json -InputObject $list -Depth 64 } else { '[]' }
    Set-Content -LiteralPath $Path -Value $text -Encoding utf8
}
# The step's answer: its compact line and the detail file beside it (#180).
function Reply($Value, $Detail = $null) { Send-StepLine -Line $Value -Detail $Detail -Name $LineName -Out $Work }
function Fail([string]$Where, $Result) { Send-StepFail -Step $Where -Reason "$($Result.tail)" -Name $LineName -Out $Work }
# How many entries a list-typed field names; 0 when the tool printed none.
function Count-Of($Value) {
    if ($null -eq $Value) { return 0 }
    return @($Value).Count
}
# Recognize ONLY a typed planning-stop refusal (`card_locked` or `scope_refused`); never treat an untyped exit 2 as a Lock.
function Planning-Stop($RunResult) {
    if ($RunResult -and $RunResult.json) {
        $code = ''
        if ("$($RunResult.json.code)" -in @('card_locked', 'scope_refused')) { $code = "$($RunResult.json.code)" }
        elseif ("$($RunResult.json.error)" -in @('card_locked', 'scope_refused')) { $code = "$($RunResult.json.error)" }
        if ($code) {
            $ref = if ($RunResult.json.refusal) { $RunResult.json.refusal } else { $RunResult.json }
            return @{
                code = $code
                message = if ($ref.message) { "$($ref.message)" } elseif ($RunResult.json.message) { "$($RunResult.json.message)" } else { "$($RunResult.tail)" }
                tree = "$($ref.tree)"
                lock_id = $ref.lock_id
                refusal = $ref
            }
        }
    }
    return $null
}
function Fail-PlanningStop([string]$Where, $StopObj) {
    $code = if ($StopObj.code) { "$($StopObj.code)" } else { 'card_locked' }
    Send-StepFail -Step $Where -Reason "${code}: $($StopObj.message)" -Name $LineName -Out $Work -Detail @{ refusal = $StopObj.refusal } -Extra @{ code = $code; layer = 'math'; message = "$($StopObj.message)"; tree = "$($StopObj.tree)"; lock_id = $StopObj.lock_id }
}
# One math compiler step of this staging folder.
function Math([string]$StepName, [string[]]$Extra = @()) {
    $res = Run (@('math', '-Step', $StepName, '-Staging', $Out) + $Extra)
    $stop = Planning-Stop $res
    if ($stop) {
        Fail-PlanningStop $StepName $stop
    }
    return $res
}
# Each math step settles its own ready ledger units with its evidence. Boundary and proof drain in the native
# command. The book layers below still use ledger next/done/fail for their single unit.
# A refused unit is failed with the ledger's fault document (the ledger classifies it from the cause): the CLI reads -Fault as a file path or JSON
# text, never plain words (thompson1914calculus pilot, 2026-11-22: a plain-text fault stopped the boundary stage).
function Fail-Settle([string]$Id, $Token, [string]$Why) {
    $fault = [ordered]@{ schema_version = 1; unit = $Id; cause = "math_settle_refused: $Why" } | ConvertTo-Json -Compress
    Run @('ledger', 'fail', '-Out', $Out, '-Unit', $Id, '-Token', "$Token", '-Fault', $fault)
}
function Settle([string]$Layer, [string]$Evidence) {
    $result = [ordered]@{ layer = $Layer; settled = 0; refused = @(); error = $null }
    if ($Layer -in @('boundary', 'proof')) {
        $r = Run @('math-settle', '-Out', $Out, '-Layer', $Layer, '-Evidence', $Evidence, '-Owner', "math-steps $Layer")
        if ($r.code -eq 0 -and $r.json -and $r.json.ok -eq $true -and $r.json.refused -is [Array] -and $null -ne $r.json.settled) {
            return [ordered]@{ layer = $Layer; settled = [int]$r.json.settled; refused = @($r.json.refused); error = $r.json.error }
        }
        $result.error = "the $Layer settlement failed (exit $($r.code)): $($r.tail)"
        return $result
    }
    if (-not (Test-Path -LiteralPath $Evidence)) { $result.error = "no evidence file $Evidence"; return $result }
    $pageSize = 16
    $seen = @{}
    while ($true) {
        $claim = Run @('ledger', 'next', '-Out', $Out, '-Layer', $Layer, '-Take', "$pageSize", '-Lease', '1800', '-Brief', '-Owner', "math-steps $Layer")
        if ($claim.code -ne 0 -or -not $claim.json -or -not ($claim.json.PSObject.Properties.Name -contains 'units')) {
            $result.error = "the $Layer claim failed: $($claim.tail)"
            return $result
        }
        $page = @($claim.json.units | Where-Object { $_ -and $_.id })
        if (-not $page.Count) { break }
        $fresh = 0
        foreach ($u in $page) {
            $id = "$($u.id)"
            # The ledger claimed every unit it returned. A unit refused earlier in this drain became claimable
            # again: its claim is failed again with the same reason, never left held (Astra round 6).
            if ($seen.ContainsKey($id)) {
                $failed = Fail-Settle $id $u.token $seen[$id]
                if ($failed.code -ne 0 -and -not $result.error) { $result.error = "the $Layer unit $id could not be failed: $($failed.tail)" }
                continue
            }
            $fresh++
            $done = Run @('ledger', 'done', '-Out', $Out, '-Unit', $id, '-Token', "$($u.token)", '-Outputs', $Evidence)
            if ($done.code -eq 0 -and $done.json) {
                $seen[$id] = ''
                $result.settled++
            } else {
                $why = ("$($done.tail)" -replace '\s+', ' ').Trim()
                if ($why.Length -gt 300) { $why = $why.Substring(0, 300) }
                $seen[$id] = $why
                $result.refused += "${id}: $why"
                $failed = Fail-Settle $id $u.token $why
                if ($failed.code -ne 0 -and -not $result.error) { $result.error = "the $Layer unit $id could not be failed: $($failed.tail)" }
            }
        }
        # A failed `ledger fail` stops the drain only after every unit of this claimed page is closed.
        if ($result.error) { return $result }
        # A page of repeats only that is not full holds no unseen unit: the drain is over. A full page of repeats
        # may hide unseen units behind them; the next page shows them (each repeat spends one attempt).
        if (-not $fresh -and $page.Count -lt $pageSize) { break }
    }
    return $result
}
# One step's answer with its settlement: an error stops the step; the counts go on the line, the refusals in the detail.
function Reply-Settled($Line, $Settle, $Detail) {
    $full = [ordered]@{ step = $Detail; settle = $Settle }
    if ($Settle.error) { Send-StepFail -Step "$($Settle.layer) settle" -Reason $Settle.error -Name $LineName -Out $Work -Detail $full }
    $Line.settled = [int]$Settle.settled
    $Line.settle_refused = @($Settle.refused).Count
    Reply $Line $full
}
# The jobs one plan command printed, saved for the stage's content managers.
function Save-Jobs([string]$Name, $Result) {
    $jobs = @($Result.json.jobs | Where-Object { $_ })
    $file = Join-Path $Drive $Name
    Save $file $jobs
    return [pscustomobject]@{ count = $jobs.Count; file = $file }
}

# The evidence file each per-unit mathematics layer completes with (the compiler writes it at its last step).
$Evidence = @{ boundary = 'math/boundary/settled.json'; proof = 'math/proof/applied.json' }

switch ($Step) {
    'layer-state' {
        # A resume starts a math stage from the ledger (thompson1914calculus pilot, 2026-11-22: a resume planned the
        # boundary stage again and the ledger refused to rebind its open unit): the layer's obligations and evidence.
        if (-not $Layer) { Send-StepFail -Step 'layer-state' -Reason 'layer-state needs -Layer' -Name $LineName -Out $Work }
        $r = Run @('ledger', 'status', '-Out', $Out, '-Layer', $Layer, '-CountsOnly')
        if ($r.code -ne 0 -or -not $r.json) { Fail 'layer-state' $r }
        $c = $r.json.counts.per_layer.$Layer
        $n = { param($v) [int]$(if ($null -eq $v) { 0 } else { $v }) }
        # Honest per-layer counts: `noop` and `refused` are attributes of `done` units, not disjoint states.
        $total = & $n $c.total
        $done = & $n $c.done
        $failedCount = (& $n $c.failed) + (& $n $c.blocked)
        $open = (& $n $c.registered) + (& $n $c.ready) + (& $n $c.claimed) + (& $n $c.retry)
        if ($open -eq 0 -and (& $n $c.open) -gt 0) { $open = & $n $c.open }
        Reply ([ordered]@{
            ok = $true; layer = $Layer
            total = $total; done = $done; open = $open; failed = $failedCount
            evidence = (Test-Path -LiteralPath (Join-Path $Out $Evidence[$Layer]))
        }) $r.json.counts
    }
    'settle' {
        # The ledger settle alone, with the layer's own evidence: a resume whose compiler steps already finished.
        if (-not $Layer) { Send-StepFail -Step 'settle' -Reason 'settle needs -Layer' -Name $LineName -Out $Work }
        Reply-Settled ([ordered]@{ ok = $true; layer = $Layer }) (Settle $Layer $Evidence[$Layer]) @{ layer = $Layer }
    }
    'index' {
        # The statement finder (owner, 2026-11-21): DeepSeek reads every prepared section with its line numbers and
        # lists the book's definitions, results, examples and exercises, numbered or not. One job per -IndexChars.
        $r = Math 'index' @('-IndexChars', "$IndexChars")
        if (-not $r.json -or $r.json.ok -ne $true) { Fail 'index' $r }
        $saved = Save-Jobs 'index-jobs.json' $r
        # repair: the jobs this plan sends back with the book-level findings of the joined answers (P1a M2.1).
        Reply @{ ok = $true; sections = [int]$r.json.sections; chars = [int]$r.json.chars; repair = [int]$r.json.repair; jobs = $saved.count; file = $saved.file } $r.json
    }
    'skeleton' {
        # One process: the index from the finder's checked answers, the prompt files the model stage reads, and the
        # unit and Theory Card skeleton. The line carries their counts; each command's own line is the detail.
        $index = Math 'index-apply'
        if (-not $index.json -or $index.json.ok -ne $true) { Fail 'index' $index }
        $docs = Math 'docs'
        if (-not $docs.json -or $docs.json.ok -ne $true) { Fail 'docs' $docs }
        $skeleton = Math 'skeleton' @('-Apply')
        if (-not $skeleton.json -or $skeleton.json.ok -ne $true) { Fail 'skeleton' $skeleton }
        $ix = $index.json
        $sk = $skeleton.json
        # The three book layers settle in their dependency order: index, docs, then the skeleton.
        $settle = [ordered]@{ layer = 'math-index, math-docs, math-skeleton'; settled = 0; refused = @(); error = $null }
        foreach ($pair in @(@('math-index', 'index.json'), @('math-docs', 'docs.json'), @('math-skeleton', 'units.json'))) {
            $one = Settle $pair[0] (Join-Path $Work $pair[1])
            $settle.settled += $one.settled
            $settle.refused += @($one.refused)
            if ($one.error) { $settle.error = $one.error; $settle.layer = $pair[0]; break }
        }
        # Bug B: the settled skeleton registers one model build per allocated unit, so the model stage (and a mode
        # math repair) builds every unit; idempotent on a replay.
        if (-not $settle.error) {
            $reg = Run @('ledger', 'math', '-Out', $Out, '-Layer', 'models')
            if ($reg.code -ne 0) { $settle.error = "the unit builds were not registered: $($reg.tail)"; $settle.layer = 'models' }
        }
        Reply-Settled ([ordered]@{
            ok = $true
            index_units = [int]$ix.units; index_forms = (Keys-Of $ix.forms); index_examples = [int]$ix.examples; index_exercises = [int]$ix.exercises
            docs_files = (Count-Of $docs.json.files)
            # A replay allocates nothing new: `skeleton_units` counts the allocated units, `skeleton_created` the new ones (Bug H).
            skeleton_units = [int]$sk.units; skeleton_created = [int]$sk.created; skeleton_theories = [int]$sk.theories
        }) $settle @{ index = $ix; docs = $docs.json; skeleton = $sk }
    }
    'notation' {
        $r = Math 'notation'
        if ($r.code -ne 0 -or -not $r.json) { Fail 'notation' $r }
        $saved = Save-Jobs 'notation-jobs.json' $r
        Reply @{ ok = $true; candidates = [int]$r.json.candidates; jobs = $saved.count; file = $saved.file } $r.json
    }
    'notation-apply' {
        # A refused table (no answer file or malformed rows) keeps the tool's ok:false and reason, so the caller can go on without it.
        $r = Math 'notation-apply' @('-Apply')
        if (-not $r.json -or ($r.code -ne 0 -and $r.json.ok -ne $false)) { Fail 'notation-apply' $r }
        $line = [ordered]@{ ok = ($r.json.ok -eq $true); symbols = [int]$r.json.symbols; card = "$($r.json.card)"; error = "$($r.json.error)"; disposition = "$($r.json.disposition)" }
        if ($r.json.ok -ne $true) { Reply $line $r.json }
        Reply-Settled $line (Settle 'notation' (Join-Path $Work 'notation\applied.json')) $r.json
    }
    'boundary' {
        $r = Math 'boundary' @('-UnitsPerJob', "$UnitsPerJob", '-Supply', $Supply)
        if ($r.code -ne 0 -or -not $r.json) { Fail 'boundary' $r }
        $saved = Save-Jobs 'boundary-jobs.json' $r
        # The plan's units become ledger obligations (R237) before any job runs.
        $reg = Run @('ledger', 'math', '-Out', $Out, '-Layer', 'boundary')
        if ($reg.code -ne 0) { Fail 'boundary register' $reg }
        Reply @{ ok = $true; units = [int]$r.json.units; jobs = $saved.count; file = $saved.file } $r.json
    }
    'boundary-apply' {
        $r = Math 'boundary-apply' @('-Supply', $Supply)
        if ($r.code -ne 0 -or -not $r.json) { Fail 'boundary-apply' $r }
        $saved = Save-Jobs 'boundary-review-jobs.json' $r
        Reply @{ ok = $true; created = [int]$r.json.created; skipped_supplied = [int]$r.json.skipped_supplied; jobs = $saved.count; file = $saved.file } $r.json
    }
    'boundary-settle' {
        $r = Math 'boundary-settle'
        if ($r.code -ne 0 -or -not $r.json) { Fail 'boundary-settle' $r }
        Reply-Settled ([ordered]@{ ok = $true; kept = [int]$r.json.kept; deleted = [int]$r.json.deleted; unreviewed = [int]$r.json.unreviewed }) (Settle 'boundary' $Evidence.boundary) $r.json
    }
    'proof' {
        $r = Math 'proof' @('-UnitsPerJob', "$UnitsPerJob")
        if ($r.code -ne 0 -or -not $r.json) { Fail 'proof' $r }
        $saved = Save-Jobs 'proof-jobs.json' $r
        # Reviewed and unmet proofs become ledger obligations (R240, Bug C) before any job runs.
        $reg = Run @('ledger', 'math', '-Out', $Out, '-Layer', 'proof')
        if ($reg.code -ne 0) { Fail 'proof register' $reg }
        Reply @{ ok = $true; units = [int]$r.json.units; unmet = [int]$r.json.unmet; jobs = $saved.count; file = $saved.file } $r.json
    }
    'proof-apply' {
        # The tool counts its clean steps in `ok`, so its line is the nested answer, not this step's envelope.
        # The tool counts its clean steps in `ok`; this step's own ok stays a boolean, and its counts are flat.
        $r = Math 'proof-apply'
        if ($r.code -ne 0 -or -not $r.json) { Fail 'proof-apply' $r }
        # The reviewed proofs settle; an unmet one waits on its unit's build and stays a gap of the run (Bug C).
        Reply-Settled ([ordered]@{ ok = $true; steps_ok = [int]$r.json.ok; fixed = [int]$r.json.fixed; refused = [int]$r.json.refused; parts = (Count-Of $r.json.parts) }) (Settle 'proof' $Evidence.proof) $r.json
    }
    'proof-repair' {
        # Apply once. Only a fix refused for dropped Links goes back to its reviewer before settlement.
        $a = Math 'proof-apply'
        if ($a.code -ne 0 -or -not $a.json) { Fail 'proof-apply' $a }
        if ($null -ne $a.json.repair -and [int]$a.json.repair -eq 0) {
            $r = @{ json = @{ ok = $true; repair = 0; jobs = @() } }
        } else {
            $r = Math 'proof-repair'
            if ($r.code -ne 0 -or -not $r.json -or $r.json.ok -ne $true) { Fail 'proof-repair' $r }
        }
        $repairCount = if ($null -ne $a.json.repair) { [int]$a.json.repair } else { [int]$r.json.repair }
        $saved = Save-Jobs 'proof-repair-jobs.json' $r
        $line = [ordered]@{ ok = $true; fixed = [int]$a.json.fixed; refused = [int]$a.json.refused; repair = $repairCount; jobs = $saved.count; file = $saved.file }
        $detail = @{ apply = $a.json; repair = $r.json }
        if ($repairCount -eq 0) {
            Reply-Settled $line (Settle 'proof' $Evidence['proof']) $detail
        } else {
            Reply $line $detail
        }
    }
    'theory' {
        $r = Math 'theory' @('-MainResults', "$MainResults")
        if ($r.code -ne 0 -or -not $r.json) { Fail 'theory' $r }
        $saved = Save-Jobs 'theory-jobs.json' $r
        Reply @{ ok = $true; theories = [int]$r.json.theories; jobs = $saved.count; file = $saved.file } $r.json
    }
    'theory-apply' {
        $r = Math 'theory-apply' @('-MainResults', "$MainResults")
        if ($r.code -ne 0 -or -not $r.json) { Fail 'theory-apply' $r }
        Reply @{ ok = ($r.json.ok -ne $false); theories = [int]$r.json.theories; answered = [int]$r.json.answered } $r.json
    }
    'check' {
        $r = Run @('math-check-settle', '-Out', $Out, '-Owner', 'math-steps math-check')
        if ($r.code -ne 0 -or -not $r.json) { Fail 'check' $r }
        if ($null -eq $r.json.units -or $r.json.by_rule -isnot [pscustomobject] -or
            $null -eq $r.json.settled -or $r.json.ok -isnot [bool]) {
            $r.tail = "invalid math-check-settle response: $($r.tail)"
            Fail 'check' $r
        }
        Reply ([ordered]@{
            ok = $r.json.ok; units = [int]$r.json.units; theories = [int]$r.json.theories; faults = [int]$r.json.faults
            rules = (Keys-Of $r.json.by_rule); report = "$($r.json.report)"
            settled = [int]$r.json.settled; settle_refused = [int]$r.json.settle_refused
        }) $r.json
    }
}



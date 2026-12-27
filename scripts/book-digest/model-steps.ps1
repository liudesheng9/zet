#Requires -Version 7.5
<#
.SYNOPSIS
  The model layer's deterministic command chains, one step per call (#177, #180). A DeepSeek job runs one step
  and replies with its last line, so no Claude relay runs a single command.

  pwsh -NoProfile -File model-steps.ps1 -Step start|brief|fill|derive|review|split|close|report|explain|explain-apply|finish -Out <staging>

  start   release the Model claims a stopped run left, list the Model Cards of the book, claim a block of
          up to -Take ready Model units (lease 7200 s), plan the block's architect batches, and name them
  brief   the brief jobs of one batch's models                                  -> drive\jobs.json
  fill    admit the batch's planned models through their renewed claims and write fill jobs
                                                                                -> drive\jobs.json
  derive  the Derivation jobs of the batch                                      -> drive\jobs.json
  review  one review job per model: it continues the model's conversation (the math variant, with
          -IndependentReview, starts the reviewer's own `<slug>:review` conversation)  -> drive\jobs.json
  split   apply the review verdicts (and the composers' -Need requests)         -> drive\jobs.json
  close   the build faults back to the writers once; the last round that sends nothing back also writes
          the batch report (-Report)                                            -> drive\jobs.json
  report  one report per model of the batch
  explain one explain job per model of the batch, continuing the model's conversation, with the
          architect's explain design (-Batch, §3.7)                             -> drive\jobs.json
  explain-apply the explanation answers of the batch (and one fix job per refused part)
                                                                                -> drive\apply-jobs.json
  finish  every named unit's checked completion, in one command, and the layer gate

  #180: each step prints ONE compact JSON line: `ok` first, then the counts, the packed plans and the file paths
  the module reads, at most 400 characters. The full data (the tool's own lines, the per-model report rows) goes
  to <staging>\models\drive-lines\<step>.json, named in the line as `detail`. Native `model-start` claims the
  block and returns its architect plan as `concept:<addresses>;formal:<addresses>`.
  Files stay under <staging>\models\drive; a batch step names its files after its batch folder (jobs.<batch>.json).
#>
param(
    [Parameter(Mandatory)][ValidateSet('start', 'brief', 'fill', 'derive', 'review', 'review-audit', 'split', 'close', 'report', 'explain', 'explain-apply', 'finish')][string]$Step,
    [Parameter(Mandatory)][string]$Out,
    [string]$Work = '',
    [string]$Models = '',
    [string]$Units = '',
    [string]$CitationKey = '',
    [string]$Level = '',
    [string]$Need = '',
    [string]$BriefDoc = '',
    [string]$FillDoc = '',
    [string]$ReviewDoc = '',
    [string]$Only = '',
    [string]$SkipForms = '',
    [int]$PerConcept = 2,
    [int]$PerSonnet = 8,
    # Empirical models per architect batch (docs/empirical-models-proposal.md §8.5).
    [int]$PerEmpirical = 4,
    [int]$Take = 8,
    [string]$Owner = 'models',
    [int]$MaxSentences = 12,
    [int]$MaxChars = 400,
    [int]$MaxSteps = 6,
    [int]$MaxExplainSentences = 16,
    [int]$MaxExplainChars = 600,
    [switch]$Rebuild,
    [switch]$Changed,
    [switch]$IndependentReview,
    [switch]$Batch,
    [switch]$SkipRenew,
    [string]$Lane = '',
    [switch]$KeepClaims,
    [string]$Tool = 'zt-digest',
    [int]$Lease = 7200
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
. (Join-Path $PSScriptRoot 'step-line.ps1')
$Out = $Out.TrimEnd('\', '/')
$ModelWork = Join-Path $Out 'models'
$Drive = Join-Path $ModelWork 'drive'
New-Item -ItemType Directory -Force $Drive | Out-Null
$LineName = $Step
# The book's Citation key: the step's own option, else the prepared run's manifest.json. A resume names only `out`,
# so this is where its model layer finds the book's identity (#181).
function Book-Key([string]$Value) {
    $v = "$Value".Trim()
    if ($v) { return $v }
    $manifest = Join-Path $Out 'manifest.json'
    if (Test-Path -LiteralPath $manifest) {
        try {
            $doc = Get-Content -LiteralPath $manifest -Raw -Encoding utf8 | ConvertFrom-Json -Depth 8
            if ($doc -and "$($doc.citation_key)".Trim()) { return "$($doc.citation_key)".Trim() }
        } catch { }
    }
    return $v
}
$CitationKey = Book-Key $CitationKey
$Limits = "-MaxSentences $MaxSentences -MaxChars $MaxChars -MaxSteps $MaxSteps -MaxExplainSentences $MaxExplainSentences -MaxExplainChars $MaxExplainChars"
# The math variant's own instruction files (base 5.6.5 / math): every compiler step takes them.
$Docs = @()
if ($BriefDoc) { $Docs += @('-BriefDoc', "$BriefDoc") }
if ($FillDoc) { $Docs += @('-FillDoc', "$FillDoc") }
if ($ReviewDoc) { $Docs += @('-ReviewDoc', "$ReviewDoc") }

# One command: its last JSON line (or $null), its exit code and the tail of its output.
function Run([string[]]$CommandArgs) {
    $text = & $Tool @CommandArgs 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $line = @($text | Where-Object { $_.Trim().StartsWith('{') }) | Select-Object -Last 1
    $json = $null
    if ($line) { try { $json = $line | ConvertFrom-Json -Depth 64 } catch { $json = $null } }
    [pscustomobject]@{ code = $code; json = $json; tail = ((@($text) | Select-Object -Last 3) -join ' | ') }
}
# A lane's block files (atkinson2015lectures, 2026-11-01): blocks run side by side, so the files a block keeps
# between its steps carry the lane's name; a batch's own files already carry its batch folder (Batch-File).
function Lane-File([string]$Name) {
    if (-not $Lane -or @('units.json', 'models.json', 'batches.json') -notcontains $Name) { return $Name }
    return "$([IO.Path]::GetFileNameWithoutExtension($Name)).$Lane$([IO.Path]::GetExtension($Name))"
}
function Save($Name, $Value) { ConvertTo-Json -InputObject $Value -Depth 64 | Set-Content -LiteralPath (Join-Path $Drive (Lane-File $Name)) -Encoding utf8 }
# A custom start publishes its block manifests in -Work. Ordinary compiler batches also pass -Work,
# but read the shared block's manifests in models/drive when their own directory has no manifest.
$ManifestDrive = $Drive
if ($Work.Trim() -and ($Step -in @('start', 'finish') -or
    (Test-Path -LiteralPath (Join-Path $Work (Lane-File 'units.json')) -PathType Leaf))) {
    $ManifestDrive = $Work
}
function Load($Name) { $p = Join-Path $ManifestDrive (Lane-File $Name); if (Test-Path -LiteralPath $p) { Get-Content -LiteralPath $p -Raw -Encoding utf8 | ConvertFrom-Json -Depth 64 } }
# The step's answer: its compact line and the detail file beside it (#180).
function Reply($Value, $Detail = $null) { Send-StepLine -Line $Value -Detail $Detail -Name $LineName -Out $ModelWork }
function Fail([string]$Where, $Result) { Send-StepFail -Step $Where -Reason "$(@($Result.tail) | Select-Object -Last 1)" -Name $LineName -Out $ModelWork }
# The model a claimed unit names (the model compiler's own reading of a claim's inputs).
function Address($Unit) {
    $inputs = $Unit.inputs
    if (-not $inputs) { return '' }
    if ($inputs.header) { return "$($inputs.header)" }
    if ($inputs.model) { return "$($inputs.model)" }
    return ''
}
# The claimed units this step holds, as the "unit:token" list the tool takes.
function Held() {
    # Not `$units`: a parameter's type constraint also holds for a local of the same name (case-insensitive).
    $heldUnits = @(Load 'units.json' | Where-Object { $_ -and $_.id -and $_.token })
    if ($Units) {
        $wantedUnits = @($Units.Split(',') | Where-Object { $_ })
        $heldUnits = @($heldUnits | Where-Object { $wantedUnits -contains "$($_.id):$($_.token)" })
    }
    return $heldUnits
}
# A step of a batch renews the block's claims first: the compiler's chains outlive a claim's lease.
function Renew() {
    if ($SkipRenew) { return }
    $list = (@(Load 'units.json' | Where-Object { $_ -and $_.id -and $_.token }) | ForEach-Object { "$($_.id):$($_.token)" }) -join ','
    if (-not $list) { return }
    Run @('ledger', 'hold', '-Out', $Out, '-Units', "$list", '-Seconds', '1', '-Every', '1') | Out-Null
}
# A batch's own file name: `jobs.json` -> `jobs.m-Key_3_a.json` for the batch in models\m-Key_3_a. Batches run
# side by side (live run 2026-10-29: a shared jobs.json let one batch's brief overwrite the other's before its
# writers read it), so no batch step writes a file another batch writes.
function Batch-File([string]$Name) {
    if (-not $Work) { return $Name }
    $leaf = Split-Path $Work.TrimEnd('\', '/') -Leaf
    return "$([IO.Path]::GetFileNameWithoutExtension($Name)).$leaf$([IO.Path]::GetExtension($Name))"
}
# The jobs one compiler command printed, saved for the batch's writers.
function Jobs($Name, $Result) {
    $Name = Batch-File $Name
    $jobs = @($Result.json.jobs | Where-Object { $_ })
    Save $Name $jobs
    return (Join-Path $Drive $Name)
}
# Recognize ONLY a typed planning-stop refusal (`card_locked` or `scope_refused`); never treat an untyped exit 2 as a Lock.
function Planning-Stop($RunResult) {
    if ($RunResult -and $RunResult.json) {
        $code = ''
        if ("$($RunResult.json.code)" -in @('card_locked', 'scope_refused')) { $code = "$($RunResult.json.code)" }
        elseif ("$($RunResult.json.error)" -in @('card_locked', 'scope_refused')) { $code = "$($RunResult.json.error)" }
        if ($code) {
            $ref = if ($RunResult.json.refusal) { $RunResult.json.refusal } else { $RunResult.json }
            $lockedUnit = @($RunResult.json.results | Where-Object { $_ -and "$($_.code)" -in @('card_locked', 'scope_refused') }) | Select-Object -First 1
            if (-not $lockedUnit -and $RunResult.json.explain) {
                $lockedUnit = @($RunResult.json.explain | Where-Object { $_ -and "$($_.code)" -in @('card_locked', 'scope_refused') }) | Select-Object -First 1
            }
            return @{
                code = $code
                unit = if ($lockedUnit) { "$($lockedUnit.unit)" } else { '' }
                message = if ($ref.message) { "$($ref.message)" } elseif ($RunResult.json.message) { "$($RunResult.json.message)" } else { "$($RunResult.tail)" }
                tree = "$($ref.tree)"
                lock_id = $ref.lock_id
                refusal = $ref
            }
        }
    }
    return $null
}
function Fail-PlanningStop([string]$Where, $StopObj, $Detail = $null) {
    $code = if ($StopObj.code) { "$($StopObj.code)" } else { 'card_locked' }
    Send-StepFail -Step $Where -Reason "${code}: $($StopObj.message)" -Name $LineName -Out $ModelWork -Detail $Detail -Extra @{ code = $code; layer = 'models'; unit = "$($StopObj.unit)"; message = "$($StopObj.message)"; tree = "$($StopObj.tree)"; lock_id = $StopObj.lock_id }
}
function Compiler([string]$StepName, [string[]]$Extra = @()) {
    $argv = @('model', '-Step', $StepName, '-Work', $Work, '-Staging', $Out)
    $argv += $Docs
    $argv += $Extra
    $res = Run $argv
    $stop = Planning-Stop $res
    if ($stop) {
        Fail-PlanningStop $StepName $stop @{ refusal = $stop.refusal }
    }
    return $res
}
# A model's own status, packed as `address:status` pairs (#180): the module reads a short list, never a row
# per model. A status is `done`, `failed` or `skipped`.
# A model's address without its book key (`Key/2|a` -> `2|a`): the step lines name models this way and the module
# adds the key back, so a batch's line fits its 400 characters (live run 2026-10-26: six full addresses overflowed).
function Short([string]$Address) {
    $at = $Address.IndexOf('/')
    if ($at -lt 0) { return $Address }
    return $Address.Substring($at + 1)
}
function Status-List($Rows) {
    return (@(@($Rows) | Where-Object { $_ -and $_.model } | ForEach-Object { $st = if ($_.status) { "$($_.status)" } else { 'done' }; "$(Short "$($_.model)"):$st" }) -join ';')
}

if (($PSBoundParameters.ContainsKey('Models') -or $Step -in @('brief', 'fill', 'explain')) -and
    -not @($Models.Split(',') | Where-Object { $_.Trim() }).Count) {
    Send-StepFail -Step $Step -Reason "$Step requires a non-empty -Models selection" -Name $LineName -Out $ModelWork
}

switch ($Step) {
    'start' {
        if ($Lane) { $LineName = "start.$Lane" }
        $argv = @('model-start', '-Out', $Out, '-Work', $ManifestDrive, '-Owner', $Owner,
            '-Take', "$Take", '-Lease', "$Lease", '-PerConcept', "$PerConcept",
            '-PerSonnet', "$PerSonnet", '-PerEmpirical', "$PerEmpirical")
        if ($CitationKey) { $argv += @('-CitationKey', $CitationKey) }
        if ($Only) { $argv += @('-Only', $Only) }
        if ($SkipForms) { $argv += @('-SkipForms', $SkipForms) }
        if ($Level) { $argv += @('-Level', $Level) }
        if ($Lane) { $argv += @('-Lane', $Lane) }
        if ($KeepClaims) { $argv += '-KeepClaims' }
        if ($Rebuild) { $argv += '-Rebuild' }
        $r = Run ($argv + $Docs)
        $stop = Planning-Stop $r
        if ($stop) { Fail-PlanningStop 'start' $stop $r.json }
        $releaseFailed = $r.json.step -eq 'release' -and $r.json.ok -eq $false -and $r.json.detail
        if (-not $releaseFailed -and ($r.code -ne 0 -or -not $r.json -or $r.json.ok -ne $true -or
            $null -eq $r.json.claimed -or $r.json.plan -isnot [string])) {
            Fail 'start' $r
        }
        # The workflow reads each model address from plan. Keep it whole and let the line writer enforce the limit.
        # The native command already wrote the full detail and the lane's block files.
        Write-Output (Step-FitLine (Step-LineFields (ConvertTo-StepFields $r.json)) $LineName (Step-LineDir $ModelWork))
        exit 0
    }
    'brief' {
        Renew
        $extra = @('-Models', $Models)
        if ($Rebuild) { $extra += '-Rebuild' }
        if ($Level) { $extra += @('-Level', $Level) }
        $r = Compiler 'brief' ($extra + $Limits.Split(' '))
        if (-not $r.json) { Fail 'brief' $r; break }
        $file = Jobs 'jobs.json' $r
        # `resumed`: a model whose accepted build only lacks unwritten parts; its job is in the same file (2026-11-13).
        Reply @{ ok = $true; step = 'brief'; jobs = @($r.json.jobs).Count; file = $file; skipped = (@($r.json.skipped | Where-Object { $_ } | ForEach-Object { Short "$(if ($_.model) { $_.model } else { $_ })" }) -join ','); resumed = (@($r.json.resumed | Where-Object { $_ } | ForEach-Object { Short "$(if ($_.model) { $_.model } else { $_ })" }) -join ',') } $r.json
    }
    'fill' {
        if (-not $Work.Trim()) {
            Send-StepFail -Step 'fill' -Reason 'fill requires -Work' -Name $LineName -Out $ModelWork
            break
        }
        $selection = @($Models.Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        $held = @(Held | Where-Object { $selection -contains (Address $_) })
        if (-not $held.Count) {
            Send-StepFail -Step 'fill' -Reason 'fill has no held claims for -Models' -Name $LineName -Out $ModelWork
            break
        }
        $batchName = Batch-File 'fill-batches.json'
        $renewName = Batch-File 'fill-units.json'
        Save $batchName @(@{ work = $Work; models = $selection; jobs_file = (Join-Path $Drive (Batch-File 'jobs.json')) })
        Save $renewName $held
        $argv = @(
            'model', '-Step', 'fill', '-Staging', $Out,
            '-BatchesFile', (Join-Path $Drive $batchName),
            '-RenewUnits', (Join-Path $Drive $renewName)
        )
        $r = Run ($argv + $Docs + $Limits.Split(' '))
        $stop = Planning-Stop $r
        if ($stop) { Fail-PlanningStop 'fill' $stop $r.json }
        $rows = @($r.json.batches | Where-Object { $_ })
        $result = if ($rows.Count -eq 1) { $rows[0].result } else { $null }
        if ($null -eq $result -or $result.jobs -isnot [Array] -or
            (@($result.jobs).Count -eq 0 -and ($r.code -ne 0 -or $r.json.ok -ne $true -or $result.ok -ne $true))) {
            $why = if ($r.json.error) { $r.json.error }
                elseif ($rows.Count -eq 1 -and $rows[0].error) { $rows[0].error }
                elseif ($result.failed) { "fill failed for $($result.failed)" }
                else { $r.tail }
            Send-StepFail -Step 'fill' -Reason "$why" -Name $LineName -Out $ModelWork -Detail $r.json
            break
        }
        $file = Jobs 'jobs.json' @{ json = $result }
        $pack = {
            param([string]$Pairs)
            (@($Pairs.Split(';') | Where-Object { $_ } | ForEach-Object { Short $_ }) -join ';')
        }
        Reply @{
            ok = $true; partial = ($result.ok -ne $true); failed = "$($result.failed)"
            step = 'fill'; plans = [int]$result.plans; derive = [bool]$result.derive
            review = [bool]$result.review; jobs = (Count-Of $result.jobs); file = $file
            deferred = (& $pack "$($result.deferred)"); statuses = (& $pack "$($result.statuses)")
        } $r.json
    }
    'derive' {
        Renew
        $r = Compiler 'derive'
        if (-not $r.json) { Fail 'derive' $r; break }
        $file = Jobs 'jobs.json' $r
        Reply @{ ok = $true; step = 'derive'; jobs = @($r.json.jobs).Count; file = $file } $r.json
    }
    'review' {
        Renew
        $extra = @()
        if ($Changed) { $extra += '-Changed' }
        # #194: the math variant reviews in its own conversation (`<slug>:review`); the economics
        # variant's reviewer continues the model's conversation.
        if ($IndependentReview) { $extra += '-IndependentReview' }
        $r = Compiler 'review' $extra
        if (-not $r.json) { Fail 'review' $r; break }
        $file = Jobs 'jobs.json' $r
        Reply @{ ok = $true; step = 'review'; jobs = @($r.json.jobs).Count; file = $file } $r.json
    }
    'review-audit' {
        Renew
        $r = Compiler 'review-audit'
        if (-not $r.json -or $r.code -ne 0 -or $r.json.ok -eq $false) { Fail 'review-audit' $r; break }
        Reply @{ ok = $true; step = 'review-audit'; needs_split = [bool]$r.json.needs_split; ok_count = [int]$r.json.verdicts.ok; fix = [int]$r.json.verdicts.fix; split = [int]$r.json.verdicts.split } $r.json
    }
    'split' {
        Renew
        $extra = @()
        if ($Need) { $extra += @('-Need', $Need) }
        $r = Compiler 'split' $extra
        if (-not $r.json -or $r.code -ne 0 -or $r.json.ok -eq $false) { Fail 'split' $r; break }
        $file = Jobs 'jobs.json' $r
        Reply @{ ok = $true; step = 'split'; jobs = @($r.json.jobs).Count; file = $file } $r.json
    }
    'close' {
        Renew
        $r = Compiler 'close' @('-Report')
        if (-not $r.json) { Fail 'close' $r; break }
        $file = Jobs 'jobs.json' $r
        $report = $r.json.report
        # Not `$models`: the `-Models` parameter's type constraint also holds for a local of the same name.
        $reportRows = @($report.models | Where-Object { $_ })
        $closeReply = @{
            ok = $true; step = 'close'; jobs = @($r.json.jobs).Count; faults = [int]$r.json.faults
            unowned = @($r.json.unowned | Where-Object { $_ }).Count; report_models = $reportRows.Count
            statuses = (Status-List $reportRows); file = $file
        }
        if ($r.json.rereview -and [int]$r.json.rereview -gt 0) { $closeReply.rereview = [int]$r.json.rereview }
        if ($r.json.pending_reviews -and [int]$r.json.pending_reviews -gt 0) { $closeReply.pending_reviews = [int]$r.json.pending_reviews }
        Reply $closeReply @{ report = $report; close = $r.json }
    }
    'report' {
        Renew
        $r = Compiler 'report'
        if (-not $r.json) { Fail 'report' $r; break }
        Save (Batch-File 'report.json') $r.json
        $reportRows = @($r.json.models | Where-Object { $_ })
        Reply @{ ok = $true; step = 'report'; models = $reportRows.Count; statuses = (Status-List $reportRows); file = (Join-Path $Drive (Batch-File 'report.json')) } $r.json
    }
    'explain' {
        # §3.7: after the close rounds the batch writes the explanations in its models' own
        # conversations, from the architect's explain design. One job per model; a model whose
        # Derivation parts are all explained needs no job.
        Renew
        $extra = @('-Models', $Models)
        if ($Batch) { $extra += '-Batch' }
        $r = Compiler 'explain' $extra
        if (-not $r.json) { Fail 'explain' $r; break }
        $file = Jobs 'jobs.json' $r
        Reply @{ ok = $true; step = 'explain'; jobs = @($r.json.jobs).Count; parts = [int]$r.json.parts; file = $file } $r.json
    }
    'explain-apply' {
        # The answers of the batch's explain jobs: accepted text is written; a refused part comes
        # back as one fix job in the same conversation (at most three rounds in all).
        Renew
        $r = Compiler 'explain-apply' $Limits.Split(' ')
        if (-not $r.json) { Fail 'explain-apply' $r; break }
        $file = Jobs 'apply-jobs.json' $r
        Reply @{ ok = $true; step = 'explain-apply'; jobs = (Count-Of $r.json.jobs); applied = [int]$r.json.applied; refused = (Count-Of $r.json.refused); blocked = (Count-Of $r.json.blocked); file = $file } $r.json
    }
    'finish' {
        $held = @(Load 'units.json' | Where-Object { $_ -and $_.id -and $_.token })
        if ($Units) { $held = @(Held) }
        if (-not $held.Count) {
            $gate = Run @('ledger', 'gate', '-Out', $Out, '-Layer', 'models', '-Brief')
            $gateFields = @{}
            if ($gate.json -and $gate.json.counts) { $gateFields.gate_complete = ($gate.json.complete -eq $true); $gateFields.gate_open = [int]$gate.json.counts.open }
            Reply (@{ ok = $true } + $gateFields) @{ results = @(); gate = $gate.json }
            break
        }
        $pending = @($held)
        $results = @()
        $explains = @()
        $explainDone = 0
        $explainReady = 0
        $round = 0
        $stopObj = $null
        $fatalStop = $null
        $badBatch = $null
        while ($pending.Count) {
            $round++
            if ($round -eq 1) {
                $list = ($pending | ForEach-Object { "$($_.id):$($_.token)" }) -join ','
                $b = Run @('finish-batch', '-Out', $Out, '-Units', "$list")
            } else {
                $remName = Lane-File "finish-rem-$round.json"
                ConvertTo-Json -InputObject @($pending) -Depth 64 | Set-Content -LiteralPath (Join-Path $Drive $remName) -Encoding utf8
                $b = Run @('finish-batch', '-Out', $Out, '-UnitsFile', (Join-Path $Drive $remName))
            }
            $stopObj = Planning-Stop $b
            if ($b.json -and $b.json.kind -eq 'finish_batch' -and ($b.json.results -is [Array])) {
                $results += @($b.json.results | Where-Object { $_ -and $_.status -ne 'not_run' })
                if ($b.json.explain) { $explains += @($b.json.explain) }
                $explainDone += [int]$b.json.explain_done
                $explainReady += [int]$b.json.explain_ready
            }
            if ($stopObj) { break }
            if (-not $b.json -or $b.json.kind -ne 'finish_batch' -or -not ($b.json.results -is [Array])) {
                $badBatch = $b
                break
            }
            $stopReason = "$($b.json.stop_reason)"
            $notRun = [int]$b.json.not_run
            if ($stopReason -eq 'transport' -or $stopReason -eq 'archive_identity') {
                $fatalStop = "${stopReason}: $notRun model unit(s) not run"
                break
            }
            if ($stopReason -eq 'budget' -or $notRun -gt 0) {
                if (-not $b.json.file -or -not (Test-Path -LiteralPath "$($b.json.file)")) {
                    $fatalStop = "budget_continuation: missing remaining detail for $notRun model unit(s)"
                    break
                }
                $full = Get-Content -LiteralPath "$($b.json.file)" -Raw -Encoding utf8 | ConvertFrom-Json -Depth 64
                $nextPending = @($full.remaining | Where-Object { $_ -and $_.id -and $_.token })
                if ($nextPending.Count -eq 0) {
                    $fatalStop = "budget_continuation: empty remaining set for $notRun model unit(s)"
                    break
                }
                if ($nextPending.Count -ge $pending.Count) {
                    $fatalStop = "budget_continuation: remaining set did not shrink ($($nextPending.Count) >= $($pending.Count))"
                    break
                }
                $pending = $nextPending
                continue
            }
            break
        }
        $gate = Run @('ledger', 'gate', '-Out', $Out, '-Layer', 'models', '-Brief')
        if ($stopObj) {
            Fail-PlanningStop 'finish' $stopObj @{ results = $results; explain = $explains; gate = $gate.json; refusal = $stopObj.refusal }
            break
        }
        if ($badBatch) { Fail 'finish-batch' $badBatch; break }
        if ($fatalStop) {
            Send-StepFail -Step 'finish' -Reason $fatalStop -Name $LineName -Out $ModelWork -Detail @{ results = $results; explain = $explains; gate = $gate.json }
            break
        }
        $gateFields = @{}
        if ($gate.json -and $gate.json.counts) { $gateFields.gate_complete = ($gate.json.complete -eq $true); $gateFields.gate_open = [int]$gate.json.counts.open }
        $done = @($results | Where-Object { $_.status -eq 'done' -or $_.status -eq 'partial' }).Count
        $failed = @($results | Where-Object { $_.status -ne 'done' -and $_.status -ne 'partial' }).Count
        $partial = @($results | Where-Object { $_.status -eq 'partial' }).Count
        # §3.7: finish-batch also records the Explain completion of a model whose explanations the
        # batch wrote. Those units are not Model results; their counts travel beside them.
        $line = @{ ok = $true; done = $done; failed = $failed; partial = $partial }
        if ($explainDone -gt 0) { $line.explain_done = $explainDone }
        if ($explainReady -gt 0) { $line.explain_ready = $explainReady }
        Reply ($line + $gateFields) @{ results = $results; explain = $explains; gate = $gate.json }
    }
}










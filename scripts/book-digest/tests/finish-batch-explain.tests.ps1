#Requires -Version 7.5
# Run: pwsh -NoProfile -File scripts\book-digest\tests\finish-batch-explain.tests.ps1
# §3.7 (#195): finish-batch records the Explain completion of a Model whose explanations the batch wrote,
# right after the Model's own checked completion, so the Explain stage starts no job for that model. A Model
# whose explanations are still open leaves its Explain unit ready for the Explain stage and records no fault
# against the Model. One scratch service and one prepared book; the live archive is not touched.
param([string]$Zt = '', [string]$Digest = $env:ZT_DIGEST)
$ErrorActionPreference = 'Stop'; $utf8 = [Text.UTF8Encoding]::new($false)
$scratch = [IO.Path]::GetFullPath((Join-Path ([IO.Path]::GetTempPath()) "finish-batch-explain-test-$PID"))
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\', '/')
if (-not $scratch.StartsWith($tempRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'scratch escaped temp directory' }
New-Item -ItemType Directory -Force $scratch | Out-Null
if ($Zt) { $env:PATH = "$(Split-Path -Parent $Zt);$env:PATH" }
if (-not $Digest) { $Digest = (Get-Command zt-digest -CommandType Application | Select-Object -First 1).Source }
$env:ZT_DIGEST = $Digest; $env:ZT_CONFIG_DIR = Join-Path $scratch 'config'; $env:ZT_GUI_PORT = '0'
. (Join-Path $PSScriptRoot '..\zt-calls.ps1')
function Assert($condition, $message) { if (-not $condition) { throw $message }; Write-Output "ok: $message" }
function Run-Digest([string[]]$Arguments) {
    $lines = @(& $Digest @Arguments 2>&1)
    if ($LASTEXITCODE) { throw "digest failed: $($lines -join ' ')" }
    return $lines[-1] | ConvertFrom-Json -AsHashtable
}
function Save-Json($path, $value) { [IO.File]::WriteAllText($path, (ConvertTo-Json -InputObject $value -Depth 30), $utf8) }
function State($work) { Get-Content -LiteralPath (Join-Path $work 'state.json') -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable }
function Write-ReviewVerdicts($work, $model) {
    foreach ($pending in (State $work).pending_reviews | Where-Object { $_.model -eq $model }) {
        $verdicts = @($pending.addresses | ForEach-Object { @{ address = $_; verdict = 'ok' } })
        Save-Json $pending.output $verdicts
    }
}
function Units([string]$layer) { @((Run-Digest @('ledger', 'status', '-Out', $out, '-Layer', $layer)).units) }

# Each formal model has a setting, notation, a chapter, a result and its Side derivation. The plan carries the
# architect's explain design of the chain (model-architect.md, §3.7).
function New-FormalModel([string]$model, [bool]$explained) {
    $slug = $model -replace '[\\/|]', '_'
    $work = Join-Path $out "models\m-$slug"
    $dir = Join-Path $work $slug
    $step = { param($s, [string[]]$more = @()) Run-Digest (@('model', '-Step', $s, '-Work', $work, '-Staging', $out) + $more) }
    $null = & $step 'brief' @('-Models', $model)
    $plan = [ordered]@{
        model = $model; level = 'formal'; claim_objects = @('choice-optimum'); card = '问题、机制、结论'
        symbols = @(@('$w$', '企业家财富', 'S'), @('$K$', '项目成本', 'S'), @('$L$', '清算价值', 'S'), @('$P$', '还款额', 'S')); terms = @(, @('清算', '卖资产、变卖资产'))
        parts = @(
            [ordered]@{ id = 'S'; line = 'main'; facet = '设定'; emphasis = 'core'; title = '设定：企业家、项目与清算价值'; spec = '参与者与时点'; src = @('sections/s01.md:2-3') },
            [ordered]@{ id = 'N'; line = 'side'; of = 'S'; facet = '符号表与读法'; title = '符号表与读法'; spec = '符号与用语'; src = @('sections/s01.md:2-3') },
            [ordered]@{ id = 'C1'; line = 'main'; facet = '第 1 章：融资条件'; title = '第 1 章：清算价值决定能否融资'; spec = '融资条件'; rests = @(, @('S', '用到模型前提')); src = @('sections/s01.md:4-5') },
            [ordered]@{ id = 'P'; line = 'side'; of = 'C1'; facet = '结果：融资条件'; emphasis = 'core'; title = '结果：清算价值够大才能融资'; spec = '融资条件'; source_kind = 'unnumbered'; logical_force = 'necessary'; justifications = @([ordered]@{ force = 'proof'; location = 'local'; ref = 'D' }); src = @('sections/s01.md:5-5') },
            [ordered]@{ id = 'D'; line = 'side'; of = 'P'; derive = $true; facet = '推导：还款上限'; title = '推导：还款不超过清算价值'; from = '(5.5)'; to = '$$P\le L$$'; steps = 2; rests = @(, @('S', '用到 $L$')); src = @('sections/s01.md:4-4') }
        )
        explain = @([ordered]@{
            chain = @('D'); route = '先求还款上限，再看清算价值够不够大。'
            parts = @([ordered]@{ id = 'D'; shows = '还款不超过清算价值'; notes = ''; meaning = '还款上限由清算价值决定。' })
        })
    }
    Save-Json (Join-Path $dir 'plan.json') $plan
    $null = & $step 'apply'
    $ids = (State $work).models[$model].ids
    $head = Invoke-Zt @(@{ tool = 'get_card'; arguments = @{ at = $model } })
    $derivation = "**起点**`n- 依赖 [[$($ids['S'])]] 的结果：清算价值为 `$L`$。`n`n**步骤**`n1. 还款不超过清算价值。`n`n**结果**`n`$`$P\le L`$`$"
    if ($explained) {
        $derivation = "**思路**`n还款不超过清算价值。全链只有一张分卡，直接写出上限。`n`n**起点**`n- 依赖 [[$($ids['S'])]] 的结果：清算价值为 `$L`$。`n`n**步骤**`n1. 还款不超过清算价值。`n`n**结果**`n`$`$P\le L`$`$`n`n**解读**`n结果说明还款上限由清算价值决定。检验：清算价值为 0 时企业借不到钱。"
    }
    Invoke-Zt @(
        @{ tool = 'edit_card'; arguments = @{ at = $model; body = ($head.body -replace '(?m)^问题：[^\r\n]*', '问题：企业能否融到所需的资金？').Replace('待写（核心参与者、作用域与求解判据）。', '企业家用清算所得担保贷款，投资者比较可回收金额与融资缺口。') } },
        @{ tool = 'edit_card'; arguments = @{ at = $ids['S']; body = "**起点**`n- 原始设定：一期项目。`n`n**设定**`n企业家有财富 `$w`$，项目需要 `$K`$，清算价值为 `$L`$。还款记为 `$P`$。`n`n**直觉**`n- 是什么：企业家用项目价值作抵押。`n- 为什么需要：抵押价值约束投资者可收回的金额。`n- 怎样进入模型：清算价值决定还款上限。" } },
        @{ tool = 'edit_card'; arguments = @{ at = $ids['N']; body = "**怎样读卡片上的记号**`n字母表示同一项目的货币金额。`n`n| 符号 | 含义 | 首次出现 |`n| --- | --- | --- |`n| `$w`$ | 企业家财富 | [[$($ids['S'])]] |`n| `$K`$ | 项目成本 | [[$($ids['S'])]] |`n| `$L`$ | 清算价值 | [[$($ids['S'])]] |`n| `$P`$ | 还款额 | [[$($ids['S'])]] |`n`n**统一用语**`n`n| 术语 | 不用 |`n| --- | --- |`n| 清算 | 卖资产、变卖资产 |" } },
        @{ tool = 'edit_card'; arguments = @{ at = $ids['C1']; body = "**直觉**`n投资者从项目清算所得收回贷款，因此企业可承诺的还款额决定能否覆盖融资缺口。`n`n**本章结果**`n- 参照 [[$($ids['P'])]]：融资条件。`n`n**承上启下**`n依赖 [[$($ids['S'])]]：确定投资者的回收金额。" } },
        @{ tool = 'edit_card'; arguments = @{ at = $ids['D']; body = $derivation } },
        @{ tool = 'edit_card'; arguments = @{ at = $ids['P']; body = "**陈述**`n- 出处与力度：未编号，力度：necessary。`n- 条件与作用域：项目用清算所得担保。`n清算价值必须覆盖企业的融资缺口。`n`n**为什么**`n违约时投资者只能从清算所得中收回贷款。`n`n**依据**`n- 局部证明：见 [[$($ids['D'])]]。`n`n来源：[[BatchExplain]] §1" } }
    ) | Out-Null
    $null = & $step 'report'
    $null = & $step 'derive'
    $null = & $step 'review'
    Write-ReviewVerdicts $work $model
    return @{ model = $model; explained = $explained }
}

try {
    zt config set archive_root (Join-Path $scratch 'archive') | Out-Null; zt up | Out-Null
    $out = Join-Path $scratch 'prepared'
    $source = Join-Path $scratch 'book.md'
    [IO.File]::WriteAllText($source, "# 第一章`n`n企业家有财富 `$w`$，项目需要 `$K`$。`n`n清算价值为 `$L`$。`n`n式 (5.5)：`$P\le L`$。`n`n于是得到 (5.10)。`n`n# 参考`n未选择。", $utf8)
    $options = Join-Path $scratch 'options.json'; Save-Json $options @{ terms = $false }
    $null = Run-Digest @('prepare', '-Source', $source, '-Out', $out, '-CitationKey', 'BatchExplain', '-BibTeX', '@book{BatchExplain,title={Batch explain}}', '-StartHeading', '第一章', '-EndHeading', '参考', '-MinUnitChars', '1', '-NoFigures', '-Variant', 'econ', '-RunOptions', $options, '-Apply')
    # One digest group writes its anchor and two formal Models: one whose explanations the batch will
    # write, and one whose Derivation part the batch leaves unexplained.
    $claim = (Run-Digest @('ledger', 'next', '-Out', $out, '-Layer', 'digest', '-Take', '1', '-Owner', 'digest-manager')).units[0]
    $started = Run-Digest @('group-start', '-Out', $out, '-Group', '1', '-Token', "$($claim.token)")
    $job = Get-Content -LiteralPath $started.job -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
    $draft = @{ schema_version = 1; unit = $claim.id; token = $claim.token; input_hash = $started.input_hash; disposition = 'cards'; calls = @(
        @{ tool = 'edit_card'; arguments = @{ at = 'BatchExplain/1'; title = '融资约束影响企业投资'; body = '融资约束改变企业的投资选择。企业减少设备投入，生产能力随之下降。'; base_fingerprint = $job.inputs.anchor.fingerprint } },
        @{ tool = 'create_successor'; arguments = @{ at = 'BatchExplain/1'; kind = 'side'; type = 'model'; level = 'formal'; title = '融资模型：清算价值决定还款上限'; body = "问题：企业能否融到 `$K-w`$？`n`n来源：第一章，(5.5)。" } },
        @{ tool = 'create_successor'; arguments = @{ at = 'BatchExplain/1'; kind = 'side'; type = 'model'; level = 'formal'; title = '还款模型：清算价值决定融资条件'; body = "问题：企业能否融到 `$K-w`$？`n`n来源：第一章，(5.10)。" } }
    ) }
    Save-Json $started.draft $draft
    $group = Run-Digest @('group-finish', '-Out', $out, '-Group', '1', '-Token', "$($claim.token)", '-Draft', $started.draft)
    $first = @($group.owned | Where-Object { $_ -match '\|a$' })[0]
    $second = @($group.owned | Where-Object { $_ -match '\|b$' })[0]
    Assert ($first -and $second -and $group.state -eq 'done') "the group completes and registers two Model candidates ($first, $second)"

    $null = New-FormalModel $first $true
    $null = New-FormalModel $second $false

    # Both Model units are finished by ONE finish-batch command. The explained model's Explain unit is
    # completed right after its Model completion; the unexplained one is left ready.
    $claimed = @((Run-Digest @('ledger', 'next', '-Out', $out, '-Layer', 'models', '-Take', '8', '-Owner', 'model-block')).units)
    Assert ($claimed.Count -eq 2) 'both Model units are claimed'
    $list = ($claimed | ForEach-Object { "$($_.id):$($_.token)" }) -join ','
    $line = Run-Digest @('finish-batch', '-Out', $out, '-Units', $list)
    Assert ($line.kind -eq 'finish_batch' -and $line.done -eq 2 -and $line.failed -eq 0) "both Model completions are recorded [$($line | ConvertTo-Json -Compress -Depth 6)]"
    $explains = @($line.explain)
    Assert ($explains.Count -eq 2 -and $line.explain_done -eq 1 -and $line.explain_ready -eq 1) "the batch records one Explain completion and leaves one ready [$($line | ConvertTo-Json -Compress -Depth 6)]"
    $modelRows = Units 'models'
    $explainRows = Units 'explain'
    $explainedKey = ($modelRows | Where-Object { $_.inputs.header -eq $first }).id
    $unexplainedKey = ($modelRows | Where-Object { $_.inputs.header -eq $second }).id
    $explainedUnit = 'explain/' + ($explainedKey -replace '^models/', '' -replace '@1$', '') + '@1'
    $unexplainedUnit = 'explain/' + ($unexplainedKey -replace '^models/', '' -replace '@1$', '') + '@1'
    $explainedDone = @($explains | Where-Object { $_.unit -eq $explainedUnit })[0]
    $unexplainedReady = @($explains | Where-Object { $_.unit -eq $unexplainedUnit })[0]
    Assert ($explainedDone -and $explainedDone.status -eq 'done' -and $explainedDone.token -gt 0) "the explained model's Explain unit is completed by the batch [$($explainedDone | ConvertTo-Json -Compress)]"
    Assert ($unexplainedReady -and $unexplainedReady.status -eq 'ready') "the unexplained model's Explain unit stays ready [$($unexplainedReady | ConvertTo-Json -Compress)]"
    $explainedRow = @($explainRows | Where-Object { $_.id -eq $explainedUnit })[0]
    $unexplainedRow = @($explainRows | Where-Object { $_.id -eq $unexplainedUnit })[0]
    Assert ($explainedRow -and $explainedRow.state -eq 'done' -and $explainedRow.result.kind -eq 'explain_completion' -and $explainedRow.result.explanation.status -eq 'explained') 'the ledger holds a typed, checked Explain completion for the explained model'
    Assert ($unexplainedRow -and $unexplainedRow.state -eq 'ready' -and -not $unexplainedRow.result) 'the unexplained Explain unit is left for the Explain stage, with no fault of its own'
    Assert (@($modelRows | Where-Object { $_.state -ne 'done' }).Count -eq 0) 'both Model units are done'
    $gate = @(& $Digest @('ledger', 'gate', '-Out', $out, '-Layer', 'explain') 2>&1)
    $gateJson = $gate[-1] | ConvertFrom-Json -AsHashtable
    Assert ($LASTEXITCODE -eq 3 -and $gateJson.counts.open -eq 1 -and @($gateJson.unresolved) -contains $unexplainedUnit) 'the Explain layer stays open on exactly the unexplained model'

    # A repeated batch is idempotent: the done Explain unit stays done, the open one stays ready.
    $again = Run-Digest @('finish-batch', '-Out', $out, '-Units', $list)
    Assert ($again.done -eq 2 -and $again.explain_done -eq 1 -and $again.explain_ready -eq 1) 'a repeated batch keeps the Explain outcomes'
    Assert (@((Units 'explain') | Where-Object { $_.id -eq $explainedUnit }).state -eq 'done' -and @((Units 'explain') | Where-Object { $_.id -eq $unexplainedUnit }).state -eq 'ready') 'the repeated batch never reopens or faults an Explain unit'
} finally {
    zt down 2>&1 | Out-Null
    Remove-Item -LiteralPath $scratch -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Output 'all passed'

#Requires -Version 7.5
<#
.SYNOPSIS
  Run every book-digest test in parallel: each *.tests.ps1 file and each workflow harness.

.DESCRIPTION
  The test files are independent. Each makes its own scratch archive under the temp folder, with its
  own ZT_CONFIG_DIR and ZT_GUI_PORT=0, so they can run at the same time. The runner starts up to
  -Throttle of them at once, writes each one's output to <Logs>\<name>.log, prints one line per
  test (exit code, seconds, ok count), and exits 1 when any test fails.

    pwsh -NoProfile -File scripts\book-digest\tests\run-all.ps1
    pwsh -NoProfile -File scripts\book-digest\tests\run-all.ps1 -Only bridge-compiler,digest-audit
    pwsh -NoProfile -File scripts\book-digest\tests\run-all.ps1 -Zt D:\zt-target\debug\zt.exe

  -Only takes test names (with or without .tests.ps1 / .mjs) as one comma-separated string or a list.
  -Zt is passed to each test file that declares a -Zt parameter (a zt build to test against).
  -Digest and -Check override ZT_DIGEST and ZT_CHECK in each child and set matching test parameters.
  -TimeoutSeconds bounds each test and defaults to 180 seconds.
  -Sequential runs one test at a time, as before.
#>
[CmdletBinding()]
param(
    [string[]]$Only = @(),
    [int]$Throttle = [Math]::Max(2, [Math]::Min(8, [Environment]::ProcessorCount)),
    [string]$Zt = '',
    [string]$Logs = '',
    [switch]$Sequential,
    [string]$Digest = $env:ZT_DIGEST,
    [string]$Check = $env:ZT_CHECK,
    [ValidateRange(1, 2147483)]
    [int]$TimeoutSeconds = 180
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = (Resolve-Path (Join-Path $here '..\..\..')).Path
if (-not $Logs) { $Logs = Join-Path ([IO.Path]::GetTempPath()) "zt-digest-tests-$PID" }
New-Item -ItemType Directory -Force -Path $Logs | Out-Null
$Logs = (Resolve-Path -LiteralPath $Logs).ProviderPath
$names = @($Only | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ } | ForEach-Object { $_ -replace '\.tests\.ps1$', '' -replace '\.mjs$', '' })

$items = @()
foreach ($f in Get-ChildItem -LiteralPath $here -Filter '*.tests.ps1' | Sort-Object Name) {
    $ast = [Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$null, [ref]$null)
    $parameters = $ast.ParamBlock.Parameters.Name.VariablePath.UserPath
    $items += [pscustomobject]@{ name = $f.Name; key = ($f.Name -replace '\.tests\.ps1$', ''); kind = 'ps1'; path = $f.FullName; parameters = $parameters }
}
foreach ($f in Get-ChildItem -LiteralPath $here -Filter '*harness.mjs' | Sort-Object Name) {
    $items += [pscustomobject]@{ name = $f.Name; key = ($f.Name -replace '\.mjs$', ''); kind = 'node'; path = $f.FullName }
}
if ($names.Count) {
    $unknown = @($names | Where-Object { $_ -notin $items.key })
    if ($unknown.Count) { throw "unknown tests: $($unknown -join ', ')" }
    $items = @($items | Where-Object { $_.key -in $names })
}

$run = {
    param($item, $repo, $logs, $zt, $digest, $check, $timeoutSeconds)
    $ErrorActionPreference = 'Stop'
    $log = Join-Path $logs "$($item.name).log"
    $program = if ($item.kind -eq 'ps1') { 'pwsh' } else { 'node' }
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.WorkingDirectory = $repo
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $utf8 = [Text.UTF8Encoding]::new($false)
    $start.StandardInputEncoding = $utf8
    $start.StandardOutputEncoding = $utf8
    $start.StandardErrorEncoding = $utf8
    # ProcessStartInfo inherits the environment. Set overrides on this child only.
    if ($digest) { $start.Environment['ZT_DIGEST'] = $digest }
    if ($check) { $start.Environment['ZT_CHECK'] = $check }
    if ($item.kind -eq 'ps1') {
        $start.ArgumentList.Add('-NoProfile')
        $start.ArgumentList.Add('-File')
    }
    $start.ArgumentList.Add($item.path)
    if ($item.kind -eq 'ps1') {
        $overrides = [ordered]@{ Zt = $zt; Digest = $digest; ZtDigest = $digest; Check = $check; Checker = $check; ZtCheck = $check }
        foreach ($parameter in $overrides.Keys) {
            if ($overrides[$parameter] -and $parameter -in $item.parameters) {
                $start.ArgumentList.Add("-$parameter")
                $start.ArgumentList.Add($overrides[$parameter])
            }
        }
    }

    $writer = [IO.StreamWriter]::new($log, $false, $utf8)
    $writer.AutoFlush = $true
    $proc = $null
    $sessionLauncher = $null
    $ok = 0
    $timedOut = $false
    $timeoutMs = $timeoutSeconds * 1000
    $sw = [Diagnostics.Stopwatch]::StartNew()
    try {
        $start.FileName = (Get-Command $program -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
        if (-not $IsWindows) {
            $sessionLauncher = Get-Command setsid -CommandType Application -ErrorAction Ignore | Select-Object -First 1
            $sessionArgs = @()
            if (-not $sessionLauncher) {
                $sessionLauncher = Get-Command perl -CommandType Application -ErrorAction Ignore | Select-Object -First 1
                $sessionArgs = @('-MPOSIX', '-e', 'my $sid = POSIX::setsid(); defined($sid) && $sid >= 0 or die "setsid: $!"; exec @ARGV or die "exec: $!";', '--')
            }
            if ($sessionLauncher) {
                # A separate process group remains addressable after the suite process exits.
                $sessionArgs += $start.FileName
                for ($i = 0; $i -lt $sessionArgs.Count; $i++) {
                    $start.ArgumentList.Insert($i, $sessionArgs[$i])
                }
                $start.FileName = $sessionLauncher.Source
            }
        }
        $proc = [Diagnostics.Process]::Start($start)
        $rootPid = $proc.Id
        if ($IsWindows) { $rootStartedAt = $proc.StartTime }
        $proc.StandardInput.Close()

        # Drain both pipes under the suite deadline, preserving lines even if a pipe never reaches EOF.
        $readers = @{ stdout = $proc.StandardOutput; stderr = $proc.StandardError }
        $reads = @{
            stdout = $readers.stdout.ReadLineAsync()
            stderr = $readers.stderr.ReadLineAsync()
        }
        while ($reads.Count -and $sw.ElapsedMilliseconds -lt $timeoutMs) {
            $remaining = [int][Math]::Max(0, $timeoutMs - $sw.ElapsedMilliseconds)
            if ([Threading.Tasks.Task]::WaitAny([Threading.Tasks.Task[]]@($reads.Values), $remaining) -eq -1) { break }
            foreach ($stream in @($reads.Keys)) {
                if (-not $reads[$stream].IsCompleted) { continue }
                $line = $reads[$stream].GetAwaiter().GetResult()
                if ($null -eq $line) {
                    $reads.Remove($stream)
                    continue
                }
                $writer.WriteLine($line)
                if ($line -match '^ok\b') { $ok++ }
                $reads[$stream] = $readers[$stream].ReadLineAsync()
            }
        }
        $remaining = [int][Math]::Max(0, $timeoutMs - $sw.ElapsedMilliseconds)
        $exited = $proc.WaitForExit($remaining)
        $timedOut = -not $exited -or $reads.Count -gt 0
        $code = if ($timedOut) { 124 } else { $proc.ExitCode }
    } catch {
        $code = 1
        $writer.WriteLine([string]$_)
    } finally {
        if ($proc) {
            try { if (-not $proc.HasExited) { $proc.Kill($true) } } catch {}
            if ($timedOut -and $IsWindows) {
                # The root can be gone while descendants still own its redirected pipes.
                try { & taskkill.exe /T /F /PID $rootPid 2>&1 | Out-Null } catch {}
                try {
                    foreach ($childInfo in Get-CimInstance Win32_Process -Filter "ParentProcessId = $rootPid" -OperationTimeoutSec 5) {
                        $child = $null
                        try {
                            $child = [Diagnostics.Process]::GetProcessById($childInfo.ProcessId)
                            $null = $child.Handle
                            $childStartedAt = $child.StartTime
                            # Check both the parent's lifetime and the identity of the process CIM found.
                            if ($childStartedAt -ge $rootStartedAt -and
                                [Math]::Abs(($childStartedAt - $childInfo.CreationDate).TotalMilliseconds) -lt 1) {
                                $child.Kill($true)
                            }
                        } catch {} finally {
                            if ($child) { $child.Dispose() }
                        }
                    }
                } catch {
                    $writer.WriteLine("Could not check for surviving children of $($item.name): $_")
                }
            } elseif ($timedOut -and $sessionLauncher) {
                try { & /bin/kill -KILL -- "-$rootPid" 2>&1 | Out-Null } catch {}
            }
            $proc.StandardOutput.Dispose()
            $proc.StandardError.Dispose()
            $proc.Dispose()
        }
        if ($timedOut) { $writer.WriteLine("[TIMEOUT] $($item.name) exceeded $timeoutSeconds seconds") }
        $writer.Dispose()
    }
    [pscustomobject]@{
        test = $item.name; exit = $code; seconds = [int]$sw.Elapsed.TotalSeconds
        ok = $ok; timedOut = $timedOut
        tail = $(if ($code) { (Get-Content -LiteralPath $log -Tail 3) -join ' | ' } else { '' })
    }
}

$wall = [Diagnostics.Stopwatch]::StartNew()
$results = if ($Sequential) {
    foreach ($item in $items) { & $run $item $repo $Logs $Zt $Digest $Check $TimeoutSeconds }
} else {
    $source = $run.ToString()
    $items | ForEach-Object -ThrottleLimit $Throttle -Parallel {
        $block = [scriptblock]::Create($using:source)
        & $block $_ $using:repo $using:Logs $using:Zt $using:Digest $using:Check $using:TimeoutSeconds
    }
}
$results = @($results | Sort-Object test)
foreach ($r in $results) {
    $status = if ($r.timedOut) { ' [TIMEOUT]' } else { '' }
    $tail = if ($r.tail) { "  $($r.tail)" } else { '' }
    '{0,-42} exit={1} {2,4}s ok={3}{4}{5}' -f $r.test, $r.exit, $r.seconds, $r.ok, $status, $tail
}
$failed = @($results | Where-Object { $_.exit -ne 0 })
"{0} tests, {1} failed, {2} s wall clock. Logs: {3}" -f $results.Count, $failed.Count, [int]$wall.Elapsed.TotalSeconds, $Logs
exit $(if ($failed.Count) { 1 } else { 0 })

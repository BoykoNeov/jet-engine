<#
.SYNOPSIS
  The web sandbox's browser checks -- one program in the gate (rust\test-all.ps1 runs it beside the
  cargo test programs, below-normal like them). docs/plans/sandbox-plan.md § 6.

.DESCRIPTION
  Two parts, two programs of the gate, so a page not rebuilt yet cannot hide a real failure:
  -Part current   (sandbox-page-current) Rebuild the browser build and splice a FRESH page into
     target\test-all\sandbox\fresh.html; it must equal the committed docs\sandbox\turbojet-sandbox.html
     byte for byte -- a model or template change without `build.ps1` (and a commit) fails here, the
     way tests\visuals.rs regenerates data.json.
  -Part browser   (sandbox-browser) The page the current code builds (tested.html), never the committed one:
     check.mjs, its build against the native model on the check grid, under measured bars; then
     browser.mjs, the page in a headless Chrome -- loader, Worker, panels, linked knobs.
  No -Part: both.

  Needs Node (>= 22: global WebSocket) and Chrome. Prints ONE cargo-style "test result:" line, which
  test-all.ps1 counts; the two scripts' own result lines are relabelled so they are not counted twice.

.EXAMPLE
  powershell -File rust\sandbox-wasm\check.ps1
  powershell -File rust\sandbox-wasm\check.ps1 -Part current
#>
param([ValidateSet('both', 'current', 'browser')][string]$Part = 'both')
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$rust = Split-Path $here -Parent
$repo = Split-Path $rust -Parent
$work = Join-Path $rust 'target\test-all\sandbox'
New-Item -ItemType Directory -Force $work | Out-Null
$page = Join-Path $repo 'docs\sandbox\turbojet-sandbox.html'
$passed = 0; $failed = 0

function Invoke-Low([string]$dir, [string]$cmdline) {
    Push-Location $dir
    try { cmd /v:on /c "start /belownormal /b /wait $cmdline & exit !errorlevel!" }
    finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "failed (exit $LASTEXITCODE): $cmdline" }
}

function Report([string]$name, [bool]$ok, [string]$detail = '') {
    if ($ok) { $script:passed++; Write-Host "test $name ... ok" }
    else { $script:failed++; Write-Host "test $name ... FAILED"; if ($detail) { Write-Host "  $detail" } }
}

function Run-Node([string]$name, [string[]]$argv) {
    $out = & node @argv
    $code = $LASTEXITCODE
    $p = 0; $f = 0
    foreach ($line in $out) {
        if ($line -match '^test result: \w+\. (\d+) passed; (\d+) failed') {
            $p = [int]$Matches[1]; $f = [int]$Matches[2]
            Write-Host "  [$name] $($line -replace '^test result:', 'result:')"
        } else { Write-Host $line }
    }
    if ($code -ne 0 -and $f -eq 0) { $f = 1; Write-Host "  [$name] exited $code" }
    $script:passed += $p; $script:failed += $f
}

try {
    # The page the current code builds -- through build.ps1 itself, so the check builds with exactly the
    # flags the shipped page was built with. One file per part: the gate runs the two side by side.
    $fresh = Join-Path $work $(if ($Part -eq 'browser') { 'tested.html' } else { 'fresh.html' })
    & (Join-Path $here 'build.ps1') -Out $fresh
} catch {
    Report 'sandbox_page_built' $false $_.Exception.Message
    Write-Host "test result: FAILED. $passed passed; $failed failed; 0 ignored"
    exit 1
}

if ($Part -ne 'browser') { try {
    # .NET's hash, not Get-FileHash: a Windows PowerShell started from a PowerShell 7 session inherits its module path
    # and then cannot load the cmdlet (met 2026-12-03, the gate launched from the agent's shell).
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $hash = { param($f) [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($f))) }
    $same = (& $hash $fresh) -eq (& $hash $page)
    Report 'the_committed_page_is_current' $same 'docs\sandbox\turbojet-sandbox.html is stale: run rust\sandbox-wasm\build.ps1 and commit the page'
} catch {
    Report 'sandbox_page_compared' $false $_.Exception.Message
} }

if ($Part -ne 'current') { try {
    $native = Join-Path $work 'native.txt'
    Invoke-Low $rust "cargo run --profile gate -q --manifest-path Cargo.toml -- sandbox-native > `"$native`""
    Run-Node 'check.mjs' @((Join-Path $here 'check.mjs'), $fresh, $native)
    Run-Node 'browser.mjs' @((Join-Path $here 'browser.mjs'), $fresh, $native)
} catch {
    Report 'sandbox_check_ran' $false $_.Exception.Message
} }

Write-Host "test result: $(if ($failed) { 'FAILED' } else { 'ok' }). $passed passed; $failed failed; 0 ignored"
if ($failed) { exit 1 }
exit 0

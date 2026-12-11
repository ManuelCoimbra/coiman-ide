# The soak test (crates/coiman-ide/src/app/soak.rs) for -Minutes, with a config folder of its
# own, while this script writes the process's memory, handles and threads to a CSV every 30 s.
# At the end it says whether memory kept growing after the first quarter of the run.
#
#   scripts\soak.ps1 -Minutes 120
param([double]$Minutes = 10, [string]$Out = "$env:TEMP\coiman-soak")
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force $Out | Out-Null
$config = Join-Path $Out 'soak-profile'
Remove-Item -Recurse -Force $config -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $config | Out-Null

# Built first, so the clock and the memory are the test's, not the compiler's.
Push-Location $root
cargo test -p coiman-ide --lib --no-run -q
if ($LASTEXITCODE) { throw 'build failed' }
$exe = (cargo test -p coiman-ide --lib --no-run --message-format=json -q |
    ConvertFrom-Json | Where-Object { $_.executable -and $_.target.name -eq 'coiman_ide' } |
    Select-Object -Last 1).executable
Pop-Location

$psi = New-Object Diagnostics.ProcessStartInfo $exe, 'app::soak::soak --ignored --nocapture --exact'
$psi.UseShellExecute = $false
$psi.RedirectStandardOutput = $true
$psi.WorkingDirectory = $root
$psi.EnvironmentVariables['APPDATA'] = $config
$psi.EnvironmentVariables['LOCALAPPDATA'] = "$config\Local"
$psi.EnvironmentVariables['XDG_CONFIG_HOME'] = $config
$psi.EnvironmentVariables['SOAK_MINUTES'] = "$Minutes"
$proc = [Diagnostics.Process]::Start($psi)
$log = Join-Path $Out 'soak.log'
$read = $proc.StandardOutput.ReadToEndAsync()

$csv = Join-Path $Out 'memory.csv'
'minutes,private_mb,working_set_mb,handles,threads' | Set-Content -Encoding ascii $csv
$started = Get-Date
while (-not $proc.HasExited) {
    $proc.Refresh()
    # Dots for decimals whatever the system's language, so the columns stay columns.
    $line = [string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0:F1},{1:F1},{2:F1},{3},{4}',
        ((Get-Date) - $started).TotalMinutes, ($proc.PrivateMemorySize64 / 1MB), ($proc.WorkingSet64 / 1MB),
        $proc.HandleCount, $proc.Threads.Count)
    Add-Content -Encoding ascii $csv $line
    Start-Sleep -Seconds 30
}
$read.Result | Set-Content -Encoding utf8 $log
Get-Content $log | Select-String '^soak|test result|panicked'

$rows = Import-Csv $csv | ForEach-Object { [pscustomobject]@{ m = [double]::Parse($_.minutes, [Globalization.CultureInfo]::InvariantCulture); mb = [double]::Parse($_.private_mb, [Globalization.CultureInfo]::InvariantCulture); h = [int]$_.handles } }
if ($rows.Count -ge 8) {
    $settled = $rows | Where-Object { $_.m -ge $rows[-1].m / 4 }
    $first = $settled[0]; $last = $rows[-1]
    $perHour = ($last.mb - $first.mb) / [math]::Max(($last.m - $first.m) / 60, 0.01)
    [string]::Format([Globalization.CultureInfo]::InvariantCulture,
        'Memory after the first quarter: {0:F0} MB, at the end {1:F0} MB ({2:+0;-0} MB an hour). Handles {3} then {4}.',
        $first.mb, $last.mb, $perHour, $first.h, $last.h)
}
"CSV: $csv"
exit $proc.ExitCode

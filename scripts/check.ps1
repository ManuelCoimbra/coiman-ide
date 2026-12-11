# Runs the same checks CI should: the no-network rule, formatting, lints
# (warnings are errors) and tests.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

# Privacy baseline (see PRIVACY.md): no networking crates in the dependency tree.
$forbidden = 'reqwest', 'hyper', 'ureq', 'curl', 'isahc', 'attohttpc', 'surf', 'h2', 'rustls',
    'native-tls', 'openssl', 'tokio', 'async-std', 'tungstenite', 'websocket'
$deps = cargo tree --workspace -e normal --prefix none | ForEach-Object { ($_ -split ' ')[0] } | Sort-Object -Unique
$network = $deps | Where-Object { $forbidden -contains $_ }
if ($network) { throw "Networking crates in the dependency tree (see PRIVACY.md): $($network -join ', ')" }

# Every text the interface shows goes through t! and is in every catalog (crates/coiman-core/locales).
$env:PYTHONIOENCODING = 'utf-8'
# The first Python that runs: on Windows, python may be the Microsoft Store's stand-in.
$python = 'py', 'python3', 'python' | Where-Object {
    (Get-Command $_ -ErrorAction SilentlyContinue) -and ((& $_ --version 2>$null) -match '^Python 3')
} | Select-Object -First 1
if (-not $python) { throw 'Python 3 is needed for scripts/i18n.py.' }
& $python scripts/i18n.py check
if ($LASTEXITCODE -ne 0) { throw 'Interface text shown without t! or not translated: see the lines above.' }

cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { throw 'Formatting differs: run `cargo fmt --all`.' }
cargo lint
if ($LASTEXITCODE -ne 0) { throw 'Clippy found problems.' }
cargo test --workspace --no-fail-fast
if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
Write-Host 'All checks passed.'

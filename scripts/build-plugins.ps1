# Builds the built-in plugins, the example plugin and the test fixture: each is compiled
# for wasm32-unknown-unknown and turned into a component (plugin.wasm next
# to its plugin.toml) with coiman-plugin.
# Needs the wasm32 target: rustup target add wasm32-unknown-unknown
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
cargo build -q -p coiman-plugin
if ($LASTEXITCODE -ne 0) { throw 'coiman-plugin failed to build' }
$tool = Join-Path $root 'target\debug\coiman-plugin.exe'
# One shared build folder, so guests don't each keep their own copy of wit-bindgen.
$env:CARGO_TARGET_DIR = Join-Path $root 'target\plugins'
$dirs = 'plugins\built-in\comment-highlights', 'plugins\built-in\trailing-spaces', 'plugins\built-in\color-preview',
    'plugins\built-in\scs-sii', 'plugins\extensions\terminal-commands', 'plugins\extensions\class-diagram',
    'plugins\extensions\architecture', 'plugins\extensions\code-health', 'plugins\extensions\git-tools', 'plugins\extensions\git-graph',
    'plugins\extensions\http-client', 'plugins\extensions\openapi', 'plugins\extensions\web-extras',
    'plugins\extensions\docker', 'plugins\extensions\github-actions', 'plugins\extensions\remote',
    'plugins\extensions\remote-debug', 'plugins\extensions\sql', 'plugins\extensions\redis',
    'plugins\extensions\mongodb', 'plugins\extensions\serial-monitor', 'plugins\extensions\binary-size', 'plugins\extensions\android',
    'plugins\extensions\shaders', 'plugins\extensions\agents', 'plugins\extensions\docs', 'plugins\extensions\snapshots', 'plugins\extensions\metadata', 'plugins\extensions\benchmarks', 'plugins\extensions\pycalls', 'plugins\extensions\data-viewers', 'plugins\extensions\review', 'plugins\extensions\infra',
    'plugins\extensions\apidocs', 'plugins\extensions\buildinfo', 'plugins\extensions\status', 'plugins\extensions\testing-extras', 'plugins\extensions\convert', 'plugins\extensions\scripts',
    'plugins\examples\word-count', 'plugins\examples\tool-runner',
    'crates\coiman-core\tests\fixtures\test-plugin'
foreach ($dir in $dirs) {
    Push-Location (Join-Path $root $dir)
    try {
        cargo build -q --release --target wasm32-unknown-unknown
        if ($LASTEXITCODE -ne 0) { throw "$dir failed to build" }
        $name = (Get-Content Cargo.toml | Select-String '^name = "(.*)"').Matches[0].Groups[1].Value -replace '-', '_'
        & $tool componentize "$env:CARGO_TARGET_DIR\wasm32-unknown-unknown\release\$name.wasm" plugin.wasm
        if ($LASTEXITCODE -ne 0) { throw "$dir failed to componentize" }
    } finally {
        Pop-Location
    }
}

# Frees the disk space rebuilds leave behind. Cargo never deletes old builds: each change to
# this workspace's crates leaves another full copy of them in target/, so the folder grows
# by gigabytes a day of work. This removes the copies of our own crates and the incremental
# caches; dependencies stay built, so the next build only recompiles our crates.
#
#   powershell -File scripts/tidy.ps1           old debug copies of our crates, incremental caches
#   powershell -File scripts/tidy.ps1 -Release  the release copies of our crates too (the next
#                                               release build recompiles and links them again)
#   powershell -File scripts/tidy.ps1 -All      everything (cargo clean): the next build is a full one
#
# The release build is left alone by default: rebuilding it is the heaviest build there is.
# The release program (target/release/coiman-ide.exe) is always kept, so shortcuts to it work.
param([switch]$All, [switch]$Release)
# Cargo writes its progress to stderr, which Windows PowerShell 5.1 takes for an error under 'Stop':
# each step checks its exit code instead.
$ErrorActionPreference = 'Continue'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Size-Of([string]$Path) {
    if (-not (Test-Path $Path)) { return 0 }
    (Get-ChildItem $Path -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
}

$before = Size-Of 'target'
$exe = 'target/release/coiman-ide.exe'
$kept = $null
if (Test-Path $exe) {
    # A second name for the same file, beside target/: it takes no space, so it works on a full disk.
    # Without it nothing is cleaned.
    $kept = Join-Path (Get-Location) "coiman-ide-kept-$PID.exe"
    New-Item -ItemType HardLink -Path $kept -Value (Resolve-Path $exe).Path -ErrorAction Stop | Out-Null
}
try {
    if ($All) {
        cargo clean
        if ($LASTEXITCODE -ne 0) { throw 'cargo clean failed' }
    } else {
        foreach ($release in @($false, $true)) {
            if ($release -and -not $Release) { continue }
            $cargoArgs = @('clean', '-p', 'coiman-core', '-p', 'coiman-ide', '-p', 'coiman-plugin')
            if ($release) { $cargoArgs += '--release' }
            cargo @cargoArgs
            if ($LASTEXITCODE -ne 0) { throw "cargo $($cargoArgs -join ' ') failed" }
        }
        # Android builds (scripts/android-apk.ps1): our crates only, by name. Note that
        # 'cargo clean --target <triple>' without -p empties the whole target folder.
        if (Test-Path 'target/aarch64-linux-android') {
            foreach ($profile in 'dev', 'release') {
                cargo clean -p coiman-core -p coiman-ide -p coiman-android --target aarch64-linux-android --profile $profile
                if ($LASTEXITCODE -ne 0) { throw 'cargo clean for Android failed' }
            }
        }
        foreach ($dir in 'target/aarch64-linux-android/debug/incremental', 'target/aarch64-linux-android/release/incremental', 'target/debug/incremental', 'target/release/incremental', 'target/debug/examples', 'target/flycheck0') {
            if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
        }
    }
} finally {
    if ($kept) {
        if (Test-Path $exe) {
            Remove-Item $kept -Force
        } else {
            New-Item -ItemType Directory -Force (Split-Path $exe) | Out-Null
            Move-Item $kept $exe
        }
    }
}
$after = Size-Of 'target'
'target/ was {0:N1} GB, now {1:N1} GB: {2:N1} GB freed.' -f ($before / 1GB), ($after / 1GB), (($before - $after) / 1GB)

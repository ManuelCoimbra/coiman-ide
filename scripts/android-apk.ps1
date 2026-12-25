<#
Builds Coiman IDE's Android APK (step 1 of docs/ANDROID-APP.md): libcoiman_android.so for
arm64, packed with the manifest and the icon, aligned and signed with a debug key.

Needs the Android SDK pieces in $env:ANDROID_HOME (default %LOCALAPPDATA%\Android\Sdk): an NDK
under ndk\, build-tools, a platform and platform-tools. The debug key is made on first use in
%USERPROFILE%\.android\debug.keystore and never goes into the repository.

  scripts\android-apk.ps1            build target\android\coiman-ide.apk
  scripts\android-apk.ps1 -Install   and install it on the phone plugged in (adb)
#>
param([switch]$Install, [switch]$Release)
# Native tools write progress to stderr, which Windows PowerShell 5.1 would take for an error
# under 'Stop': each step checks its exit code instead.
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
function Get-Newest($dir) { Get-ChildItem $dir -Directory | Sort-Object { [version]($_.Name -replace '[^0-9.].*$', '') } | Select-Object -Last 1 }
$ndk = Get-Newest (Join-Path $sdk 'ndk')
$tools = Get-Newest (Join-Path $sdk 'build-tools')
$platform = Get-ChildItem (Join-Path $sdk 'platforms') -Directory | Sort-Object Name | Select-Object -Last 1
$adb = Join-Path $sdk 'platform-tools\adb.exe'
if (-not $ndk -or -not $tools -or -not $platform) { throw "Android SDK pieces missing in $sdk (ndk, build-tools, platforms)" }

# The Rust library, linked by the NDK's clang for Android 8.0 (API 26) and later.
$llvm = Join-Path $ndk.FullName 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = Join-Path $llvm 'aarch64-linux-android26-clang.cmd'
$env:CC_aarch64_linux_android = Join-Path $llvm 'aarch64-linux-android26-clang.cmd'
$env:CXX_aarch64_linux_android = Join-Path $llvm 'aarch64-linux-android26-clang++.cmd'
$env:AR_aarch64_linux_android = Join-Path $llvm 'llvm-ar.exe'
$cargoProfile = if ($Release) { 'release' } else { 'dev' }
cargo build -p coiman-android --target aarch64-linux-android --profile $cargoProfile
if ($LASTEXITCODE) { throw 'cargo build failed' }
$outDir = if ($Release) { 'release' } else { 'debug' }
$so = Join-Path $root "target\aarch64-linux-android\$outDir\libcoiman_android.so"

# The APK's pieces in target\android\.
$work = Join-Path $root 'target\android'
Remove-Item -Recurse -Force (Join-Path $work 'apk'), (Join-Path $work 'res'), (Join-Path $work 'res-compiled') -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $work 'apk\lib\arm64-v8a'), (Join-Path $work 'res-compiled') | Out-Null
$packed = Join-Path $work 'apk\lib\arm64-v8a\libcoiman_android.so'
if ($Release) {
    # Without what only a debugger reads: more than half of it. The whole one stays in target\.
    & (Join-Path $llvm 'llvm-strip.exe') --strip-unneeded -o $packed $so
    if ($LASTEXITCODE) { throw 'llvm-strip failed' }
} else {
    Copy-Item $so $packed
}
Copy-Item -Recurse (Join-Path $root 'android\res') (Join-Path $work 'res')
$version = (Select-String -Path (Join-Path $root 'crates\coiman-android\Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$parts = $version.Split('.') | ForEach-Object { [int]$_ }
$code = $parts[0] * 10000 + $parts[1] * 100 + $parts[2]
$manifest = (Get-Content -Raw (Join-Path $root 'android\AndroidManifest.xml')) -replace '@VERSION_CODE@', $code -replace '@VERSION@', $version
[IO.File]::WriteAllText((Join-Path $work 'AndroidManifest.xml'), $manifest)

$aapt2 = Join-Path $tools.FullName 'aapt2.exe'
& $aapt2 compile --dir (Join-Path $work 'res') -o (Join-Path $work 'res-compiled')
if ($LASTEXITCODE) { throw 'aapt2 compile failed' }
$flats = Get-ChildItem (Join-Path $work 'res-compiled') -Filter *.flat | ForEach-Object { $_.FullName }
$base = Join-Path $work 'base.apk'
# The terminal's Linux system (made by the Android bootstrap workflow), when it is in
# target\android\assets\bootstrap-aarch64.zip: the app unpacks it on its first start.
$assets = Join-Path $work 'assets'
$bootstrap = Join-Path $assets 'bootstrap-aarch64.zip'
if (Test-Path $bootstrap) {
    # Coiman's packages, not Termux's: those name Termux's folder and don't run here.
    & py (Join-Path $PSScriptRoot 'android_repo.py') zip $bootstrap
    if ($LASTEXITCODE) { throw 'the bootstrap could not be pointed at Coiman''s packages' }
}
# Coiman's licence, and those of the English dictionary and the emoji font built in: they ask to go with every copy.
$licenses = Join-Path $assets 'licenses'
New-Item -ItemType Directory -Force $licenses | Out-Null
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $licenses 'coiman-ide.txt')
Copy-Item (Join-Path $root 'crates\coiman-core\assets\dictionaries\en_US-LICENSE.txt') (Join-Path $licenses 'en_US-dictionary.txt')
Copy-Item (Join-Path $root 'assets\fonts\FlagsRevamp-OFL.txt') (Join-Path $licenses 'FlagsRevamp-font.txt')
$android = Join-Path $platform.FullName 'android.jar'
$java = Join-Path $work 'java'
Remove-Item -Recurse -Force $java -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $java 'classes') | Out-Null
& $aapt2 link -o $base -I $android --manifest (Join-Path $work 'AndroidManifest.xml') --java (Join-Path $java 'made') -A $assets $flats
if ($LASTEXITCODE) { throw 'aapt2 link failed' }

# What only Java can be to Android (android\java): a service, the keyboard's other end.
$sources = Get-ChildItem -Recurse -Filter *.java (Join-Path $root 'android\java'), (Join-Path $java 'made') | ForEach-Object { $_.FullName }
javac -encoding UTF-8 --release 11 -Xlint:-options -classpath $android -d (Join-Path $java 'classes') $sources
if ($LASTEXITCODE) { throw 'javac failed' }
$classes = Get-ChildItem -Recurse -Filter *.class (Join-Path $java 'classes') | ForEach-Object { $_.FullName }
& (Join-Path $tools.FullName 'd8.bat') --release --min-api 26 --lib $android --output (Join-Path $work 'apk') $classes
if ($LASTEXITCODE) { throw 'd8 failed' }

# The library goes in as it is, uncompressed, then the whole is aligned and signed.
Push-Location (Join-Path $work 'apk')
try { jar uf0 $base 'classes.dex' 'lib/arm64-v8a/libcoiman_android.so' } finally { Pop-Location }
if ($LASTEXITCODE) { throw 'adding the library failed' }
$aligned = Join-Path $work 'aligned.apk'
& (Join-Path $tools.FullName 'zipalign.exe') -f -P 16 4 $base $aligned
if ($LASTEXITCODE) { throw 'zipalign failed' }
$key = Join-Path $env:USERPROFILE '.android\debug.keystore'
if (-not (Test-Path $key)) {
    New-Item -ItemType Directory -Force (Split-Path $key) | Out-Null
    keytool -genkeypair -keystore $key -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
}
$apk = Join-Path $work 'coiman-ide.apk'
& (Join-Path $tools.FullName 'apksigner.bat') sign --ks $key --ks-pass pass:android --key-pass pass:android --out $apk $aligned
if ($LASTEXITCODE) { throw 'apksigner failed' }
Write-Output "APK: $apk ($([math]::Round((Get-Item $apk).Length / 1MB, 1)) MB)"

if ($Install) {
    & $adb install -r $apk
    if ($LASTEXITCODE) { throw 'adb install failed' }
    & $adb shell am start -n 'io.github.manuelcoimbra.coimanide/android.app.NativeActivity'
}

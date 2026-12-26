# Run the offline checks without writing to the cached emulator or the SDK.
[CmdletBinding()]
param(
    [switch] $Arm64,
    [switch] $Full,
    [switch] $Lint,
    [switch] $Visual,
    [switch] $Chrome,
    [string] $Before
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Manifest = Join-Path $Root "Cargo.toml"
if (-not (Test-Path -LiteralPath (Join-Path $Root "build/sdk/build/ladybird/AK/Rust/Cargo.toml"))) {
    throw "Prepare the pinned SDK with python apps/violethue/tools/prepare.py before running these tests."
}

function Invoke-VioletHueCheck([string] $Exe) {
    # Preserve a lone script path as one argument, even on a drive with spaces.
    & $Exe @args
    if ($LASTEXITCODE -ne 0) { throw "$Exe failed ($LASTEXITCODE) during the VioletHue checks" }
}

Invoke-VioletHueCheck python -m unittest discover -s (Join-Path $Root "tests") -v
Invoke-VioletHueCheck cargo test --manifest-path $Manifest --locked --workspace
if ($Full) {
    Invoke-VioletHueCheck cargo test --manifest-path $Manifest --locked --features full
    if ($Lint) {
        Invoke-VioletHueCheck cargo clippy --manifest-path $Manifest --locked --features full --all-targets --no-deps "--" -D warnings
    }
}
if ($Lint) {
    Invoke-VioletHueCheck cargo fmt --manifest-path $Manifest -p violethue -p engine --check
    Invoke-VioletHueCheck rustfmt --edition 2024 --check (Join-Path $Root "host-sdk/lib.rs")
    foreach ($Module in "cascade", "placement", "responsive", "generated") {
        Invoke-VioletHueCheck rustfmt --edition 2024 --check (Join-Path $Root "engine/$Module.rs")
    }
    Invoke-VioletHueCheck cargo clippy --manifest-path $Manifest --locked --all-targets --no-deps "--" -D warnings
    $Scripts = @((Join-Path $Root "tools"), (Join-Path $Root "tests"))
    Invoke-VioletHueCheck ruff check --no-cache @Scripts
    Invoke-VioletHueCheck ruff format --no-cache --check @Scripts
}
if ($Arm64) {
    $Config = Join-Path $Root ".cargo/config.toml"
    Invoke-VioletHueCheck cargo check --release --locked --target aarch64-unknown-linux-musl --config $Config --manifest-path $Manifest --target-dir (Join-Path $Root "build/check-arm")
}
if ($Visual -or $Chrome -or $Before) {
    Invoke-VioletHueCheck cargo build --manifest-path $Manifest --locked --example render
    $Options = @((Join-Path $Root "tools/visual.py"))
    if ($Chrome) { $Options += "--chrome" }
    if ($Before) { $Options += @("--before", $Before) }
    Invoke-VioletHueCheck python @Options
}
Write-Host "All requested VioletHue checks passed."

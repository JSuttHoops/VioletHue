# Windows, Rust 1.98, Git, Python and Docker Desktop in Linux container mode.
[CmdletBinding()]
param(
    [ValidateSet("All","Engine","Client","Package","Sources")]
    [string] $Step = "All",
    [ValidateRange(1,32)][int] $Jobs = 6
)
$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Port = Join-Path $Root "build/port"
$Image = "violethue-builder:arm64"
$Volume = "violethue-engine-8702717"
function Invoke-VioletHueDocker {
    & docker @args
    if ($LASTEXITCODE) { throw "VioletHue Docker step failed" }
}
function Invoke-LadybirdScript([string] $Name) {
    $Network = if ($Name -in "engine","loader") {"default"} else {"none"}
    $Access = if ($Name -eq "package") {":ro"} else {""}
    $Script = @("bash","/app/tools/full/$Name.sh")
    if ($Name -eq "sources") {
        $Access = ":ro"
        $Script = @("python3","/app/tools/full/sources.py")
    }
    $Options = @(
        "run", "--rm", "--platform", "linux/arm64", "--network=$Network",
        "-v", "$($Volume):/workspace$Access",
        "-v", "$($Root):/app:ro",
        "-v", "$($Root)/build/sdk:/violetos:ro",
        "-v", "$($Root)/build:/result",
        "-e", "JOBS=$Jobs", "-e", "CMAKE_BUILD_PARALLEL_LEVEL=$Jobs",
        "-e", "VCPKG_MAX_CONCURRENCY=$Jobs", "-e", "VCPKG_DISABLE_METRICS=1",
        "-e", "VIOLETOS_DIR=/violetos", "-e", "CARGO_HOME=/workspace/build/cargo",
        "-e", "PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        "-e", "CCACHE_DIR=/workspace/build/ccache",
        "-e", "VCPKG_DEFAULT_BINARY_CACHE=/workspace/build/vcpkg-cache",
        $Image
    ) + $Script
    Invoke-VioletHueDocker @Options
}
if ($Step -in "All","Engine") {
    python (Join-Path $PSScriptRoot "prepare.py") --media --full
    if ($LASTEXITCODE) { throw "SDK or port preparation failed" }
    Invoke-VioletHueDocker build --platform linux/arm64 -t $Image "$Port/docker"
    Invoke-VioletHueDocker volume create $Volume
    Invoke-LadybirdScript loader
    Invoke-LadybirdScript engine
    Invoke-LadybirdScript bridge
}
if ($Step -in "All","Client") {
    Invoke-LadybirdScript link
    $OldFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $OldLinker = $env:CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER
    try {
        # Cargo's encoded form preserves spaces in the workspace path.
        $env:CARGO_ENCODED_RUSTFLAGS = @(
            "-Ctarget-feature=-crt-static,-outline-atomics", "-Ctarget-cpu=cortex-a53",
            "-Clink-self-contained=no", "-Crelocation-model=pic",
            "--remap-path-prefix=$Root=violethue", "--remap-path-prefix=$env:USERPROFILE=builder"
        ) -join [char]31
        $env:CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER = "rust-lld"
        cargo build --release --locked --target aarch64-unknown-linux-musl --manifest-path "$Root/Cargo.toml" --config "$Root/.cargo/config.toml" --target-dir "$Root/build/full-target" --features full --bin violethue --example libjs
        if ($LASTEXITCODE) { throw "VioletHue ARM64 compilation failed" }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $OldFlags
        $env:CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER = $OldLinker
    }
}
if ($Step -in "All","Package") {
    Invoke-LadybirdScript package
}
if ($Step -in "All","Sources") {
    Invoke-LadybirdScript sources
}

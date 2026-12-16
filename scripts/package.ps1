[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)]
    [ValidateSet("native", "web", "check")]
    [string]$Kind,
    [string]$Target,
    [string]$BinaryPath,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$repository = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$dist = Join-Path $repository "dist"

function Invoke-Checked {
    param([scriptblock]$Command)
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "Command failed with exit code $LASTEXITCODE" }
}

function Assert-PackagePath {
    param([string]$Path)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if ($item -and ($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
        throw "Package path is a link: $Path"
    }
}

function New-PackageArchive {
    param([string]$Stage, [string]$Archive)
    $options = @()
    if ($Kind -eq "check") { $options += "--check" }
    Invoke-Checked { cargo run --locked -p package-assets -- $Stage @options }
    Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Archive -CompressionLevel Optimal
}

Push-Location $repository
try {
    Assert-PackagePath $dist
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
    $temp = Join-Path $dist (".package-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $temp | Out-Null
    if ($Kind -eq "check") {
        $stage = Join-Path $temp "check"
        New-Item -ItemType Directory -Path $stage | Out-Null
        Copy-Item -LiteralPath web/index.html -Destination $stage
        foreach ($file in @("outpost.exe", "outpost.js", "outpost_bg.wasm")) {
            Set-Content -LiteralPath (Join-Path $stage $file) -Value "test"
        }
        $zip = Join-Path $temp "check.zip"
        New-PackageArchive $stage $zip
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $entries = $archive.Entries.FullName.Replace('\', '/')
            foreach ($file in @("outpost.exe", "index.html", "outpost.js", "outpost_bg.wasm", "assets/art/menu.webp",
                    "assets/art/hive/brood-walk.webp", "assets/audio/menu-music.ogg", "assets/outpost.ico", "README.md")) {
                if ($file -notin $entries) { throw "Missing from package: $file" }
            }
            if ($entries -match '\.(png|jpe?g)$|^scenery/|/brood-atlas\.webp$') {
                throw "Source artwork found in package"
            }
        } finally {
            $archive.Dispose()
        }
        Write-Host "Package archive layout verified"
        return
    }

    $cargoTargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
    if ($Kind -eq "web") {
        $Target = "wasm32-unknown-unknown"
        $buildProfile = "wasm-release"
        $channel = "html"
        $expected = (Get-Content -LiteralPath "${PSScriptRoot}/wasm-bindgen-version.txt" -Raw).Trim()
        if (!(Get-Command wasm-bindgen -ErrorAction SilentlyContinue) -or
            ((& wasm-bindgen --version) -ne "wasm-bindgen $expected")) {
            throw "Install the matching CLI with: cargo install wasm-bindgen-cli --version $expected --locked"
        }
    } else {
        $buildProfile = "release"
        if (!$Target) {
            $Target = rustc -vV | ForEach-Object { if ($_ -match '^host: (.+)') { $Matches[1] } }
        }
        $channel = if ($Target -match 'windows') { "windows" } elseif ($Target -match 'apple-darwin') { "mac" } else { "linux" }
    }

    if (!$SkipBuild) {
        Invoke-Checked { cargo build --locked --profile $buildProfile --target $Target --target-dir $cargoTargetDir --bin outpost }
    }
    $stage = Join-Path $temp "outpost-$channel"
    $zip = "$stage.zip"
    New-Item -ItemType Directory -Path $stage | Out-Null
    if ($Kind -eq "web") {
        $wasm = Join-Path $cargoTargetDir "$Target/$buildProfile/outpost.wasm"
        Invoke-Checked { wasm-bindgen $wasm --target web --out-dir $stage --out-name outpost --no-typescript }
        Copy-Item -LiteralPath web/index.html -Destination $stage
    } else {
        $executable = if ($channel -eq "windows") { "outpost.exe" } else { "outpost" }
        if (!$BinaryPath) { $BinaryPath = Join-Path $cargoTargetDir "$Target/release/$executable" }
        Copy-Item -LiteralPath $BinaryPath -Destination (Join-Path $stage $executable)
    }
    New-PackageArchive $stage $zip

    $output = Join-Path $dist "outpost-$channel"
    Assert-PackagePath $dist
    Assert-PackagePath $output
    Assert-PackagePath "$output.zip"
    if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output -Recurse -Force }
    Move-Item -LiteralPath $stage -Destination $output
    Move-Item -LiteralPath $zip -Destination "$output.zip" -Force
    Write-Host "Created $output.zip"
} finally {
    if ($temp -and (Test-Path -LiteralPath $temp)) {
        Assert-PackagePath $dist
        Assert-PackagePath $temp
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
    Pop-Location
}

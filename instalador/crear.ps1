# Compila Liquid Dock y su instalador. Es lo mismo que ejecuta GitHub en cada versión.
#   powershell -ExecutionPolicy Bypass -File instalador\crear.ps1
# -Version comprueba que el programa lleva esa versión (la de la etiqueta que se publica).
param([string]$Version)

$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$salida = Join-Path $raiz 'target\dist'
$exe = Join-Path $salida 'release\liquid-dock.exe'
$instalador = Join-Path $raiz 'dist\Instalar-Liquid-Dock.exe'

$iscc = @("$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles) |
    ForEach-Object { "$_\Inno Setup 6\ISCC.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Falta Inno Setup 6: https://jrsoftware.org/isinfo.php' }

# Sin rutas de este equipo dentro del programa, y sin depender del runtime de Visual C++.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$raiz=liquid-dock",
    "--remap-path-prefix=$cargo=cargo", '-Ctarget-feature=+crt-static') -join [char]0x1f

Push-Location $raiz
try {
    cargo build --release --locked --target-dir $salida
    if ($LASTEXITCODE -ne 0) { throw 'cargo no ha podido compilar' }
    $lleva = (Get-Item $exe).VersionInfo.ProductVersion
    if ($Version -and $lleva -notmatch "^$([regex]::Escape($Version))(\.0)?$") { throw "Se publica la $Version pero el programa es la $lleva" }
    if (Test-Path $instalador) { Remove-Item $instalador }
    & $iscc /Qp "/DExe=$exe" 'instalador\liquid-dock.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup no ha podido crear el instalador' }
} finally {
    Pop-Location
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

Write-Host "Liquid Dock $lleva"
Write-Host "$((Get-FileHash $instalador -Algorithm SHA256).Hash.ToLower())  $instalador"

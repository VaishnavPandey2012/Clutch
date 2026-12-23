# Run on a clean Windows CI runner. Abort before touching an existing install.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '../..')
$setup = Join-Path $root 'target/Clutch-0.1.0-x64-Setup.exe'
$binary = Join-Path $root 'target/release/clutch.exe'
$destination = Join-Path $env:LOCALAPPDATA 'Programs\Clutch'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Clutch'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Clutch.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Clutch.lnk'
foreach ($path in @($destination, $key, $menu, $desktop)) {
    if (Test-Path -LiteralPath $path) { throw "Expected a clean Windows runner. Found $path." }
}

function Invoke-SilentSetup([string]$Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/S' -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Path exited with $($process.ExitCode)" }
}

$installed = Join-Path $destination 'clutch.exe'
$uninstaller = Join-Path $destination 'Uninstall.exe'
$canary = Join-Path $destination 'keep-me.txt'
$expected = (Get-FileHash $binary).Hash
foreach ($phase in @('Install', 'Upgrade')) {
    Invoke-SilentSetup $setup
    $entry = Get-ItemProperty -Path $key
    if ($entry.InstallLocation -ne $destination -or $entry.DisplayVersion -ne '0.1.0') {
        throw "$phase registered incorrect metadata."
    }
    if ((Get-FileHash $installed).Hash -ne $expected) { throw "$phase changed the executable." }
    if (!(Test-Path $menu) -or (Test-Path $desktop)) { throw "$phase installed unexpected shortcuts." }
    if ($phase -eq 'Install') { Set-Content -LiteralPath $canary -Value 'preserve' }
}
Invoke-SilentSetup $uninstaller
foreach ($path in @($installed, $uninstaller, $key, $menu, $desktop, (Join-Path $destination 'LICENSE.txt'), (Join-Path $destination 'ThirdParty.txt'))) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left behind $path." }
}
if ((Get-Content -LiteralPath $canary) -ne 'preserve') { throw 'Uninstall modified user files.' }
Remove-Item -LiteralPath $canary
[IO.Directory]::Delete($destination, $false)
Write-Host 'Install, upgrade and uninstall checks passed.'

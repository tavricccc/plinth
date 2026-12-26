param(
    [Parameter(Mandatory)][ValidateSet('installers', 'portable')][string]$Phase,
    [string]$Target = 'x86_64-pc-windows-msvc'
)
$ErrorActionPreference = 'Stop'
if ($Target -ne 'x86_64-pc-windows-msvc') { throw "unsupported Windows target: $Target" }
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$version = (& node "$PSScriptRoot/../common/version.mjs").Trim()
if ($LASTEXITCODE -ne 0) { throw 'cannot read the VERSION file' }
$config = Get-Content "$env:RUNNER_TEMP/build-config.json" -Raw | ConvertFrom-Json
if ($config.version -ne $version) { throw 'build configuration does not match the VERSION file' }
$release = "$root/target/$Target/release"
$bundle = "$release/bundle"
$stage = "$bundle/stage"
$stem = "Dayleaf-$version-windows-x64"
New-Item -ItemType Directory -Force $stage | Out-Null
foreach ($name in @('dayleaf.exe')) {
    if (-not (Test-Path "$release/$name")) { throw "missing $name" }
    Copy-Item "$release/$name" "$stage/$name" -Force
}
Copy-Item "$root/LICENSE", "$root/NOTICE", "$bundle/icons/dayleaf.ico" $stage -Force
# WSL runs bin/dayleaf with sh, which rejects CRLF line endings however the source was checked out.
New-Item -ItemType Directory -Force "$stage/bin" | Out-Null
$launcher = [IO.File]::ReadAllText("$PSScriptRoot/dayleaf").Replace("`r`n", "`n")
[IO.File]::WriteAllText("$stage/bin/dayleaf", $launcher, (New-Object Text.UTF8Encoding $false))
Copy-Item "$PSScriptRoot/dayleaf.cmd" "$stage/bin/dayleaf.cmd" -Force
Copy-Item "$PSScriptRoot/path.ps1" $stage -Force
# Document icons for the file types, one per group of types (see installer.nsi).
New-Item -ItemType Directory -Force "$stage/icons" | Out-Null
Copy-Item "$PSScriptRoot/icons/*.ico" "$stage/icons" -Force
# The fonts of notes, shared with the iOS app; dayleaf reads them from fonts/.
New-Item -ItemType Directory -Force "$stage/fonts" | Out-Null
Copy-Item "$root/release/windows/fonts/ResourceHanRoundedTW-Regular.ttf", "$root/release/windows/fonts/ResourceHanRoundedTW-Bold.ttf", "$root/release/windows/fonts/OFL-ResourceHanRounded.txt", "$root/ios/Dayleaf/Resources/SweiInter-Regular.ttf", "$root/ios/Dayleaf/Resources/SweiInter-Bold.ttf", "$root/ios/Dayleaf/Resources/OFL.txt" "$stage/fonts" -Force
# The fonts of Typst documents: those of the official app, with their licenses.
Copy-Item "$root/release/windows/fonts/LibertinusSerif-*.otf", "$root/release/windows/fonts/NewCMMath-*.otf", "$root/release/windows/fonts/DejaVuSansMono*.ttf", "$root/release/windows/fonts/OFL-LibertinusSerif.txt", "$root/release/windows/fonts/LICENSE-*.txt" "$stage/fonts" -Force
if ($Phase -eq 'portable') {
    $portable = "$bundle/portable"
    New-Item -ItemType Directory -Force $portable | Out-Null
    # A data folder beside dayleaf.exe keeps settings and state out of the user profile; the readme
    # inside also keeps Compress-Archive from dropping the folder as empty.
    New-Item -ItemType Directory -Force "$stage/data" | Out-Null
    Copy-Item "$PSScriptRoot/portable-data-readme.txt" "$stage/data/README.txt" -Force
    # Enumerate the files: installer markers never enter a portable archive.
    Compress-Archive -Path "$stage/dayleaf.exe", "$stage/bin", "$stage/fonts", "$stage/data", "$stage/LICENSE", "$stage/NOTICE", "$stage/dayleaf.ico" -DestinationPath "$portable/$stem-portable.zip" -Force
    return
}

New-Item -ItemType Directory -Force "$stage/nsis", "$stage/msi", "$bundle/nsis", "$bundle/msi" | Out-Null
[IO.File]::WriteAllText("$stage/nsis/dayleaf-installation", "nsis`n")
[IO.File]::WriteAllText("$stage/msi/dayleaf-installation", "msi`n")
$makensis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
$wix = "${env:ProgramFiles(x86)}\WiX Toolset v3.14\bin"
if (-not (Test-Path $makensis) -or -not (Test-Path "$wix/candle.exe")) { throw 'NSIS 3.11 and WiX 3.14.1 are required' }
$numericVersion = (($config.msiVersion.Split('.') + @('0', '0', '0', '0'))[0..3] -join '.')
$nsis = "$bundle/nsis/$stem-setup.exe"
$nsisArgs = @('/V2', '/INPUTCHARSET', 'UTF8', "/DVERSION=$version", "/DVIVERSION=$numericVersion", "/DSOURCE=$stage", "/DOUT_FILE=$nsis")
if ($env:WINDOWS_CERTIFICATE_THUMBPRINT) { $nsisArgs += "/DSIGN_SCRIPT=$PSScriptRoot/sign.ps1" }
& $makensis @nsisArgs "$root/release/windows/installer.nsi"
if ($LASTEXITCODE -ne 0) { throw "makensis failed with $LASTEXITCODE" }

# WiX's license dialog consumes RTF; escape the plain Apache license without a new dependency.
$license = (Get-Content "$root/LICENSE" -Raw).Replace('\', '\\').Replace('{', '\{').Replace('}', '\}').Replace("`r", '').Replace("`n", '\par ')
[IO.File]::WriteAllText("$stage/license.rtf", "{\rtf1\ansi $license}")
$msi = "$bundle/msi/$stem.msi"
& "$wix/candle.exe" -nologo -arch x64 "-dVersion=$($config.msiVersion)" "-dSource=$stage" -out "$stage/installer.wixobj" "$root/release/windows/installer.wxs"
if ($LASTEXITCODE -ne 0) { throw "candle failed with $LASTEXITCODE" }
& "$wix/light.exe" -nologo -ext WixUIExtension -out $msi "$stage/installer.wixobj"
if ($LASTEXITCODE -ne 0) { throw "light failed with $LASTEXITCODE" }
& "$PSScriptRoot/sign.ps1" -Target $Target -FilePath @($nsis, $msi)

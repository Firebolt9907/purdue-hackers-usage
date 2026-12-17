# phtokentracker installer for Windows (x86_64).
#
#   irm https://jeffthepineapple.github.io/purdue-hackers-usage/install.ps1 | iex
#
# `irm | iex` cannot pass parameters, so each option also has an environment
# variable: PHTT_VERSION, PHTT_NO_SETUP=1, PHTT_MODIFY_PATH=1, PHTT_DRY_RUN=1,
# PHTT_SETUP_ARGS="--yes --backfill 30d". To pass real parameters:
#
#   & ([scriptblock]::Create((irm https://jeffthepineapple.github.io/purdue-hackers-usage/install.ps1))) -NoSetup
#
# The work happens inside Install-Phtt, called on the last line, so a truncated
# download runs nothing.

param(
    [string]$Version,
    [switch]$NoSetup,
    [switch]$ModifyPath,
    [switch]$DryRun,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$SetupArgs
)

function Install-Phtt {
    param(
        [string]$Version,
        [switch]$NoSetup,
        [switch]$ModifyPath,
        [switch]$DryRun,
        [string[]]$SetupArgs
    )

    if (-not $Version) { $Version = $env:PHTT_VERSION }
    $NoSetup = $NoSetup -or $env:PHTT_NO_SETUP -eq '1'
    $ModifyPath = $ModifyPath -or $env:PHTT_MODIFY_PATH -eq '1'
    $DryRun = $DryRun -or $env:PHTT_DRY_RUN -eq '1'
    $SetupArgs = @($SetupArgs)
    if (-not $SetupArgs -and $env:PHTT_SETUP_ARGS) {
        $SetupArgs = @($env:PHTT_SETUP_ARGS -split '\s+' | Where-Object { $_ })
    }

    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'jeffthepineapple/purdue-hackers-usage'
    $target = 'x86_64-pc-windows-msvc'
    $name = "phtt-$target"
    $archive = "$name.zip"

    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'phtt-install: only 64-bit Windows is supported.'
    }

    if ($Version) {
        if (-not $Version.StartsWith('v')) { $Version = "v$Version" }
        $base = "https://github.com/$repo/releases/download/$Version"
    } else {
        $base = "https://github.com/$repo/releases/latest/download"
    }
    if ($env:PHTT_RELEASE_BASE) { $base = $env:PHTT_RELEASE_BASE.TrimEnd('/') }

    $installDir = if ($env:PHTT_INSTALL_DIR) { $env:PHTT_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'phtokentracker\bin' }
    $exe = Join-Path $installDir 'phtt.exe'

    if ($DryRun) {
        Write-Host "target:      $target"
        Write-Host "download:    $base/$archive"
        Write-Host "checksum:    $base/$archive.sha256"
        Write-Host "install to:  $exe"
        if ($NoSetup) { Write-Host 'then:        nothing (-NoSetup)' } else { Write-Host "then:        phtt setup $($SetupArgs -join ' ')" }
        Write-Host 'dry run: nothing was downloaded or changed.'
        return
    }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("phtt-install-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Write-Host "Installing phtt ($target)$(if ($Version) { " $Version" })"
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive" -OutFile (Join-Path $tmp $archive)
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive.sha256" -OutFile (Join-Path $tmp "$archive.sha256")

        $expected = ((Get-Content -Raw (Join-Path $tmp "$archive.sha256")).Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 -Path (Join-Path $tmp $archive)).Hash.ToLowerInvariant()
        if (-not $expected -or $expected -ne $actual) {
            throw "phtt-install: checksum mismatch for $archive (expected $expected, got $actual); nothing was installed."
        }
        Write-Host 'Checksum verified.'

        Expand-Archive -Path (Join-Path $tmp $archive) -DestinationPath $tmp -Force
        $built = Join-Path $tmp "$name\phtt.exe"
        if (-not (Test-Path $built)) { throw "phtt-install: archive does not contain $name\phtt.exe" }

        New-Item -ItemType Directory -Force -Path $installDir | Out-Null
        # A running phtt.exe cannot be overwritten but can be renamed.
        $old = "$exe.old"
        if (Test-Path $old) { Remove-Item -Force $old -ErrorAction SilentlyContinue }
        if (Test-Path $exe) { Move-Item -Force $exe $old }
        Copy-Item -Force $built $exe
        Write-Host "Installed $exe"
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @($userPath -split ';' | Where-Object { $_ })
    $onPath = $entries | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') }
    if (-not $onPath) {
        $add = [bool]$ModifyPath
        if (-not $add -and [Environment]::UserInteractive -and -not [Console]::IsInputRedirected) {
            $answer = Read-Host "Add $installDir to your user PATH? [y/N]"
            $add = $answer -match '^(y|yes)$'
        }
        if ($add) {
            [Environment]::SetEnvironmentVariable('Path', (($entries + $installDir) -join ';'), 'User')
            $env:Path = "$env:Path;$installDir"
            Write-Host 'Added to your user PATH. Open a new terminal to pick it up.'
        } else {
            Write-Warning "$installDir is not on your PATH."
            Write-Host "  Add it with:  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path','User') + ';$installDir', 'User')"
            Write-Host '  or re-run the installer with -ModifyPath.'
        }
    }

    if ($NoSetup) {
        Write-Host 'Skipped setup. Run `phtt setup` when you are ready.'
        return
    }
    & $exe setup @SetupArgs
    if ($LASTEXITCODE -ne 0) { throw "phtt setup exited with code $LASTEXITCODE" }
}

$phttArgs = $PSBoundParameters
# The call sits in a block so a truncated copy fails to parse instead of running.
& { Install-Phtt @phttArgs }

[CmdletBinding()]
param(
    [switch]$Debug,
    [switch]$SkipFmt,
    [switch]$SkipTests,
    [switch]$SkipBuild,
    [switch]$NoRun,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$RunArgs
)

$ErrorActionPreference = 'Stop'

$rootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $rootDir

$logDir = Join-Path $rootDir '.build-logs'
if (-not (Test-Path $logDir)) {
    New-Item -ItemType Directory -Path $logDir | Out-Null
}

$timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$logFile = Join-Path $logDir "compile-and-run-$timestamp.log"
$failedSteps = New-Object System.Collections.Generic.List[string]
$familySearchEnvCandidates = @('env.familysearch.beta', '.env.familysearch.beta')

function Write-LogLine {
    param([string]$Text)
    $Text | Tee-Object -FilePath $logFile -Append
}

function Assert-CommandAvailable {
    param(
        [string]$CommandName,
        [string]$InstallHint
    )

    if (Get-Command $CommandName -ErrorAction SilentlyContinue) {
        return
    }

    if ($CommandName -eq 'cargo') {
        $defaultCargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
        $defaultCargoExe = Join-Path $defaultCargoBin 'cargo.exe'
        if (Test-Path $defaultCargoExe) {
            $env:PATH = "$defaultCargoBin;$env:PATH"
            return
        }
    }

    Write-Host "[FAIL] Falta '$CommandName' en PATH. $InstallHint"
    Write-LogLine "[FAIL] Falta '$CommandName' en PATH. $InstallHint"
    exit 127
}

function Resolve-VsDevCmdPath {
    $roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object {
        $_ -and (Test-Path $_)
    }

    foreach ($root in $roots) {
        $base = Join-Path $root 'Microsoft Visual Studio'
        if (-not (Test-Path $base)) {
            continue
        }

        $match = Get-ChildItem -Path $base -Filter 'VsDevCmd.bat' -Recurse -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
        if ($match) {
            return $match
        }
    }

    return $null
}

function Import-CmdEnvironment {
    param([string]$BatchCommand)

    $cmdOutput = & cmd.exe /d /s /c "$BatchCommand && set"
    foreach ($line in $cmdOutput) {
        if ($line -notmatch '^[^=]+=') {
            continue
        }
        $key, $value = $line -split '=', 2
        [System.Environment]::SetEnvironmentVariable($key, $value, 'Process')
    }
}

function Ensure-MsvcLinkerAvailable {
    if (Get-Command link.exe -ErrorAction SilentlyContinue) {
        return
    }

    $vsDevCmd = Resolve-VsDevCmdPath
    if ($vsDevCmd) {
        Import-CmdEnvironment "call \"$vsDevCmd\" -arch=x64 -host_arch=x64 >nul"
    }

    if (Get-Command link.exe -ErrorAction SilentlyContinue) {
        return
    }

    Write-Host "[FAIL] Falta link.exe. Instala el workload C++ de Visual Studio Build Tools o Visual Studio con MSVC + Windows SDK."
    Write-LogLine "[FAIL] Falta link.exe. Instala el workload C++ de Visual Studio Build Tools o Visual Studio con MSVC + Windows SDK."
    exit 127
}

function Resolve-FamilySearchEnvFile {
    foreach ($candidateName in $familySearchEnvCandidates) {
        $candidatePath = Join-Path $rootDir $candidateName
        if (Test-Path $candidatePath) {
            return $candidatePath
        }
    }

    return $null
}

function Import-ShellEnvFile {
    param([string]$Path)

    $importedKeys = New-Object System.Collections.Generic.List[string]
    $lines = Get-Content -Path $Path

    foreach ($line in $lines) {
        $trimmed = $line.Trim()
        if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed.StartsWith('#')) {
            continue
        }

        if ($trimmed.StartsWith('export ')) {
            $trimmed = $trimmed.Substring(7).Trim()
        }

        $separatorIndex = $trimmed.IndexOf('=')
        if ($separatorIndex -lt 1) {
            continue
        }

        $key = $trimmed.Substring(0, $separatorIndex).Trim()
        $value = $trimmed.Substring($separatorIndex + 1).Trim()

        if (($value.StartsWith('"') -and $value.EndsWith('"')) -or ($value.StartsWith("'") -and $value.EndsWith("'"))) {
            $value = $value.Substring(1, $value.Length - 2)
        }

        $value = $value.Replace('\"', '"').Replace("\'", "'")
        [System.Environment]::SetEnvironmentVariable($key, $value, 'Process')
        $importedKeys.Add($key) | Out-Null
    }

    return $importedKeys
}

function Invoke-Step {
    param(
        [string]$Label,
        [string[]]$CommandParts
    )

    Write-LogLine ''
    Write-LogLine '============================================================'
    Write-LogLine "[STEP] $Label"
    Write-LogLine ("[CMD ] " + ($CommandParts -join ' '))
    Write-LogLine '============================================================'

    & $CommandParts[0] $CommandParts[1..($CommandParts.Length - 1)] 2>&1 |
        Tee-Object -FilePath $logFile -Append
    $status = $LASTEXITCODE

    if ($status -ne 0) {
        $failedSteps.Add($Label) | Out-Null
        Write-LogLine "[FAIL] $Label (exit $status)"
    } else {
        Write-LogLine "[ OK ] $Label"
    }

    return $status
}

Write-Host "Logs: $logFile"
Write-LogLine "Logs: $logFile"

$familySearchEnvFile = Resolve-FamilySearchEnvFile
if ($null -ne $familySearchEnvFile) {
    $importedKeys = Import-ShellEnvFile -Path $familySearchEnvFile
    Write-Host "FamilySearch env cargado: $familySearchEnvFile"
    Write-LogLine "FamilySearch env cargado: $familySearchEnvFile"
    if ($importedKeys.Count -gt 0) {
        Write-LogLine ("Variables importadas: " + ($importedKeys -join ', '))
    }
} else {
    Write-LogLine 'FamilySearch env: no se encontro env.familysearch.beta ni .env.familysearch.beta'
}

if ($Debug) {
    Write-Host 'Modo debug: ACTIVADO'
    Write-LogLine 'Modo debug: ACTIVADO'
    Write-LogLine 'Variables debug: FAMILYBOOK_DEBUG=1 RUST_BACKTRACE=full'
}

if ($RunArgs.Count -gt 0) {
    $joinedArgs = $RunArgs -join ' '
    Write-Host "Argumentos para cargo run: $joinedArgs"
    Write-LogLine "Argumentos para cargo run: $joinedArgs"
}

Assert-CommandAvailable -CommandName 'cargo' -InstallHint 'Instala Rust con rustup y reinicia la terminal.'
Ensure-MsvcLinkerAvailable

$fmtStatus = 0
if (-not $SkipFmt) {
    $fmtStatus = Invoke-Step 'Format check' @('cargo', 'fmt', '--all', '--check')
}

$testStatus = 0
if (-not $SkipTests) {
    $testStatus = Invoke-Step 'Tests' @('cargo', 'test')
}

$buildStatus = 0
if (-not $SkipBuild) {
    $buildStatus = Invoke-Step 'Build' @('cargo', 'build')
}

$runStatus = 0
if (-not $NoRun) {
    if ($buildStatus -eq 0) {
        $runCommand = @('cargo', 'run', '--')
        if ($RunArgs.Count -gt 0) {
            $runCommand += $RunArgs
        }

        if ($Debug) {
            $oldFamilybookDebug = $env:FAMILYBOOK_DEBUG
            $oldRustBacktrace = $env:RUST_BACKTRACE
            $env:FAMILYBOOK_DEBUG = '1'
            $env:RUST_BACKTRACE = 'full'
            try {
                $runStatus = Invoke-Step 'Run app (debug)' $runCommand
            } finally {
                $env:FAMILYBOOK_DEBUG = $oldFamilybookDebug
                $env:RUST_BACKTRACE = $oldRustBacktrace
            }
        } else {
            $runStatus = Invoke-Step 'Run app' $runCommand
        }
    } else {
        $failedSteps.Add('Run app (omitido por fallo en build)') | Out-Null
        Write-LogLine '[SKIP] Run app: se omite porque build falló.'
        $runStatus = 1
    }
}

Write-Host ''
Write-LogLine ''
Write-LogLine '====================== RESUMEN ======================'

if ($failedSteps.Count -eq 0) {
    Write-LogLine 'Resultado final: OK'
    exit 0
}

Write-LogLine 'Resultado final: con errores'
foreach ($step in $failedSteps) {
    Write-LogLine "- $step"
}

Write-LogLine "Fmt exit:  $fmtStatus"
Write-LogLine "Test exit: $testStatus"
Write-LogLine "Build exit:$buildStatus"
Write-LogLine "Run exit:  $runStatus"
Write-LogLine "Log: $logFile"

exit 1
@echo off
setlocal EnableExtensions EnableDelayedExpansion

set "SCRIPT_DIR=%~dp0"
cd /d "%SCRIPT_DIR%"

set "DEBUG_MODE=0"
set "SKIP_FMT=0"
set "SKIP_TESTS=0"
set "SKIP_BUILD=0"
set "NO_RUN=0"
set "RUN_ARGS="
set "FAILED_STEPS="
set "CARGO_CMD=cargo"

:parse_args
if "%~1"=="" goto after_args
if /I "%~1"=="-Debug" set "DEBUG_MODE=1" & shift & goto parse_args
if /I "%~1"=="--debug" set "DEBUG_MODE=1" & shift & goto parse_args
if /I "%~1"=="-SkipFmt" set "SKIP_FMT=1" & shift & goto parse_args
if /I "%~1"=="--skip-fmt" set "SKIP_FMT=1" & shift & goto parse_args
if /I "%~1"=="-SkipTests" set "SKIP_TESTS=1" & shift & goto parse_args
if /I "%~1"=="--skip-tests" set "SKIP_TESTS=1" & shift & goto parse_args
if /I "%~1"=="-SkipBuild" set "SKIP_BUILD=1" & shift & goto parse_args
if /I "%~1"=="--skip-build" set "SKIP_BUILD=1" & shift & goto parse_args
if /I "%~1"=="-NoRun" set "NO_RUN=1" & shift & goto parse_args
if /I "%~1"=="--no-run" set "NO_RUN=1" & shift & goto parse_args
set "RUN_ARGS=!RUN_ARGS! %~1"
shift
goto parse_args

:after_args
if not exist ".build-logs" mkdir ".build-logs" >nul 2>nul
set "LOG_FILE=.build-logs\compile-and-run-cmd.log"
break > "%LOG_FILE%"
echo Logs: %CD%\%LOG_FILE%
>> "%LOG_FILE%" echo Logs: %CD%\%LOG_FILE%

call :resolve_fs_env
if defined FS_ENV_FILE (
    call :import_env_file "%FS_ENV_FILE%"
    echo FamilySearch env cargado: %FS_ENV_FILE%
    >> "%LOG_FILE%" echo FamilySearch env cargado: %FS_ENV_FILE%
) else (
    echo FamilySearch env: no se encontro env.familysearch.beta ni .env.familysearch.beta
    >> "%LOG_FILE%" echo FamilySearch env: no se encontro env.familysearch.beta ni .env.familysearch.beta
)

if "%DEBUG_MODE%"=="1" (
    echo Modo debug: ACTIVADO
    >> "%LOG_FILE%" echo Modo debug: ACTIVADO
    set "FAMILYBOOK_DEBUG=1"
    set "RUST_BACKTRACE=full"
)

if not "%RUN_ARGS%"=="" (
    echo Argumentos para cargo run:%RUN_ARGS%
    >> "%LOG_FILE%" echo Argumentos para cargo run:%RUN_ARGS%
)

call :resolve_cargo
if errorlevel 1 (
    echo [FAIL] Falta 'cargo' en PATH. Instala Rust con rustup y reinicia la terminal.
    >> "%LOG_FILE%" echo [FAIL] Falta 'cargo' en PATH. Instala Rust con rustup y reinicia la terminal.
    exit /b 127
)

call :resolve_msvc_linker
if errorlevel 1 (
    echo [FAIL] Falta link.exe. Instala el workload C++ de Visual Studio Build Tools o Visual Studio con MSVC + Windows SDK.
    >> "%LOG_FILE%" echo [FAIL] Falta link.exe. Instala el workload C++ de Visual Studio Build Tools o Visual Studio con MSVC + Windows SDK.
    exit /b 127
)

set "FMT_STATUS=0"
if "%SKIP_FMT%"=="0" (
    call :run_step "Format check" "%CARGO_CMD%" fmt --all --check
    set "FMT_STATUS=!ERRORLEVEL!"
)

set "TEST_STATUS=0"
if "%SKIP_TESTS%"=="0" (
    call :run_step "Tests" "%CARGO_CMD%" test
    set "TEST_STATUS=!ERRORLEVEL!"
)

set "BUILD_STATUS=0"
if "%SKIP_BUILD%"=="0" (
    call :run_step "Build" "%CARGO_CMD%" build
    set "BUILD_STATUS=!ERRORLEVEL!"
)

set "RUN_STATUS=0"
if "%NO_RUN%"=="0" (
    if "%BUILD_STATUS%"=="0" (
        if "%DEBUG_MODE%"=="1" (
            call :run_step "Run app (debug)" "%CARGO_CMD%" run -- %RUN_ARGS%
        ) else (
            call :run_step "Run app" "%CARGO_CMD%" run -- %RUN_ARGS%
        )
        set "RUN_STATUS=!ERRORLEVEL!"
    ) else (
        echo [SKIP] Run app: se omite porque build fallo.
        >> "%LOG_FILE%" echo [SKIP] Run app: se omite porque build fallo.
        set "FAILED_STEPS=!FAILED_STEPS! | Run app (omitido por fallo en build)"
        set "RUN_STATUS=1"
    )
)

echo.
echo ====================== RESUMEN ======================
>> "%LOG_FILE%" echo.
>> "%LOG_FILE%" echo ====================== RESUMEN ======================

if not defined FAILED_STEPS (
    echo Resultado final: OK
    >> "%LOG_FILE%" echo Resultado final: OK
    exit /b 0
)

echo Resultado final: con errores
>> "%LOG_FILE%" echo Resultado final: con errores
echo Fallos:%FAILED_STEPS%
>> "%LOG_FILE%" echo Fallos:%FAILED_STEPS%
echo Fmt exit:  %FMT_STATUS%
echo Test exit: %TEST_STATUS%
echo Build exit:%BUILD_STATUS%
echo Run exit:  %RUN_STATUS%
>> "%LOG_FILE%" echo Fmt exit:  %FMT_STATUS%
>> "%LOG_FILE%" echo Test exit: %TEST_STATUS%
>> "%LOG_FILE%" echo Build exit:%BUILD_STATUS%
>> "%LOG_FILE%" echo Run exit:  %RUN_STATUS%
exit /b 1

:resolve_fs_env
set "FS_ENV_FILE="
if exist "%SCRIPT_DIR%env.familysearch.beta" set "FS_ENV_FILE=%SCRIPT_DIR%env.familysearch.beta"
if not defined FS_ENV_FILE if exist "%SCRIPT_DIR%.env.familysearch.beta" set "FS_ENV_FILE=%SCRIPT_DIR%.env.familysearch.beta"
exit /b 0

:resolve_cargo
where cargo >nul 2>nul
if not errorlevel 1 (
    set "CARGO_CMD=cargo"
    exit /b 0
)
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "CARGO_CMD=%USERPROFILE%\.cargo\bin\cargo.exe"
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    exit /b 0
)
exit /b 127

:resolve_msvc_linker
where link >nul 2>nul
if not errorlevel 1 exit /b 0

for %%V in (18 17) do (
    for %%E in (Enterprise Professional Community BuildTools) do (
        if exist "%ProgramFiles%\Microsoft Visual Studio\%%V\%%E\Common7\Tools\VsDevCmd.bat" (
            call "%ProgramFiles%\Microsoft Visual Studio\%%V\%%E\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul 2>nul
            where link >nul 2>nul
            if not errorlevel 1 exit /b 0
        )
        if exist "%ProgramFiles(x86)%\Microsoft Visual Studio\%%V\%%E\Common7\Tools\VsDevCmd.bat" (
            call "%ProgramFiles(x86)%\Microsoft Visual Studio\%%V\%%E\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul 2>nul
            where link >nul 2>nul
            if not errorlevel 1 exit /b 0
        )
    )
)

exit /b 127

:import_env_file
for /f "usebackq delims=" %%L in ("%~1") do (
    set "LINE=%%L"
    if not "!LINE!"=="" (
        if /I not "!LINE:~0,1!"=="#" (
            if /I "!LINE:~0,7!"=="export " set "LINE=!LINE:~7!"
            for /f "tokens=1* delims==" %%A in ("!LINE!") do (
                set "ENV_KEY=%%~A"
                set "ENV_VALUE=%%~B"
                if defined ENV_KEY (
                    call :trim ENV_KEY
                    call :trim ENV_VALUE
                    if defined ENV_VALUE if "!ENV_VALUE:~0,1!"=="\"" if "!ENV_VALUE:~-1!"=="\"" set "ENV_VALUE=!ENV_VALUE:~1,-1!"
                    if defined ENV_VALUE if "!ENV_VALUE:~0,1!"=="'" if "!ENV_VALUE:~-1!"=="'" set "ENV_VALUE=!ENV_VALUE:~1,-1!"
                    set "!ENV_KEY!=!ENV_VALUE!"
                )
            )
        )
    )
)
exit /b 0

:trim
for /f "tokens=* delims= " %%A in ("!%~1!") do set "%~1=%%~A"
:trim_loop
if not defined %~1 exit /b 0
if "!%~1:~-1!"==" " (
    set "%~1=!%~1:~0,-1!"
    goto trim_loop
)
exit /b 0

:run_step
set "STEP_LABEL=%~1"
set "STEP_EXE=%~2"
set "STEP_ARG1=%~3"
set "STEP_ARG2=%~4"
set "STEP_ARG3=%~5"
set "STEP_ARG4=%~6"
set "STEP_ARG5=%~7"
set "STEP_ARG6=%~8"
set "STEP_ARG7=%~9"
echo.
echo ============================================================
echo [STEP] %STEP_LABEL%
echo [CMD ] %STEP_EXE% %STEP_ARG1% %STEP_ARG2% %STEP_ARG3% %STEP_ARG4% %STEP_ARG5% %STEP_ARG6% %STEP_ARG7%
echo ============================================================
>> "%LOG_FILE%" echo.
>> "%LOG_FILE%" echo ============================================================
>> "%LOG_FILE%" echo [STEP] %STEP_LABEL%
>> "%LOG_FILE%" echo [CMD ] %STEP_EXE% %STEP_ARG1% %STEP_ARG2% %STEP_ARG3% %STEP_ARG4% %STEP_ARG5% %STEP_ARG6% %STEP_ARG7%
>> "%LOG_FILE%" echo ============================================================
call "%STEP_EXE%" %STEP_ARG1% %STEP_ARG2% %STEP_ARG3% %STEP_ARG4% %STEP_ARG5% %STEP_ARG6% %STEP_ARG7%
set "STEP_STATUS=%ERRORLEVEL%"
if not "%STEP_STATUS%"=="0" (
    echo [FAIL] %STEP_LABEL% ^(exit %STEP_STATUS%^)
    >> "%LOG_FILE%" echo [FAIL] %STEP_LABEL% ^(exit %STEP_STATUS%^)
    set "FAILED_STEPS=!FAILED_STEPS! | %STEP_LABEL%"
    exit /b %STEP_STATUS%
)
echo [ OK ] %STEP_LABEL%
>> "%LOG_FILE%" echo [ OK ] %STEP_LABEL%
exit /b 0

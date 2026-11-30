@echo off
setlocal
cd /d "%~dp0"

set PACKAGES=-p easy_db_migrator_rust
set FEATURES=--features postgres,mssql
set STEPS=18
set STEP_NUMBER=0
set FAILED=0

set STEP=checking docker
set "COMMAND=docker info >nul"
call :run_step
if %STEP_FAILED%==1 goto :nodocker

set STEP=format
set "COMMAND=cargo fmt %PACKAGES% --check"
call :run_step

set STEP=markdown lint
set "COMMAND=rumdl check ."
call :run_step

set STEP=spelling of the README
set "COMMAND=typos --locale en-us README.md"
call :run_step

set STEP=spelling of the code
set "COMMAND=typos --locale en-us ."
call :run_step

set STEP=semgrep
set "COMMAND=docker run --rm -v "%CD%:/src" semgrep/semgrep semgrep scan --config=auto --exclude=target --exclude=reports --error --quiet /src"
call :run_step

set STEP=secrets in the git history
set "COMMAND=docker run --rm -v "%CD%:/repo" zricethezav/gitleaks:latest git /repo --no-banner --redact"
call :run_step

set STEP=secrets in the files
set "COMMAND=docker run --rm -v "%CD%:/repo" zricethezav/gitleaks:latest dir /repo --no-banner --redact"
call :run_step

set STEP=github actions lint
set "COMMAND=docker run --rm -v "%CD%:/repo" --workdir /repo rhysd/actionlint:latest -color"
call :run_step

set STEP=clippy
set "COMMAND=cargo clippy %PACKAGES% --all-targets %FEATURES% -- -D warnings"
call :run_step

set STEP=cargo audit
set "COMMAND=cargo audit --deny warnings"
call :run_step

set STEP=cargo deny
set "COMMAND=cargo deny --all-features check"
call :run_step

set STEP=unused dependencies
set "COMMAND=cargo machete"
call :run_step

set STEP=breaking changes in the public API
set "COMMAND=call :check_semver"
call :run_step

set STEP=unit tests
set "COMMAND=cargo test %PACKAGES% --lib %FEATURES%"
call :run_step

set STEP=removing test containers left behind by an earlier run
set "COMMAND=call :remove_test_containers"
call :run_step

set STEP=integration tests
set "COMMAND=cargo test %PACKAGES% --test * %FEATURES%"
call :run_step

set STEP=doc tests
set "COMMAND=cargo test %PACKAGES% --doc %FEATURES%"
call :run_step

goto :finish

:nodocker
echo.
echo  docker is not running. the integration suites need testcontainers; a
echo  suite that could not start is a failed run, never a skipped check

:finish
echo.
echo ==========================================
echo  summary
for /l %%n in (1,1,%STEP_NUMBER%) do call :print_summary_line %%n
if %STEP_NUMBER% lss %STEPS% echo  the other steps did not run, because docker is not running
echo ==========================================
if %FAILED%==0 (echo  100%% done, all steps passed) else (echo  100%% done, a step FAILED)
echo ==========================================
exit /b %FAILED%

:print_summary_line
call echo  %1/%STEPS% %%STEP_RESULT_%1%%  %%STEP_NAME_%1%%
exit /b 0

:run_step
set /a STEP_NUMBER+=1
set /a PERCENT=(STEP_NUMBER-1)*100/STEPS
echo.
echo ==========================================
echo  [%STEP_NUMBER%/%STEPS%, %PERCENT%%% done] BEGIN %STEP%
echo ==========================================
set STEP_FAILED=0
%COMMAND%
if errorlevel 1 set STEP_FAILED=1
if %STEP_FAILED%==1 set FAILED=1
set "STEP_NAME_%STEP_NUMBER%=%STEP%"
if %STEP_FAILED%==1 (set "STEP_RESULT_%STEP_NUMBER%=FAILED") else (set "STEP_RESULT_%STEP_NUMBER%=passed")
echo ==========================================
if %STEP_FAILED%==1 (echo  END %STEP% - FAILED) else (echo  END %STEP% - passed)
echo ==========================================
exit /b 0

:check_semver
set BASELINE=
for /f %%t in ('git describe --tags --abbrev^=0 2^>nul') do set BASELINE=%%t
if not defined BASELINE (
    echo no git tag of a release found to compare with: tag the last release, such as git tag v1.0.3 ^<commit^>
    exit /b 1
)
echo comparing with the release tagged %BASELINE%
cargo semver-checks %PACKAGES% --all-features --baseline-rev %BASELINE%
exit /b %errorlevel%

:remove_test_containers
for %%l in (easy_db_migrator_rust_postgres_test easy_db_migrator_rust_mssql_test) do (
    for /f %%i in ('docker ps -aq --filter "label=%%l=1"') do (
        echo removing container %%i with the label %%l
        docker rm -f %%i >nul || exit /b 1
    )
)
exit /b 0

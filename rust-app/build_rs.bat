@echo off
setlocal
cd /d "%~dp0"
set PATH=%USERPROFILE%\.cargo\bin;%PATH%
where cmake >nul 2>nul
if errorlevel 1 (
  python -m pip install --quiet cmake
  for /f "delims=" %%i in ('python -c "import cmake,os;print(os.path.join(os.path.dirname(cmake.__file__),'data','bin'))"') do set PATH=%%i;%PATH%
)
if "%CMAKE_POLICY_VERSION_MINIMUM%"=="" set CMAKE_POLICY_VERSION_MINIMUM=3.5
if "%CMAKE_GENERATOR%"=="" set CMAKE_GENERATOR=Visual Studio 17 2022
cargo build --release
copy /y target\release\ControllVibes.exe ..\ControllVibes.exe >nul
echo Termine : ..\ControllVibes.exe
pause

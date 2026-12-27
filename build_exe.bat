@echo off
setlocal
cd /d "%~dp0"
python -c "import PyInstaller" 2>nul
if errorlevel 1 python -m pip install --quiet pyinstaller
python -m PyInstaller --noconfirm --clean --onefile --windowed --name "ControllVibes" ^
  --icon "assets\icon.ico" --add-data "sounds;sounds" --add-data "assets;assets" ^
  --hidden-import gui --hidden-import pygame._sdl2.controller --collect-submodules pygame --collect-all sounddevice ^
  --distpath dist --workpath build "controllvibes.py"
copy /y "dist\ControllVibes.exe" "ControllVibes.exe" >nul
rmdir /s /q build 2>nul
echo Termine : ControllVibes.exe
pause

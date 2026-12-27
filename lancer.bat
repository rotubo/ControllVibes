@echo off
setlocal
cd /d "%~dp0"
python -c "import pygame, PIL, tkinter" 2>nul
if errorlevel 1 (
  echo Installation des dependances...
  python -m pip install --quiet -r requirements.txt
)
where pythonw >nul 2>nul
if %errorlevel%==0 (
  start "" pythonw controllvibes.py %*
) else (
  python controllvibes.py %*
)

@echo off
title Leonida Fashion
set "LF_PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "%~dp0files\setup.ps1" goto zip
"%LF_PS%" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0files\setup.ps1" -Do Install -Where "%~1 "
if %errorlevel% equ 0 exit /b 0
if %errorlevel% equ 3 exit /b 3
echo.
echo  Windows did not let this run. You can do it by hand:
echo  copy LeonidaFashion.asi into the "mods" folder of your launcher. README.txt shows where that is.
echo.
pause
exit /b 1
:zip
echo.
echo  This file needs the others from the zip.
echo  Right-click the zip, choose Extract All, and start Install.bat from the new folder.
echo.
pause
exit /b 1

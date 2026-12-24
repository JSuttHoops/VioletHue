@echo off
setlocal
pushd "%~dp0..\.." || exit /b 1
call ".\violet.cmd" emulator start || goto failed
call ".\violet.cmd" app run violethue || goto failed
if /i "%~1"=="--no-view" goto done
call ".\violet.cmd" emulator view || goto failed
:done
popd
exit /b 0
:failed
echo Could not open VioletHue. See apps\violethue\README.md for setup.
popd
if /i not "%~1"=="--no-view" pause
exit /b 1

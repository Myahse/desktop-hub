@echo off
rem builds the controller file for the game (needs the 32-bit C++ build tools' environment: vcvars32)
pushd "%~dp0"
cl /nologo /O1 /W3 /LD /MT pad.c /Fe:xinput1_3.dll /link /DEF:pad.def user32.lib kernel32.lib || exit /b 1
del pad.obj xinput1_3.exp xinput1_3.lib 2>nul

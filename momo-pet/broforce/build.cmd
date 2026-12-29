@echo off
rem builds the two helper files: build.cmd "<Broforce folder>" [test build: name] (needs the C++ build tools' environment)
setlocal
set M=%~1\Broforce_beta_Data\Managed
cd /d "%~dp0"
set OUT=MomoBro.dll
set DEF=
if not "%~2"=="" set OUT=%~2.dll
if not "%~2"=="" set DEF=/define:DEV
C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /noconfig /nostdlib /target:library /optimize /unsafe /nowarn:1701,1702 %DEF% /out:%OUT% /r:"%M%\mscorlib.dll" /r:"%M%\System.dll" /r:"%M%\System.Core.dll" /r:"%M%\UnityEngine.dll" /r:"%M%\UnityEngine.CoreModule.dll" /r:"%M%\UnityEngine.PhysicsModule.dll" /r:"%M%\Assembly-CSharp.dll" MomoBro.cs Routes.cs Practice.cs Window1.cs || exit /b 1
if not "%~2"=="" exit /b 0
cl /nologo /O1 /GS- /LD starter.c /Fe:version.dll /link /NODEFAULTLIB /ENTRY:DllMain kernel32.lib user32.lib || exit /b 1
del starter.obj version.exp version.lib 2>nul

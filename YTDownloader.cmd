@echo off
echo.

set /p run=1.Run  2.UnInstall : 

if %run% == 1 goto run
if %run% == 2 goto uninstall



:run
C:\ytdlp\ytdlp.cmd
goto exit



:uninstall
rd C:\ytdlp /s /q
del %userprofile%\desktop\YTDownloader.cmd
goto exit



:exit
timeout 3
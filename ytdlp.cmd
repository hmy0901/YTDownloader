@echo off
echo.
echo %~dp0
title Youtube Downloader Made By MikeYuan
echo Youtube Downloader V6 Made By MikeYuan
setlocal enabledelayedexpansion

:: 啟動時自動檢查並更新 yt-dlp 到最新版
echo Checking for yt-dlp updates...
"%~dp0ytdlp.exe" -U
echo.

set /p mode=Please choose a mode. (1.mp3 2.mp4) : 
set /p url=Please enter a Youtube URL. : 
set /p a=Please enter a folder name. (Default name is playlist name) : 

:: 加入 %(autonumber)04d 來產生自動編號
if "%a%"=="" (
    set "out_path=%%(playlist)s\%%(autonumber)04d - %%(title)s.%%(ext)s"
) else (
    set "out_path=%a%\%%(autonumber)04d - %%(title)s.%%(ext)s"
)

if "%mode%"=="1" goto mp3
if "%mode%"=="2" goto mp4

:mp3
set /p aq=Please choose audio-quality. (1.192k 2.320k 3.Customize):
if "%aq%"=="1" set aq=192
if "%aq%"=="2" set aq=320
if "%aq%"=="3" set /p aq=Please enter a value. : 
"%~dp0ytdlp.exe" --output "!out_path!" --ffmpeg-location "%~dp0ffmpeg\bin" --extractor-args "youtube:lang=zh-TW,zh-Hant,zh,en" --embed-thumbnail --add-metadata --extract-audio --audio-format mp3 --audio-quality !aq!K "!url!"
goto exit

:mp4
"%~dp0ytdlp.exe" --output "!out_path!" --ffmpeg-location "%~dp0ffmpeg\bin" --extractor-args "youtube:lang=zh-TW,zh-Hant,zh,en" --embed-thumbnail --add-metadata --merge-output-format mp4 "!url!"
goto exit

:exit
pause
# YTDownloader

一個輕量級的 Windows 批次腳本（`.cmd`）YouTube 下載工具，基於 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 與 [FFmpeg](https://ffmpeg.org/) 製作，支援單曲／播放清單下載為 **MP3**（可自訂音質、自動嵌入封面與中繼資料）或 **MP4** 影片格式。

---

## 快速開始（推薦：下載 Release 懶人包）

一般使用者無需自行設定環境或下載依賴工具，直接前往本專案的 **[Releases 頁面](https://github.com/hmy0901/YTDownloader/releases)** 下載最新版本的自解壓安裝檔（例如 `YTDownloader_V6.exe`）：

1. 下載最新的 `YTDownloader_V6.exe`。
2. 執行自解壓檔並解壓至任意資料夾（懶人包已內建 `ytdlp.exe` 與 `ffmpeg`）。
3. 執行資料夾內的 `install.cmd`，即可在桌面建立 `YTDownloader.cmd` 捷徑（亦可選擇直接執行或移除）。
4. 雙擊桌面的 `YTDownloader.cmd`，選擇 `1.Run` 即可開始下載！

> [!NOTE]
> 自 `V6` 起，每次啟動 `ytdlp.cmd` 時會自動執行 `ytdlp.exe -U` 檢查並更新 yt-dlp 至最新版本，以確保 YouTube 下載相容性。

---

## 腳本功能說明

本儲存庫僅包含純淨的批次檔原始碼（不包含大型二進位執行檔）：

| 檔案名稱 | 說明 |
| --- | --- |
| `ytdlp.cmd` | **主下載腳本**：啟動時自動更新 `ytdlp.exe`（V6+），提供互動式選單選擇下載格式（`1.mp3` / `2.mp4`）、輸入 YouTube 網址與自訂儲存資料夾名稱（留空則預設以播放清單名稱建立資料夾）。支援自動編號（`%(autonumber)04d`）、封面嵌入（`--embed-thumbnail`）、中繼資料寫入（`--add-metadata`）及繁體中文優先語言參數。 |
| `install.cmd` | **安裝／捷徑建立腳本**：在執行時動態產生綁定當前路徑（`%~dp0`）的 `YTDownloader.cmd` 並複製到使用者桌面（`%userprofile%\desktop\YTDownloader.cmd`），提供「執行（Run）」與「移除（UnInstall）」選項。 |

---

## 從原始碼手動部署（進階使用者）

若您想直接使用本儲存庫的 `.cmd` 腳本，請自行準備以下依賴並依目錄結構擺放：

1. **yt-dlp**：下載 Windows 版 `yt-dlp.exe`，將其**重新命名為 `ytdlp.exe`** 並放在與 `ytdlp.cmd` 相同的目錄下。
2. **FFmpeg**：下載 Windows 版 FFmpeg（含 `ffmpeg.exe`、`ffprobe.exe`），放置在同目錄下的 `ffmpeg\bin\` 資料夾內。

預期的目錄結構如下：

```text
YTDownloader/
├── install.cmd
├── ytdlp.cmd
├── ytdlp.exe          (請自行下載 yt-dlp.exe 並改名)
└── ffmpeg/
    └── bin/
        ├── ffmpeg.exe (請自行下載並放置)
        └── ffprobe.exe
```

準備完成後，直接執行 `ytdlp.cmd` 或透過 `install.cmd` 建立桌面啟動器即可使用。

---

## 版本演進紀錄

| 版本 | 發布日期 | 內建 yt-dlp 版本 | 主要變更內容 |
| --- | --- | --- | --- |
| **V6.0** | 2026-02-22 | `2026.02.04` | • 啟動時自動執行 `ytdlp.exe -U` 更新至最新版<br>• 輸出檔名加入 4 位數自動編號（`%(autonumber)04d - %(title)s`）<br>• 加入 `--extractor-args "youtube:lang=zh-TW,zh-Hant,zh,en"` 語系參數<br>• 統一使用雙引號包覆 `%~dp0` 路徑，修正路徑含空白字元時的相容性問題 |
| **V4.0** | 2025-06-16 | `2025.06.09` | • 腳本與 V3 相同，更新內建 `ytdlp.exe` 至 `2025.06.09` |
| **V3.0** | 2025-04-26 | `2025.03.31` | • 移除寫死的 `C:\ytdlp\` 路徑，改用 `%~dp0` 支援任意資料夾可攜式部署<br>• 改由 `install.cmd` 動態產生桌面啟動器 `YTDownloader.cmd` |
| **V2.0** | 2024-09-22 | `2024.08.06` | • 初始發布版本（預設安裝於 `C:\ytdlp\`），支援 MP3（192k / 320k / 自訂音質）與 MP4 下載、封面與中繼資料嵌入 |

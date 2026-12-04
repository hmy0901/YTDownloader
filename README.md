# YTDownloader

一個輕量級、免安裝、單一執行檔的 Windows 圖形介面（GUI）YouTube 下載工具，自 **V7.0** 起全面以 **Rust + eframe (egui)** 重構，並由 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 與 [FFmpeg](https://ffmpeg.org/) 提供核心下載與轉檔支援。

---

## 快速開始（推薦：下載 Release 單一執行檔）

自 V7.0 起，您不再需要下載上百 MB 的壓縮包：

1. 前往 **[Releases 頁面](https://github.com/hmy0901/YTDownloader/releases)** 下載最新版的輕量級 `YTDownloader.exe`（僅約 4.7 MB，內嵌專屬應用程式圖示）。
2. 將 `YTDownloader.exe` 放在任意資料夾後直接雙擊執行（無黑框、免安裝；**V7.1 起啟動時會自動請求系統管理員權限（UAC）**，確保可順利在任意路徑寫入與更新 `ytdlp.exe` 及 `ffmpeg`）。
3. **自動初始化環境**：首次啟動若偵測到同目錄缺少 `ytdlp.exe` 或 `ffmpeg\bin\ffmpeg.exe`，程式會自動顯示進度條並透過 HTTPS（`rustls`）從 GitHub 官方直連下載：
   - `yt-dlp/yt-dlp` 官方最新 `yt-dlp.exe`（存為同目錄 `ytdlp.exe`）
   - `BtbN/FFmpeg-Builds` 官方 Windows 64-bit GPL 壓縮包（自動提取 `ffmpeg.exe` 與 `ffprobe.exe` 至 `ffmpeg\bin\`）
4. 如需桌面捷徑，可直接點擊介面右上角的 **「建立桌面捷徑」** 按鈕。

---

## V7.0 Rust GUI 核心功能

- **繁體中文原生介面**：內建載入 Windows 微軟正黑體（`msjh.ttc`），無中文亂碼或方塊字問題。
- **多模式下載**：
  - **MP3 音訊**：支援 `192k`、`320k` 或自訂位元率，自動嵌入封面與中繼資料。
  - **MP4 影音封裝**：下載並封裝為 `.mp4`，自動嵌入封面與中繼資料。
  - **純下載最高畫質（不轉檔）**：使用 `-f "bv*+ba/b"` 保留原始最佳畫質串流。
  - **僅下載字幕（`.srt`）**：自動抓取繁體中文／中文／英文官方或自動字幕並轉換為 `.srt`。
- **批次與容錯設計**：
  - 支援多行網址貼上（完整保留 `&`、`!` 等特殊字元不截斷）。
  - 預設輸出至 `%USERPROFILE%\Downloads\YTDownloader`，單一影片不會產生 `NA` 資料夾，並自動啟用 `--windows-filenames` 與檔名長度保護。
  - 內建「斷線續傳」、「略過播放清單錯誤影片」、「4 位數自動編號（`0001 - 標題`）」開關。
- **Cookies 驗證支援**：自動偵測同目錄 `cookies.txt`，或選擇從 Chrome / Edge / Firefox 瀏覽器讀取 Cookies，或手動指定檔案。
- **即時進度與日誌**：背景執行 `ytdlp.exe`（隱藏 CMD 黑窗），即時解析百分比進度條與輸出詳細日誌。
- **一鍵檢查更新**：點擊介面內的 **「檢查更新 ytdlp.exe」** 即可執行 `ytdlp.exe -U`。

---

## 目錄結構規範

程式會以 `YTDownloader.exe` 所在目錄為基準管理依賴元件：

```text
YTDownloader/
├── YTDownloader.exe   (主程式)
├── cookies.txt        (選填，若存在將自動套用)
├── ytdlp.exe          (啟動時自動下載)
└── ffmpeg/
    └── bin/
        ├── ffmpeg.exe (啟動時自動下載解壓)
        └── ffprobe.exe
```

> [!NOTE]
> 舊版批次腳本（`install.cmd`、`ytdlp.cmd`）已封存於本儲存庫的 [`legacy/`](legacy/) 資料夾中。

---

## 從原始碼自行編譯

需要 Rust 工具鏈（建議 Windows GNU/LLVM 或 MSVC 環境）：

```powershell
cargo build --release
```

編譯完成後的單一執行檔位於 `target/release/YTDownloader.exe`。

---

## 版本演進紀錄

| 版本 | 發布日期 | 架構 / 核心 | 主要變更內容 |
| --- | --- | --- | --- |
| **V7.1** | 2026-12-04 | Rust (`eframe` + `rustls`) | • 啟用 `ureq` `rustls` TLS 後端，修復 GitHub HTTPS 自動下載失敗問題<br>• 優化介面重繪節流（僅於收到背景訊息或忙碌時節流重繪），消除畫面閃爍與初始化失敗自動重試<br>• 設計並嵌入多尺寸應用程式圖示（`assets/icon.ico`、`icon.png`）至執行檔資源與視窗／工作列<br>• 透過 `build.rs` 嵌入 Windows UAC Manifest（`requireAdministrator`），啟動自動提權確保寫入權限 |
| **V7.0** | 2026-12-04 | Rust (`eframe`) GUI | • 全面重寫為純 Rust 單一執行檔 GUI，移除對 `.cmd` 腳本的依賴<br>• 內建從 GitHub 官方自動下載 `ytdlp.exe` 與 `ffmpeg` 初始化機制<br>• 新增最高畫質不轉檔、僅下載 `.srt` 字幕、瀏覽器／檔案 Cookies 支援、即時進度條與桌面捷徑建立按鈕 |
| **V6.0** | 2026-02-22 | Batch + `yt-dlp 2026.02.04` | • 啟動自動 `ytdlp.exe -U`、輸出 4 位數自動編號、繁中語系參數與雙引號路徑修正 |
| **V4.0** | 2025-06-16 | Batch + `yt-dlp 2025.06.09` | • 更新內建 `ytdlp.exe` 至 `2025.06.09` |
| **V3.0** | 2025-04-26 | Batch + `yt-dlp 2025.03.31` | • 改用 `%~dp0` 可攜式路徑並由 `install.cmd` 動態產生桌面啟動器 |
| **V2.0** | 2024-09-22 | Batch + `yt-dlp 2024.08.06` | • 初始發布版本（`C:\ytdlp\`），支援 MP3 / MP4 下載與封面中繼資料嵌入 |

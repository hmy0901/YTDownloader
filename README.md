# YTDownloader

<p align="center">
  <img src="assets/icon.png" alt="YTDownloader Icon" width="128" height="128">
</p>

<p align="center">
  <strong>輕量級、免安裝、單一執行檔的 Windows 圖形介面 YouTube 下載工具</strong><br>
  <sub>A lightweight, portable, single-executable Windows GUI YouTube downloader built with Rust (eframe/wgpu), yt-dlp, and FFmpeg.</sub>
</p>

---

## 專案簡介

**YTDownloader** 是一個專為 Windows 設計的輕量級 YouTube 影音與字幕下載工具。專案最初由幾個 Windows 批次腳本（`.cmd`）起步，歷經 V2～V6 的演進後，自 **V7.0** 起全面重構為純 **Rust + eframe (egui)** 單一執行檔桌面應用程式，並在 **V7.2** 進一步切換至 **`wgpu`（DirectX 12）硬體渲染後端** 與 **Windows 11 系統亮／暗色主題自適應**。

> **English Summary:** YTDownloader is a portable Windows GUI wrapper around `yt-dlp` and `FFmpeg`, rewritten in pure Rust using `eframe` (`wgpu` backend). It requires zero manual environment setup—on first launch, the single `YTDownloader.exe` automatically downloads `yt-dlp` and `FFmpeg` directly from official GitHub Releases, and provides an intuitive Traditional Chinese UI supporting multi-format audio/video extraction, resolution capping, playlist auto-numbering, cookie authentication, and real-time download progress.

---

## V7 Rust GUI 核心特色

- **原生 `wgpu`（DirectX 12）渲染與高刷新率流暢優化**：採用 `wgpu::PresentMode::AutoNoVsync` 與低延遲交換鏈策略（`desired_maximum_frame_latency = 1`），並主動偵測視窗移動／縮放與拖曳滑動事件，讓操作完全匹配 144Hz / 180Hz 等高更新率螢幕，同時保持閒置零重繪不閃爍。
- **Windows 11 亮／暗色主題跟隨**：透過 `eframe` 系統主題整合與 Windows 登錄檔 `AppsUseLightTheme` 雙重偵測自動切換亮暗配色，並可在右上角一鍵切換（跟隨系統／亮色／暗色）。
- **自動環境初始化與一鍵更新**：
  - 啟動時自動檢查同目錄 `ytdlp.exe` 與 `ffmpeg\bin\ffmpeg.exe`，若缺少則透過 `rustls` HTTPS 直連 GitHub 官方發布頁下載與解壓。
  - 內建「檢查更新 `ytdlp.exe`」按鈕（執行 `ytdlp.exe -U`）。
- **起動自動 UAC 提權與專屬圖示**：透過 `build.rs` 嵌入多尺寸應用程式圖示與 Windows `requireAdministrator` Manifest，放置於任何受保護目錄皆可正常初始化與更新依賴。
- **繁體中文介面與完整字型**：啟動自動載入 Windows 系統「微軟正黑體（`msjh.ttc`）」，杜絕方塊字與編碼亂碼。

---

## 快速上手（推薦：下載 Release 單一執行檔）

一般使用者無需安裝任何程式或手動設定環境變數：

1. 前往本專案的 **[Releases 頁面](https://github.com/hmy0901/YTDownloader/releases)** 直接下載最新版的單一執行檔 `YTDownloader.exe`。
2. 將 `YTDownloader.exe` 放至任意資料夾並雙擊執行（跳出 UAC 權限提示時請點選「是」）。
   > [!TIP]
   > 若遇到 Windows SmartScreen 藍色保護警告視窗（因本開源工具未購買商業程式碼簽章憑證），可透過以下任一方式放行：
   > - 在 `YTDownloader.exe` 上按 **右鍵 → 內容 → 勾選底部的「解除封鎖 (Unblock)」→ 確定**；或
   > - 於 SmartScreen 視窗點擊 **「其他資訊」→「仍要執行」**。
3. **首次啟動自動配置**：程式會自動從 GitHub 官方下載：
   - [`yt-dlp/yt-dlp`](https://github.com/yt-dlp/yt-dlp) 最新版 `yt-dlp.exe`（儲存為同目錄 `ytdlp.exe`）
   - [`BtbN/FFmpeg-Builds`](https://github.com/BtbN/FFmpeg-Builds) Windows 64-bit GPL 壓縮包（自動提取 `ffmpeg.exe` 與 `ffprobe.exe` 至 `ffmpeg\bin\`）
4. （選用）點擊介面右上角 **「建立桌面捷徑」**，即可於桌面建立 `YTDownloader.lnk`。

---

## 介面與功能說明

```text
+-------------------------------------------------------------------------------+
| YTDownloader v7.6.0 ● ytdlp.exe 就緒   ● ffmpeg 就緒   [主題] [桌面捷徑] [更新] |
+-------------------------------------------------------------------------------+
| YouTube 網址（支援單一影片、播放清單，可換行輸入多筆）                              |
| [ https://www.youtube.com/watch?v=...                                       ] |
+-------------------------------------------------------------------------------+
| 下載模式與格式                                                                 |
| (●) 音訊下載   ( ) 影音下載   ( ) 僅下載字幕 (.srt)                             |
| 音訊格式: [mp3 v]   音質: [192k v]                                             |
+-------------------------------------------------------------------------------+
| 輸出與進階選項                                                                 |
| 輸出資料夾: [ C:\Users\<Name>\Downloads\YTDownloader       ] [瀏覽...] [開啟]  |
| 子資料夾: [ 留空依播放清單自動分類 ]   Cookies: [ 自動偵測 cookies.txt v ]       |
| 編號與檔名規則: [ 自訂規則... v ]  [✓] 斷線續傳  [✓] 略過錯誤  [ ] 啟用並行下載 |
| [⚙ 設定編號規則...]  目前預覽：EP001_影片標題_2026-12-04_18-09-30.mp3        |
+-------------------------------------------------------------------------------+
| [ 開始下載 ] [ 暫停下載 ] [ 停止下載 ]  [============ 100% 下載完成！ ============] |
| 執行日誌                                                           [清除日誌]  |
| [開始] 共 1 個目標網址，輸出至: ...                                             |
+-------------------------------------------------------------------------------+
```

### 支援模式與自訂選項一覽

| 項目 | 支援選項與說明 |
| --- | --- |
| **網址輸入** | 支援單一影片、播放清單、多行批次網址，原生傳遞參數，完整保留 `&`、`!` 等特殊字元。 |
| **音訊下載** | • **格式（依常用度排序）**：`mp3`、`m4a`、`aac`、`flac`、`wav`、`opus`、`ogg`、`alac`<br>• **音質**：`128k`、`192k`、`256k`、`320k`、`無損 / 最佳 (0)` 或自訂位元率（無損格式 `flac`、`wav`、`alac` 會自動忽略固定 kbps 位元率參數）<br>• 僅對支援封面的格式（`mp3`、`m4a`、`flac`、`opus`）自動嵌入縮圖封面。 |
| **影音下載** | • **封裝容器（依常用度排序）**：`mp4`、`mkv`、`webm`、`mov`、`avi`、`flv`（`mov`/`avi`/`flv` 自動優先選取相容的 H.264/AAC 串流並透過 `--remux-video` 封裝）<br>• **畫質上限**：`最高畫質 (不限)`、`2160p (4K)`、`1440p (2K)`、`1080p`、`720p`、`480p`<br>• 僅對支援封面的容器（`mp4`、`mkv`）自動嵌入縮圖封面。 |
| **僅下載字幕** | 自動下載 `zh-TW,zh-Hant,zh,en` 官方或自動產生字幕，並透過 FFmpeg 轉換為 `.srt` 格式。 |
| **編號與檔名規則** | 提供 6 種常用快速選項（`4 位數序號`、`3 位數序號`、`2 位數序號`、`清單原始順序 playlist_index`、`發布日期前綴 YYYYMMDD`、`無編號`）與 **「自訂規則...」**。選擇自訂規則後點擊 **「⚙ 設定編號規則...」** 開啟獨立積木式設定視窗：<br>• 自由新增與上下調整順序：`+ 編號序號`（下載順序／清單順序、1～6 位數、可切換是否補 0、起始編號）、`+ 日期`（上傳日期／下載當天日期，支援 `YYYY/MM/DD` 自動安全轉連字號或 `YYYY-MM-DD` / `YYYYMMDD` 等）、`+ 時間`（`HH-MM` / `HH-MM-SS` / `HHMM` / `HHMMSS`）、`+ 影片標題`、`+ 自訂文字`（自動過濾 Windows 非法字元）。<br>• 視窗底部即時顯示 `yt-dlp` 模板與模擬輸出檔名預覽。 |
| **檔名與路徑安全** | 預設輸出至 `%USERPROFILE%\Downloads\YTDownloader`。採用 `-P`（純實體根目錄）與 `-o`（`%(playlist_title\|.)s\<檔名模板>` 或 `<自訂子資料夾>\<檔名模板>`）搭配反斜線分工：播放清單自動建立 `<播放清單名稱>\` 實體資料夾，單一影片自動退回 `.` 並存於根目錄（不產生 `NA` 資料夾）；全面啟用 `--windows-filenames` 與 `--trim-filenames 180` 防止非法字元與超長路徑。 |
| **下載控制與並行** | • **獨立清單編號**：多行網址會自動拆分為各自獨立的 `ytdlp.exe` 任務，無論循序或並行模式，每個播放清單的 `autonumber` 皆獨立從起始編號重新計算。<br>• **可選用並行下載**：預設關閉（循序穩定下載）；勾選「啟用並行下載」後可設定最大並行數（`2～5`，預設 `3`），日誌自動標記 `[任務 #1]`、`[任務 #2]`。<br>• **全體暫停／停止**：支援即時 **「暫停下載／繼續下載」**（對所有進行中行程呼叫 `NtSuspendProcess`/`NtResumeProcess`）及 **「停止下載」**（取消排隊並對所有活動行程呼叫 `taskkill /F /T`）。 |
| **Cookies 驗證** | 自動偵測同目錄 `cookies.txt`，或選擇從 **Chrome / Edge / Firefox** 讀取，亦可手動選取自訂 `.txt` 檔。 |

---

## 目錄結構

```text
YTDownloader/
├── assets/
│   ├── icon.ico           # 多尺寸 Windows 應用程式圖示 (16/32/48/256)
│   └── icon.png           # 視窗／文件圖示
├── legacy/
│   ├── install.cmd        # 舊版批次安裝腳本封存
│   └── ytdlp.cmd          # 舊版批次下載腳本封存
├── src/
│   ├── main.rs            # 程式進入點、wgpu 渲染配置、系統主題偵測與中文字型載入
│   ├── app.rs             # eframe/egui GUI 介面狀態機、事件驅動重繪與主題切換
│   ├── downloader.rs      # yt-dlp 參數組裝、子程序管理與即時進度解析
│   └── env_setup.rs       # GitHub 官方直連初始化、zip 解壓、更新與桌面捷徑建立
├── build.rs               # 透過 winresource 嵌入 .ico 與 UAC requireAdministrator Manifest
├── Cargo.toml             # Rust 套件相依與 Release 最佳化設定
└── README.md
```

執行時（位於 `YTDownloader.exe` 同層目錄）：

```text
<執行目錄>/
├── YTDownloader.exe       # 單一主程式
├── cookies.txt            # (選填) 存在時自動載入
├── ytdlp.exe              # 啟動時自動下載
└── ffmpeg/
    └── bin/
        ├── ffmpeg.exe     # 啟動時自動下載解壓
        └── ffprobe.exe
```

---

## 從原始碼手動編譯

### 環境需求
- [Rust 工具鏈](https://www.rust-lang.org/)（Windows 建議 `x86_64-pc-windows-msvc` 或 `x86_64-pc-windows-gnullvm` 搭配 LLVM-MinGW `windres`）

### 編譯與測試指令

```powershell
# 執行單元測試
cargo test

# 編譯 Release 單一執行檔
cargo build --release
```

編譯產物將輸出於 `target\release\YTDownloader.exe`。

---

## 版本演進歷程

| 版本 | 發布日期 | 核心架構 | 主要更新重點 |
| --- | --- | --- | --- |
| **V7.6** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 全面 UI 視覺美化：Windows 11 風格亮／暗雙主題精修色票（暗色 `#181A1F`/`#21242B`、亮色 `#F4F6F9`/`#FFFFFF`，品牌珊瑚紅強調色）與統一圓角／間距<br>• 卡片式分區（來源網址／下載模式／輸出與調度／執行控制）、頂部工具列與圓角狀態膠囊（ytdlp.exe／ffmpeg 就緒、初始化中、缺少）<br>• 分段切換按鈕、語意化行動按鈕（開始＝紅色主按鈕、暫停／繼續＝琥珀／藍、停止＝紅框）、圓角加高平滑進度條<br>• 終端機風格等寬日誌依前綴自動著色；模組化編號設定視窗同步套用卡片式風格。核心下載邏輯與高刷新率／零閃爍機制維持不變 |
| **V7.5** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 多行網址一律拆分為各自獨立的 `ytdlp.exe` 任務，徹底解決跨播放清單 `autonumber` 累加問題（循序與並行皆獨立從起始值編號）<br>• 新增可選用的 **「啟用並行下載」**（預設關閉；勾選後可調最大並行數 `2～5`，日誌加上 `[任務 #N]` 前綴）<br>• 升級全體 PID 集合管理，支援一鍵暫停／繼續與終止所有進行中及排隊中的下載任務 |
| **V7.4.3** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 修正 `-P` 與 `-o` 職責分工：`-P` 僅傳遞純實體根目錄，將播放清單子資料夾（`%(playlist_title\|.)s\<檔名>`）與自訂子資料夾放回 `-o` 以反斜線連接，徹底解決 `%(playlist_title#)s` 字面資料夾與單一影片跳至磁碟根目錄的問題 |
| **V7.4.2** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 改用 `yt-dlp` `-P`（`--paths`）與 `-o` 分離路徑與純檔名模板，徹底修復播放清單未建立實體資料夾的問題（單一影片亦不產生 `NA` 資料夾）<br>• 新增下載中的 **「暫停下載／繼續下載」**（Win32 `NtSuspendProcess`/`NtResumeProcess`）與 **「停止下載」**（`taskkill /F /T` 終止子行程樹）控制按鈕 |
| **V7.4.1** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 模組化積木卡片新增「啟用／停用」勾選框（停用時變灰並自動略過模板組合與預覽）<br>• 將移除按鈕缺字 `✕` 替換為紅色標準 ASCII `X` 按鈕 |
| **V7.4** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 啟用 `wgpu::PresentMode::AutoNoVsync` 與視窗移動／縮放事件偵測，完美匹配 144Hz/180Hz 高刷新率螢幕拖曳流暢度<br>• 推出 **「模組化檔名與編號規則設定」** 獨立浮動視窗，支援積木式增減與上下排序（編號序號／補零切換、上傳或當天日期、時間、影片標題、自訂文字過濾非法字元）與即時檔名預覽 |
| **V7.3** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 編號規則升級為快速選單 +「自訂規則...」輸入框與即時檔名預覽（含 `--autonumber-start`）<br>• 補齊常用音訊格式（`mp3/m4a/aac/flac/wav/opus/ogg/alac`）與影音容器（`mp4/mkv/webm/mov/avi/flv`），無損自動略過 kbps 並嚴格區分封面嵌入支援<br>• 補齊 Windows PE 版本與廠商中繼資料（`ProductName`、`FileDescription`、`OriginalFilename`、`CompanyName`）降低 SmartScreen 誤判風險 |
| **V7.2** | 2026-12-04 | Rust (`eframe` + `wgpu`) | • 切換至 `wgpu`（DirectX 12）後端並優化重繪邏輯，徹底根治 Win11 畫面閃爍<br>• 支援跟隨 Windows 11 系統亮／暗色主題與手動切換按鈕<br>• 擴充自動編號位數（2～5 位）與起始值、多種音訊格式（mp3/m4a/flac/wav/opus）與音質、影音封裝格式（mp4/mkv/webm）與畫質上限（4K/2K/1080p/720p/480p） |
| **V7.1** | 2026-12-04 | Rust (`eframe` + `rustls`) | • 啟用 `ureq` `rustls` TLS 後端修復 HTTPS 下載、節流重繪、嵌入專屬應用程式圖示與自動 UAC 提權 Manifest |
| **V7.0** | 2026-12-04 | Rust (`eframe`) | • 全面重構為純 Rust 單一執行檔 GUI，內建 GitHub 官方直連自動下載 `ytdlp.exe` 與 `ffmpeg`、桌面捷徑建立、Cookies 與字幕下載支援 |
| **V6.0** | 2026-02-22 | Batch + `yt-dlp 2026.02.04` | • 啟動自動 `ytdlp.exe -U`、輸出 4 位數自動編號、繁中語系參數與雙引號路徑修正 |
| **V4.0** | 2025-06-16 | Batch + `yt-dlp 2025.06.09` | • 更新內建 `ytdlp.exe` 至 `2025.06.09` |
| **V3.0** | 2025-04-26 | Batch + `yt-dlp 2025.03.31` | • 改用 `%~dp0` 可攜式路徑並由 `install.cmd` 動態產生桌面啟動器 |
| **V2.0** | 2024-09-22 | Batch + `yt-dlp 2024.08.06` | • 初始發布版本（`C:\ytdlp\`），支援 MP3 / MP4 下載與封面中繼資料嵌入 |

---

## 合規與版權免責聲明

- 本工具僅作為 `yt-dlp` 與 `FFmpeg` 的本機圖形介面操作輔助工具，**僅供個人合法授權備份、學術研究或無版權／創用 CC（Creative Commons）影音內容下載使用**。
- 請務必遵守 YouTube 服務條款及您所在地區的著作權相關法規；切勿將本工具用於未經授權的版權內容散佈或任何商業侵權用途。使用者需自行承擔使用本軟體所產生之一切法律責任。
- 第三方組件版權分屬原專案所有：[yt-dlp](https://github.com/yt-dlp/yt-dlp)（Unlicense）、[FFmpeg](https://ffmpeg.org/)（GPL/LGPL）。

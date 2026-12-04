use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;

use crate::downloader::{
    start_download, AudioQuality, CookieSource, DownloadConfig, DownloadMode,
};
use crate::env_setup::{
    check_env, create_desktop_shortcut, default_download_dir, get_base_dir,
    initialize_environment, update_ytdlp, WorkerMsg,
};

pub struct YtDownloaderApp {
    base_dir: PathBuf,
    ytdlp_ok: bool,
    ffmpeg_ok: bool,

    env_busy: bool,
    env_label: String,
    env_progress: f32,

    update_busy: bool,
    download_busy: bool,
    download_progress: f32,
    download_status: String,

    urls_text: String,
    output_dir: PathBuf,
    custom_subfolder: String,
    mode: DownloadMode,
    audio_quality: AudioQuality,
    custom_bitrate: String,
    cookie_source: CookieSource,
    custom_cookie_file: Option<PathBuf>,
    auto_number: bool,
    continue_dl: bool,
    ignore_errors: bool,

    logs: Vec<String>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl YtDownloaderApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let base_dir = get_base_dir();
        let (ytdlp_ok, ffmpeg_ok) = check_env(&base_dir);
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            base_dir: base_dir.clone(),
            ytdlp_ok,
            ffmpeg_ok,
            env_busy: false,
            env_label: String::new(),
            env_progress: 0.0,
            update_busy: false,
            download_busy: false,
            download_progress: 0.0,
            download_status: "待機中".to_string(),
            urls_text: String::new(),
            output_dir: default_download_dir(),
            custom_subfolder: String::new(),
            mode: DownloadMode::Mp3,
            audio_quality: AudioQuality::K192,
            custom_bitrate: "256".to_string(),
            cookie_source: CookieSource::AutoLocal,
            custom_cookie_file: None,
            auto_number: true,
            continue_dl: true,
            ignore_errors: true,
            logs: vec![format!("工作目錄: {}", base_dir.display())],
            tx,
            rx,
        };

        if !ytdlp_ok || !ffmpeg_ok {
            app.logs.push(
                "[提示] 偵測到缺少 ytdlp.exe 或 ffmpeg，正在自動從 GitHub 官方下載初始化..."
                    .to_string(),
            );
            app.trigger_env_init();
        } else {
            app.logs
                .push("[就緒] 已偵測到 ytdlp.exe 與 ffmpeg，環境完整。".to_string());
        }

        app
    }

    fn trigger_env_init(&mut self) {
        if self.env_busy {
            return;
        }
        self.env_busy = true;
        self.env_progress = 0.0;
        self.env_label = "正在檢查與下載必要元件...".to_string();
        initialize_environment(self.base_dir.clone(), self.tx.clone());
    }

    fn poll_worker_messages(&mut self, ctx: &egui::Context) {
        let mut received = false;
        while let Ok(msg) = self.rx.try_recv() {
            received = true;
            match msg {
                WorkerMsg::Log(line) => {
                    self.logs.push(line);
                    if self.logs.len() > 2000 {
                        let excess = self.logs.len() - 2000;
                        self.logs.drain(0..excess);
                    }
                }
                WorkerMsg::EnvProgress { label, progress } => {
                    self.env_label = label;
                    self.env_progress = progress;
                }
                WorkerMsg::EnvFinished {
                    ok,
                    ytdlp_ok,
                    ffmpeg_ok,
                } => {
                    self.env_busy = false;
                    self.ytdlp_ok = ytdlp_ok;
                    self.ffmpeg_ok = ffmpeg_ok;
                    self.env_progress = if ok { 1.0 } else { 0.0 };
                    self.env_label = if ok {
                        "環境初始化完成！".to_string()
                    } else {
                        "部分元件初始化失敗，請查看下方日誌。".to_string()
                    };
                }
                WorkerMsg::DownloadProgress(p) => {
                    self.download_progress = p;
                }
                WorkerMsg::DownloadStatus(s) => {
                    self.download_status = s;
                }
                WorkerMsg::DownloadFinished(_ok) => {
                    self.download_busy = false;
                }
                WorkerMsg::UpdateFinished(ok) => {
                    self.update_busy = false;
                    if ok {
                        self.logs.push("[更新] ytdlp.exe 更新檢查完成。".to_string());
                    } else {
                        self.logs.push("[更新] ytdlp.exe 更新失敗或已中斷。".to_string());
                    }
                }
            }
        }
        if received || self.env_busy || self.download_busy || self.update_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
}

impl eframe::App for YtDownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker_messages(ctx);

        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("YTDownloader v7.0");
                ui.add_space(12.0);

                let yt_color = if self.ytdlp_ok {
                    egui::Color32::from_rgb(46, 160, 67)
                } else {
                    egui::Color32::from_rgb(218, 54, 51)
                };
                ui.colored_label(
                    yt_color,
                    if self.ytdlp_ok {
                        "● ytdlp.exe 就緒"
                    } else {
                        "● 缺少 ytdlp.exe"
                    },
                );

                let ff_color = if self.ffmpeg_ok {
                    egui::Color32::from_rgb(46, 160, 67)
                } else {
                    egui::Color32::from_rgb(218, 54, 51)
                };
                ui.colored_label(
                    ff_color,
                    if self.ffmpeg_ok {
                        "● ffmpeg 就緒"
                    } else {
                        "● 缺少 ffmpeg"
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("建立桌面捷徑").clicked() {
                        match create_desktop_shortcut() {
                            Ok(lnk) => self.logs.push(format!(
                                "[捷徑] 已建立桌面捷徑: {}",
                                lnk.display()
                            )),
                            Err(e) => self.logs.push(format!("[錯誤] {e}")),
                        }
                    }

                    let can_update = self.ytdlp_ok && !self.update_busy && !self.env_busy;
                    if ui
                        .add_enabled(
                            can_update,
                            egui::Button::new(if self.update_busy {
                                "更新中..."
                            } else {
                                "檢查更新 ytdlp.exe"
                            }),
                        )
                        .clicked()
                    {
                        self.update_busy = true;
                        update_ytdlp(self.base_dir.clone(), self.tx.clone());
                    }

                    if (!self.ytdlp_ok || !self.ffmpeg_ok) && !self.env_busy {
                        if ui.button("補齊環境元件").clicked() {
                            self.trigger_env_init();
                        }
                    }
                });
            });

            if self.env_busy || !self.env_label.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(&self.env_label);
                    if self.env_busy {
                        ui.add(
                            egui::ProgressBar::new(self.env_progress)
                                .show_percentage()
                                .animate(true),
                        );
                    }
                });
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // 1. URL input
            ui.label(egui::RichText::new("YouTube 網址（支援單一影片、播放清單，可換行輸入多筆）").strong());
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.urls_text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("請貼上 YouTube 影片或播放清單網址..."),
            );

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            // 2. Mode selection
            ui.label(egui::RichText::new("下載模式").strong());
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.mode, DownloadMode::Mp3, "MP3 音訊");
                ui.radio_value(&mut self.mode, DownloadMode::Mp4, "MP4 影音封裝");
                ui.radio_value(
                    &mut self.mode,
                    DownloadMode::BestQuality,
                    "純下載最高畫質 (不轉檔)",
                );
                ui.radio_value(
                    &mut self.mode,
                    DownloadMode::SubtitlesOnly,
                    "僅下載字幕 (.srt)",
                );
            });

            if self.mode == DownloadMode::Mp3 {
                ui.horizontal(|ui| {
                    ui.label("MP3 音質:");
                    ui.radio_value(&mut self.audio_quality, AudioQuality::K192, "192k");
                    ui.radio_value(&mut self.audio_quality, AudioQuality::K320, "320k");
                    ui.radio_value(&mut self.audio_quality, AudioQuality::Custom, "自訂:");
                    if self.audio_quality == AudioQuality::Custom {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_bitrate)
                                .desired_width(60.0),
                        );
                        ui.label("K");
                    }
                });
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            // 3. Output folder & options
            ui.label(egui::RichText::new("輸出與進階選項").strong());
            ui.horizontal(|ui| {
                ui.label("輸出資料夾:");
                let mut out_str = self.output_dir.to_string_lossy().to_string();
                if ui
                    .add(egui::TextEdit::singleline(&mut out_str).desired_width(360.0))
                    .changed()
                {
                    self.output_dir = PathBuf::from(out_str);
                }
                if ui.button("瀏覽...").clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_directory(&self.output_dir)
                        .pick_folder()
                    {
                        self.output_dir = folder;
                    }
                }
                if ui.button("開啟資料夾").clicked() {
                    let _ = std::fs::create_dir_all(&self.output_dir);
                    let _ = Command::new("explorer").arg(&self.output_dir).spawn();
                }
            });

            ui.horizontal(|ui| {
                ui.label("自訂子資料夾 (選填):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.custom_subfolder)
                        .desired_width(200.0)
                        .hint_text("留空則依播放清單自動分類"),
                );

                ui.add_space(12.0);
                ui.label("Cookies:");
                egui::ComboBox::from_id_salt("cookie_combo")
                    .selected_text(match self.cookie_source {
                        CookieSource::AutoLocal => "自動偵測 cookies.txt",
                        CookieSource::None => "不使用",
                        CookieSource::Chrome => "Chrome 瀏覽器",
                        CookieSource::Edge => "Edge 瀏覽器",
                        CookieSource::Firefox => "Firefox 瀏覽器",
                        CookieSource::CustomFile => "指定 cookies.txt",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.cookie_source,
                            CookieSource::AutoLocal,
                            "自動偵測 cookies.txt",
                        );
                        ui.selectable_value(&mut self.cookie_source, CookieSource::None, "不使用");
                        ui.selectable_value(
                            &mut self.cookie_source,
                            CookieSource::Chrome,
                            "Chrome 瀏覽器",
                        );
                        ui.selectable_value(
                            &mut self.cookie_source,
                            CookieSource::Edge,
                            "Edge 瀏覽器",
                        );
                        ui.selectable_value(
                            &mut self.cookie_source,
                            CookieSource::Firefox,
                            "Firefox 瀏覽器",
                        );
                        ui.selectable_value(
                            &mut self.cookie_source,
                            CookieSource::CustomFile,
                            "指定 cookies.txt",
                        );
                    });

                if self.cookie_source == CookieSource::CustomFile {
                    if ui.button("選擇檔案...").clicked() {
                        if let Some(file) = rfd::FileDialog::new()
                            .add_filter("Cookies", &["txt"])
                            .pick_file()
                        {
                            self.custom_cookie_file = Some(file);
                        }
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.auto_number, "自動編號 (0001 - 標題)");
                ui.checkbox(&mut self.continue_dl, "斷線續傳");
                ui.checkbox(&mut self.ignore_errors, "略過清單錯誤影片");
            });

            ui.add_space(8.0);

            // 4. Download trigger & progress bar
            ui.horizontal(|ui| {
                let can_download =
                    self.ytdlp_ok && self.ffmpeg_ok && !self.download_busy && !self.env_busy;
                let btn = egui::Button::new(
                    egui::RichText::new(if self.download_busy {
                        "下載進行中..."
                    } else {
                        "開始下載"
                    })
                    .size(15.0)
                    .strong(),
                )
                .min_size(egui::vec2(130.0, 32.0));

                if ui.add_enabled(can_download, btn).clicked() {
                    self.download_busy = true;
                    self.download_progress = 0.0;
                    self.download_status = "準備下載...".to_string();

                    let cfg = DownloadConfig {
                        base_dir: self.base_dir.clone(),
                        urls_text: self.urls_text.clone(),
                        output_dir: self.output_dir.clone(),
                        custom_subfolder: self.custom_subfolder.clone(),
                        mode: self.mode,
                        audio_quality: self.audio_quality,
                        custom_bitrate: self.custom_bitrate.clone(),
                        cookie_source: self.cookie_source,
                        custom_cookie_file: self.custom_cookie_file.clone(),
                        auto_number: self.auto_number,
                        continue_dl: self.continue_dl,
                        ignore_errors: self.ignore_errors,
                    };
                    start_download(cfg, self.tx.clone());
                }

                ui.add_space(8.0);
                ui.add(
                    egui::ProgressBar::new(self.download_progress)
                        .show_percentage()
                        .text(&self.download_status),
                );
            });

            ui.add_space(8.0);
            ui.separator();

            // 5. Log output
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("執行日誌").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("清除日誌").clicked() {
                        self.logs.clear();
                    }
                });
            });

            egui::Frame::dark_canvas(ui.style()).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(line).monospace().size(12.0),
                                )
                                .wrap(),
                            );
                        }
                    });
            });
        });
    }
}

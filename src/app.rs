use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::downloader::{
    compile_modular_template, default_modular_blocks, preview_filename, resume_all_processes,
    sanitize_windows_text, start_download, stop_all_processes, suspend_all_processes, AudioFormat,
    AudioQuality, CookieSource, DateFormat, DateSource, DownloadConfig, DownloadMode, NamingBlock,
    NamingBlockItem, NamingRulePreset, NumberSeqSource, TimeFormat, TimeSource, VideoContainer,
    VideoResolution,
};
use crate::env_setup::{
    check_env, create_desktop_shortcut, default_download_dir, get_base_dir,
    initialize_environment, update_ytdlp, WorkerMsg,
};
use crate::is_windows_light_theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    fn next(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }

    fn button_label(self) -> &'static str {
        match self {
            ThemeMode::System => "主題: 跟隨系統",
            ThemeMode::Light => "主題: 亮色",
            ThemeMode::Dark => "主題: 暗色",
        }
    }
}

pub struct YtDownloaderApp {
    base_dir: PathBuf,
    ytdlp_ok: bool,
    ffmpeg_ok: bool,

    env_busy: bool,
    env_label: String,
    env_progress: f32,

    update_busy: bool,
    download_busy: bool,
    download_paused: bool,
    has_active_process: bool,
    active_pids: Arc<Mutex<HashSet<u32>>>,
    paused_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    download_progress: f32,
    download_status: String,

    theme_mode: ThemeMode,
    last_applied_dark: Option<bool>,
    last_theme_check: Instant,

    last_outer_rect: Option<egui::Rect>,
    last_inner_rect: Option<egui::Rect>,

    urls_text: String,
    output_dir: PathBuf,
    custom_subfolder: String,
    mode: DownloadMode,
    audio_format: AudioFormat,
    audio_quality: AudioQuality,
    custom_bitrate: String,
    video_container: VideoContainer,
    video_resolution: VideoResolution,
    cookie_source: CookieSource,
    custom_cookie_file: Option<PathBuf>,
    naming_preset: NamingRulePreset,
    modular_blocks: Vec<NamingBlockItem>,
    modular_editor_open: bool,
    autonumber_start: u32,
    continue_dl: bool,
    ignore_errors: bool,
    concurrent_downloads: bool,
    max_concurrent: usize,

    logs: Vec<String>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl YtDownloaderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let base_dir = get_base_dir();
        let (ytdlp_ok, ffmpeg_ok) = check_env(&base_dir);
        let (tx, rx) = mpsc::channel();

        let initial_dark = Self::resolve_system_dark(&cc.egui_ctx);
        Self::apply_visuals_if_needed(&cc.egui_ctx, None, initial_dark);

        let mut app = Self {
            base_dir: base_dir.clone(),
            ytdlp_ok,
            ffmpeg_ok,
            env_busy: false,
            env_label: String::new(),
            env_progress: 0.0,
            update_busy: false,
            download_busy: false,
            download_paused: false,
            has_active_process: false,
            active_pids: Arc::new(Mutex::new(HashSet::new())),
            paused_flag: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            download_progress: 0.0,
            download_status: "待機中".to_string(),
            theme_mode: ThemeMode::System,
            last_applied_dark: Some(initial_dark),
            last_theme_check: Instant::now(),
            last_outer_rect: None,
            last_inner_rect: None,
            urls_text: String::new(),
            output_dir: default_download_dir(),
            custom_subfolder: String::new(),
            mode: DownloadMode::Audio,
            audio_format: AudioFormat::Mp3,
            audio_quality: AudioQuality::K192,
            custom_bitrate: "256".to_string(),
            video_container: VideoContainer::Mp4,
            video_resolution: VideoResolution::Best,
            cookie_source: CookieSource::AutoLocal,
            custom_cookie_file: None,
            naming_preset: NamingRulePreset::Autonumber4,
            modular_blocks: default_modular_blocks(),
            modular_editor_open: false,
            autonumber_start: 1,
            continue_dl: true,
            ignore_errors: true,
            concurrent_downloads: false,
            max_concurrent: 3,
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

    fn resolve_system_dark(ctx: &egui::Context) -> bool {
        if let Some(is_light) = is_windows_light_theme() {
            !is_light
        } else {
            ctx.style().visuals.dark_mode
        }
    }

    fn apply_visuals_if_needed(
        ctx: &egui::Context,
        last_applied: Option<bool>,
        target_dark: bool,
    ) -> Option<bool> {
        if last_applied == Some(target_dark) {
            return last_applied;
        }
        ctx.set_visuals(if target_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        Some(target_dark)
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let target_dark = match self.theme_mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => {
                if self.last_theme_check.elapsed() >= Duration::from_secs(2) {
                    self.last_theme_check = Instant::now();
                    Self::resolve_system_dark(ctx)
                } else {
                    self.last_applied_dark.unwrap_or(true)
                }
            }
        };
        self.last_applied_dark =
            Self::apply_visuals_if_needed(ctx, self.last_applied_dark, target_dark);
    }

    fn handle_high_refresh_motion(&mut self, ctx: &egui::Context) {
        let (outer_rect, inner_rect, is_interacting) = ctx.input(|i| {
            (
                i.viewport().outer_rect,
                i.viewport().inner_rect,
                i.pointer.is_decidedly_dragging() || i.raw_scroll_delta != egui::Vec2::ZERO,
            )
        });
        let rect_changed =
            outer_rect != self.last_outer_rect || inner_rect != self.last_inner_rect;
        self.last_outer_rect = outer_rect;
        self.last_inner_rect = inner_rect;

        if rect_changed || is_interacting {
            ctx.request_repaint();
        }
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

    fn build_current_config(&self) -> DownloadConfig {
        DownloadConfig {
            base_dir: self.base_dir.clone(),
            urls_text: self.urls_text.clone(),
            output_dir: self.output_dir.clone(),
            custom_subfolder: self.custom_subfolder.clone(),
            mode: self.mode,
            audio_format: self.audio_format,
            audio_quality: self.audio_quality,
            custom_bitrate: self.custom_bitrate.clone(),
            video_container: self.video_container,
            video_resolution: self.video_resolution,
            cookie_source: self.cookie_source,
            custom_cookie_file: self.custom_cookie_file.clone(),
            naming_preset: self.naming_preset,
            modular_blocks: self.modular_blocks.clone(),
            autonumber_start: self.autonumber_start,
            continue_dl: self.continue_dl,
            ignore_errors: self.ignore_errors,
            concurrent_downloads: self.concurrent_downloads,
            max_concurrent: self.max_concurrent,
        }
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
                WorkerMsg::DownloadStarted => {
                    self.has_active_process = true;
                }
                WorkerMsg::DownloadProgress(p) => {
                    self.download_progress = p;
                }
                WorkerMsg::DownloadStatus(s) => {
                    self.download_status = s;
                }
                WorkerMsg::DownloadFinished { cancelled } => {
                    self.download_busy = false;
                    self.download_paused = false;
                    self.has_active_process = false;
                    self.paused_flag.store(false, Ordering::SeqCst);
                    if cancelled {
                        self.download_status = "已停止".to_string();
                    }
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

        if received {
            ctx.request_repaint();
        } else if self.env_busy || self.download_busy || self.update_busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn show_modular_editor_window(&mut self, ctx: &egui::Context) {
        let mut is_open = self.modular_editor_open;
        let mut close_clicked = false;
        let preview_snapshot = preview_filename(&self.build_current_config());
        let template_snapshot = compile_modular_template(&self.modular_blocks);

        egui::Window::new("模組化檔名與編號規則設定")
            .open(&mut is_open)
            .collapsible(false)
            .resizable(true)
            .default_width(640.0)
            .default_height(480.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("自由增減並排列積木模組順序，組合專屬於您的檔名與編號格式：")
                        .strong(),
                );
                ui.add_space(6.0);

                // Add module buttons row
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ 編號序號").clicked() {
                        self.modular_blocks.push(NamingBlockItem::new(
                            NamingBlock::NumberSeq {
                                source: NumberSeqSource::Autonumber,
                                digits: 3,
                                zero_pad: true,
                            },
                        ));
                    }
                    if ui.button("+ 日期").clicked() {
                        self.modular_blocks.push(NamingBlockItem::new(
                            NamingBlock::Date {
                                source: DateSource::UploadDate,
                                format: DateFormat::DashYmd,
                            },
                        ));
                    }
                    if ui.button("+ 時間").clicked() {
                        self.modular_blocks.push(NamingBlockItem::new(
                            NamingBlock::Time {
                                source: TimeSource::DownloadNow,
                                format: TimeFormat::HhMmSsDash,
                            },
                        ));
                    }
                    if ui.button("+ 影片標題").clicked() {
                        self.modular_blocks
                            .push(NamingBlockItem::new(NamingBlock::Title));
                    }
                    if ui.button("+ 自訂文字").clicked() {
                        self.modular_blocks.push(NamingBlockItem::new(
                            NamingBlock::CustomText("_".to_string()),
                        ));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("重設預設範例").clicked() {
                            self.modular_blocks = default_modular_blocks();
                            self.autonumber_start = 1;
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Reorderable module cards
                let mut move_up_idx: Option<usize> = None;
                let mut move_down_idx: Option<usize> = None;
                let mut remove_idx: Option<usize> = None;
                let total = self.modular_blocks.len();

                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if total == 0 {
                            ui.colored_label(
                                ui.visuals().weak_text_color(),
                                "目前沒有任何模組，請點擊上方「+」按鈕新增模組（空白將預設輸出影片標題）。",
                            );
                        }

                        for (idx, item) in self.modular_blocks.iter_mut().enumerate() {
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    // Enable/Disable checkbox at far left
                                    ui.checkbox(&mut item.enabled, "")
                                        .on_hover_text("啟用 / 停用此模組");

                                    // Order & delete buttons
                                    if ui
                                        .add_enabled(idx > 0, egui::Button::new("▲"))
                                        .on_hover_text("上移")
                                        .clicked()
                                    {
                                        move_up_idx = Some(idx);
                                    }
                                    if ui
                                        .add_enabled(idx + 1 < total, egui::Button::new("▼"))
                                        .on_hover_text("下移")
                                        .clicked()
                                    {
                                        move_down_idx = Some(idx);
                                    }
                                    if ui
                                        .button(
                                            egui::RichText::new("X")
                                                .color(egui::Color32::from_rgb(220, 75, 75))
                                                .strong(),
                                        )
                                        .on_hover_text("移除此模組")
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }

                                    ui.add_space(4.0);
                                    let title_text = format!(
                                        "#{} [{}]",
                                        idx + 1,
                                        item.block.kind_name()
                                    );
                                    if item.enabled {
                                        ui.label(egui::RichText::new(title_text).strong());
                                    } else {
                                        ui.label(
                                            egui::RichText::new(format!("{title_text} (已停用)"))
                                                .weak(),
                                        );
                                    }
                                    ui.add_space(6.0);

                                    ui.add_enabled_ui(item.enabled, |ui| match &mut item.block {
                                        NamingBlock::NumberSeq {
                                            source,
                                            digits,
                                            zero_pad,
                                        } => {
                                            egui::ComboBox::from_id_salt(("num_src", idx))
                                                .selected_text(source.label())
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        source,
                                                        NumberSeqSource::Autonumber,
                                                        NumberSeqSource::Autonumber.label(),
                                                    );
                                                    ui.selectable_value(
                                                        source,
                                                        NumberSeqSource::PlaylistIndex,
                                                        NumberSeqSource::PlaylistIndex.label(),
                                                    );
                                                });

                                            ui.checkbox(zero_pad, "高位數補 0");

                                            if *zero_pad {
                                                ui.label("位數:");
                                                ui.add(
                                                    egui::DragValue::new(digits)
                                                        .range(1..=6)
                                                        .speed(0.2),
                                                );
                                            }

                                            if *source == NumberSeqSource::Autonumber {
                                                ui.label("起始編號:");
                                                ui.add(
                                                    egui::DragValue::new(&mut self.autonumber_start)
                                                        .range(1..=9999)
                                                        .speed(1),
                                                );
                                            }
                                        }
                                        NamingBlock::Date { source, format } => {
                                            egui::ComboBox::from_id_salt(("date_src", idx))
                                                .selected_text(source.label())
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        source,
                                                        DateSource::UploadDate,
                                                        DateSource::UploadDate.label(),
                                                    );
                                                    ui.selectable_value(
                                                        source,
                                                        DateSource::DownloadToday,
                                                        DateSource::DownloadToday.label(),
                                                    );
                                                });

                                            egui::ComboBox::from_id_salt(("date_fmt", idx))
                                                .selected_text(format.label())
                                                .show_ui(ui, |ui| {
                                                    for f in DateFormat::ALL {
                                                        ui.selectable_value(format, f, f.label());
                                                    }
                                                });

                                            if format.is_slash_converted() {
                                                ui.colored_label(
                                                    ui.visuals().warn_fg_color,
                                                    "Windows 檔名禁用 /，自動轉為 -",
                                                );
                                            }
                                        }
                                        NamingBlock::Time { source, format } => {
                                            egui::ComboBox::from_id_salt(("time_src", idx))
                                                .selected_text(source.label())
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        source,
                                                        TimeSource::DownloadNow,
                                                        TimeSource::DownloadNow.label(),
                                                    );
                                                    ui.selectable_value(
                                                        source,
                                                        TimeSource::VideoTimestamp,
                                                        TimeSource::VideoTimestamp.label(),
                                                    );
                                                });

                                            egui::ComboBox::from_id_salt(("time_fmt", idx))
                                                .selected_text(format.label())
                                                .show_ui(ui, |ui| {
                                                    for f in TimeFormat::ALL {
                                                        ui.selectable_value(format, f, f.label());
                                                    }
                                                });
                                        }
                                        NamingBlock::Title => {
                                            ui.colored_label(
                                                ui.visuals().weak_text_color(),
                                                "插入影片原始標題 (%(title)s)",
                                            );
                                        }
                                        NamingBlock::CustomText(text) => {
                                            ui.label("文字:");
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(text)
                                                        .desired_width(140.0)
                                                        .hint_text("例如 EP、_、-、空格"),
                                                )
                                                .changed()
                                            {
                                                *text = sanitize_windows_text(text);
                                            }
                                            ui.colored_label(
                                                ui.visuals().weak_text_color(),
                                                "自動過濾非法字元",
                                            );
                                        }
                                    });
                                });
                            });
                            ui.add_space(3.0);
                        }
                    });

                if let Some(i) = move_up_idx {
                    self.modular_blocks.swap(i, i - 1);
                } else if let Some(i) = move_down_idx {
                    self.modular_blocks.swap(i, i + 1);
                } else if let Some(i) = remove_idx {
                    self.modular_blocks.remove(i);
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    egui::RichText::new(format!("yt-dlp 模板：{template_snapshot}"))
                        .monospace()
                        .small()
                        .weak(),
                );
                ui.label(
                    egui::RichText::new(format!("即時預覽：{preview_snapshot}"))
                        .strong()
                        .color(ui.visuals().hyperlink_color),
                );
                ui.add_space(6.0);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("套用並關閉").strong())
                                .min_size(egui::vec2(110.0, 28.0)),
                        )
                        .clicked()
                    {
                        close_clicked = true;
                    }
                });
            });

        self.modular_editor_open = is_open && !close_clicked;
    }
}

impl eframe::App for YtDownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_theme(ctx);
        self.handle_high_refresh_motion(ctx);
        self.poll_worker_messages(ctx);

        if self.modular_editor_open {
            self.show_modular_editor_window(ctx);
        }

        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("YTDownloader v7.5.0");
                ui.add_space(10.0);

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
                    if ui.button(self.theme_mode.button_label()).clicked() {
                        self.theme_mode = self.theme_mode.next();
                        let target_dark = match self.theme_mode {
                            ThemeMode::Light => false,
                            ThemeMode::Dark => true,
                            ThemeMode::System => Self::resolve_system_dark(ctx),
                        };
                        self.last_applied_dark =
                            Self::apply_visuals_if_needed(ctx, self.last_applied_dark, target_dark);
                    }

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
                        ui.add(egui::ProgressBar::new(self.env_progress).show_percentage());
                    }
                });
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // 1. URL input
            ui.label(
                egui::RichText::new("YouTube 網址（支援單一影片、播放清單，可換行輸入多筆）")
                    .strong(),
            );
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

            // 2. Download mode & format options
            ui.label(egui::RichText::new("下載模式與格式").strong());
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.mode, DownloadMode::Audio, "音訊下載");
                ui.radio_value(&mut self.mode, DownloadMode::Video, "影音下載");
                ui.radio_value(
                    &mut self.mode,
                    DownloadMode::SubtitlesOnly,
                    "僅下載字幕 (.srt)",
                );
            });

            match self.mode {
                DownloadMode::Audio => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("音訊格式:");
                        egui::ComboBox::from_id_salt("audio_format_combo")
                            .selected_text(self.audio_format.as_str())
                            .show_ui(ui, |ui| {
                                for fmt in AudioFormat::ALL {
                                    ui.selectable_value(
                                        &mut self.audio_format,
                                        fmt,
                                        fmt.as_str(),
                                    );
                                }
                            });

                        ui.add_space(10.0);
                        if self.audio_format.is_lossless() {
                            ui.colored_label(
                                ui.visuals().weak_text_color(),
                                "音質: 無損格式（自動忽略固定 kbps 設定）",
                            );
                        } else {
                            ui.label("音質:");
                            egui::ComboBox::from_id_salt("audio_quality_combo")
                                .selected_text(self.audio_quality.label())
                                .show_ui(ui, |ui| {
                                    for q in [
                                        AudioQuality::K128,
                                        AudioQuality::K192,
                                        AudioQuality::K256,
                                        AudioQuality::K320,
                                        AudioQuality::BestLossless,
                                        AudioQuality::Custom,
                                    ] {
                                        ui.selectable_value(&mut self.audio_quality, q, q.label());
                                    }
                                });

                            if self.audio_quality == AudioQuality::Custom {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.custom_bitrate)
                                        .desired_width(56.0),
                                );
                                ui.label("K");
                            }
                        }
                    });
                }
                DownloadMode::Video => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("封裝格式:");
                        egui::ComboBox::from_id_salt("video_container_combo")
                            .selected_text(self.video_container.as_str())
                            .show_ui(ui, |ui| {
                                for c in VideoContainer::ALL {
                                    ui.selectable_value(
                                        &mut self.video_container,
                                        c,
                                        c.as_str(),
                                    );
                                }
                            });

                        ui.add_space(10.0);
                        ui.label("畫質上限:");
                        egui::ComboBox::from_id_salt("video_res_combo")
                            .selected_text(self.video_resolution.label())
                            .show_ui(ui, |ui| {
                                for res in [
                                    VideoResolution::Best,
                                    VideoResolution::P2160,
                                    VideoResolution::P1440,
                                    VideoResolution::P1080,
                                    VideoResolution::P720,
                                    VideoResolution::P480,
                                ] {
                                    ui.selectable_value(
                                        &mut self.video_resolution,
                                        res,
                                        res.label(),
                                    );
                                }
                            });
                    });
                }
                DownloadMode::SubtitlesOnly => {
                    ui.label("自動下載繁體中文／中文／英文官方或自動字幕並轉換為 .srt");
                }
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            // 3. Output folder & naming rules
            ui.label(egui::RichText::new("輸出、編號規則與進階選項").strong());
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

            ui.horizontal_wrapped(|ui| {
                ui.label("自訂子資料夾 (選填):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.custom_subfolder)
                        .desired_width(180.0)
                        .hint_text("留空則依播放清單自動分類"),
                );

                ui.add_space(10.0);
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

            ui.horizontal_wrapped(|ui| {
                ui.label("編號與檔名規則:");
                egui::ComboBox::from_id_salt("naming_preset_combo")
                    .selected_text(self.naming_preset.label())
                    .show_ui(ui, |ui| {
                        for preset in NamingRulePreset::ALL {
                            ui.selectable_value(
                                &mut self.naming_preset,
                                preset,
                                preset.label(),
                            );
                        }
                    });

                if self.naming_preset != NamingRulePreset::Custom
                    && self.naming_preset.uses_autonumber(&self.modular_blocks)
                {
                    ui.label("起始編號:");
                    ui.add(
                        egui::DragValue::new(&mut self.autonumber_start)
                            .range(1..=9999)
                            .speed(1),
                    );
                }

                ui.add_space(8.0);
                ui.checkbox(&mut self.continue_dl, "斷線續傳");
                ui.checkbox(&mut self.ignore_errors, "略過清單錯誤影片");
                ui.checkbox(&mut self.concurrent_downloads, "啟用並行下載");
                if self.concurrent_downloads {
                    ui.label("最大並行數:");
                    ui.add(
                        egui::DragValue::new(&mut self.max_concurrent)
                            .range(2..=5)
                            .speed(0.2),
                    );
                }
            });

            if self.naming_preset == NamingRulePreset::Custom {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("⚙ 設定編號規則...").strong())
                                .min_size(egui::vec2(140.0, 26.0)),
                        )
                        .clicked()
                    {
                        self.modular_editor_open = true;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "目前預覽：{}",
                            preview_filename(&self.build_current_config())
                        ))
                        .small()
                        .color(ui.visuals().hyperlink_color),
                    );
                });
            } else {
                let preview = preview_filename(&self.build_current_config());
                ui.label(
                    egui::RichText::new(format!("預覽：{preview}"))
                        .small()
                        .color(ui.visuals().hyperlink_color),
                );
            }

            ui.add_space(8.0);

            // 4. Download trigger, pause/stop controls & progress bar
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
                .min_size(egui::vec2(115.0, 32.0));

                if ui.add_enabled(can_download, btn).clicked() {
                    self.download_busy = true;
                    self.download_paused = false;
                    self.has_active_process = false;
                    self.paused_flag.store(false, Ordering::SeqCst);
                    self.cancel_flag.store(false, Ordering::SeqCst);
                    self.download_progress = 0.0;
                    self.download_status = "準備下載...".to_string();

                    let cfg = self.build_current_config();
                    start_download(
                        cfg,
                        self.cancel_flag.clone(),
                        self.paused_flag.clone(),
                        self.active_pids.clone(),
                        self.tx.clone(),
                    );
                }

                let can_pause = self.download_busy && self.has_active_process;
                let can_stop = self.download_busy;
                let pause_label = if self.download_paused {
                    "繼續下載"
                } else {
                    "暫停下載"
                };
                if ui
                    .add_enabled(
                        can_pause,
                        egui::Button::new(pause_label).min_size(egui::vec2(82.0, 32.0)),
                    )
                    .on_hover_text("暫停／繼續所有進行中的下載任務")
                    .clicked()
                {
                    if self.download_paused {
                        self.paused_flag.store(false, Ordering::SeqCst);
                        match resume_all_processes(&self.active_pids) {
                            Ok(n) => {
                                self.download_paused = false;
                                self.download_status = "正在下載中...".to_string();
                                self.logs
                                    .push(format!("[繼續] 已恢復 {n} 個進行中的下載任務。"));
                            }
                            Err(e) => self.logs.push(format!("[錯誤] {e}")),
                        }
                    } else {
                        self.paused_flag.store(true, Ordering::SeqCst);
                        match suspend_all_processes(&self.active_pids) {
                            Ok(n) => {
                                self.download_paused = true;
                                self.download_status = "已暫停".to_string();
                                self.logs
                                    .push(format!("[暫停] 已暫停 {n} 個進行中的下載任務。"));
                            }
                            Err(e) => self.logs.push(format!("[錯誤] {e}")),
                        }
                    }
                }

                if ui
                    .add_enabled(
                        can_stop,
                        egui::Button::new(
                            egui::RichText::new("停止下載").color(if can_stop {
                                egui::Color32::from_rgb(220, 75, 75)
                            } else {
                                ui.visuals().weak_text_color()
                            }),
                        )
                        .min_size(egui::vec2(82.0, 32.0)),
                    )
                    .on_hover_text("停止所有進行中與排隊中的下載任務")
                    .clicked()
                {
                    self.cancel_flag.store(true, Ordering::SeqCst);
                    self.paused_flag.store(false, Ordering::SeqCst);
                    match stop_all_processes(&self.active_pids) {
                        Ok(n) => {
                            self.logs.push(format!(
                                "[已停止] 使用者已手動中止下載任務（已終止 {n} 個進行中行程）"
                            ));
                            self.download_busy = false;
                            self.download_paused = false;
                            self.has_active_process = false;
                            self.download_status = "已停止".to_string();
                        }
                        Err(e) => self.logs.push(format!("[錯誤] {e}")),
                    }
                }

                ui.add_space(6.0);
                ui.add(
                    egui::ProgressBar::new(self.download_progress)
                        .show_percentage()
                        .text(&self.download_status),
                );
            });

            ui.add_space(8.0);
            ui.separator();

            // 5. Log output (theme-aware frame)
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("執行日誌").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("清除日誌").clicked() {
                        self.logs.clear();
                    }
                });
            });

            egui::Frame::none()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .inner_margin(8.0)
                .rounding(4.0)
                .show(ui, |ui| {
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

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::env_setup::{ffmpeg_bin_dir, ytdlp_path, WorkerMsg};
#[cfg(windows)]
use crate::env_setup::CREATE_NO_WINDOW;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadMode {
    Audio,
    Video,
    SubtitlesOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    Mp3,
    M4a,
    Aac,
    Flac,
    Wav,
    Opus,
    Ogg,
    Alac,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 8] = [
        AudioFormat::Mp3,
        AudioFormat::M4a,
        AudioFormat::Aac,
        AudioFormat::Flac,
        AudioFormat::Wav,
        AudioFormat::Opus,
        AudioFormat::Ogg,
        AudioFormat::Alac,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Aac => "aac",
            AudioFormat::Flac => "flac",
            AudioFormat::Wav => "wav",
            AudioFormat::Opus => "opus",
            AudioFormat::Ogg => "ogg",
            AudioFormat::Alac => "alac",
        }
    }

    pub fn is_lossless(self) -> bool {
        matches!(self, AudioFormat::Flac | AudioFormat::Wav | AudioFormat::Alac)
    }

    pub fn supports_thumbnail(self) -> bool {
        matches!(
            self,
            AudioFormat::Mp3 | AudioFormat::M4a | AudioFormat::Flac | AudioFormat::Opus
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioQuality {
    K128,
    K192,
    K256,
    K320,
    BestLossless,
    Custom,
}

impl AudioQuality {
    pub fn label(self) -> &'static str {
        match self {
            AudioQuality::K128 => "128k",
            AudioQuality::K192 => "192k",
            AudioQuality::K256 => "256k",
            AudioQuality::K320 => "320k",
            AudioQuality::BestLossless => "無損 / 最佳 (0)",
            AudioQuality::Custom => "自訂",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoContainer {
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Flv,
}

impl VideoContainer {
    pub const ALL: [VideoContainer; 6] = [
        VideoContainer::Mp4,
        VideoContainer::Mkv,
        VideoContainer::Webm,
        VideoContainer::Mov,
        VideoContainer::Avi,
        VideoContainer::Flv,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "mp4",
            VideoContainer::Mkv => "mkv",
            VideoContainer::Webm => "webm",
            VideoContainer::Mov => "mov",
            VideoContainer::Avi => "avi",
            VideoContainer::Flv => "flv",
        }
    }

    pub fn supports_thumbnail(self) -> bool {
        matches!(self, VideoContainer::Mp4 | VideoContainer::Mkv)
    }

    pub fn prefers_h264_aac(self) -> bool {
        matches!(
            self,
            VideoContainer::Mov | VideoContainer::Avi | VideoContainer::Flv
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoResolution {
    Best,
    P2160,
    P1440,
    P1080,
    P720,
    P480,
}

impl VideoResolution {
    pub fn label(self) -> &'static str {
        match self {
            VideoResolution::Best => "最高畫質 (不限)",
            VideoResolution::P2160 => "2160p (4K)",
            VideoResolution::P1440 => "1440p (2K)",
            VideoResolution::P1080 => "1080p",
            VideoResolution::P720 => "720p",
            VideoResolution::P480 => "480p",
        }
    }

    pub fn max_height(self) -> Option<u32> {
        match self {
            VideoResolution::Best => None,
            VideoResolution::P2160 => Some(2160),
            VideoResolution::P1440 => Some(1440),
            VideoResolution::P1080 => Some(1080),
            VideoResolution::P720 => Some(720),
            VideoResolution::P480 => Some(480),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberSeqSource {
    Autonumber,
    PlaylistIndex,
}

impl NumberSeqSource {
    pub fn label(self) -> &'static str {
        match self {
            NumberSeqSource::Autonumber => "下載順序 (autonumber)",
            NumberSeqSource::PlaylistIndex => "播放清單順序 (playlist_index)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateSource {
    UploadDate,
    DownloadToday,
}

impl DateSource {
    pub fn label(self) -> &'static str {
        match self {
            DateSource::UploadDate => "影片上傳日期 (upload_date)",
            DateSource::DownloadToday => "下載當天日期 (epoch)",
        }
    }

    pub fn ytdlp_field(self) -> &'static str {
        match self {
            DateSource::UploadDate => "upload_date",
            DateSource::DownloadToday => "epoch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFormat {
    SlashYmd,
    SlashShortYmd,
    DashYmd,
    DashShortYmd,
    CompactYmd,
    CompactShortYmd,
}

impl DateFormat {
    pub const ALL: [DateFormat; 6] = [
        DateFormat::SlashYmd,
        DateFormat::SlashShortYmd,
        DateFormat::DashYmd,
        DateFormat::DashShortYmd,
        DateFormat::CompactYmd,
        DateFormat::CompactShortYmd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DateFormat::SlashYmd => "YYYY/MM/DD (安全轉連字號 YYYY-MM-DD)",
            DateFormat::SlashShortYmd => "YY/MM/DD (安全轉連字號 YY-MM-DD)",
            DateFormat::DashYmd => "YYYY-MM-DD",
            DateFormat::DashShortYmd => "YY-MM-DD",
            DateFormat::CompactYmd => "YYYYMMDD",
            DateFormat::CompactShortYmd => "YYMMDD",
        }
    }

    pub fn is_slash_converted(self) -> bool {
        matches!(self, DateFormat::SlashYmd | DateFormat::SlashShortYmd)
    }

    pub fn strftime(self) -> &'static str {
        match self {
            DateFormat::SlashYmd | DateFormat::DashYmd => "%Y-%m-%d",
            DateFormat::SlashShortYmd | DateFormat::DashShortYmd => "%y-%m-%d",
            DateFormat::CompactYmd => "%Y%m%d",
            DateFormat::CompactShortYmd => "%y%m%d",
        }
    }

    pub fn sample_preview(self) -> &'static str {
        match self {
            DateFormat::SlashYmd | DateFormat::DashYmd => "2026-12-04",
            DateFormat::SlashShortYmd | DateFormat::DashShortYmd => "26-12-04",
            DateFormat::CompactYmd => "20261204",
            DateFormat::CompactShortYmd => "261204",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSource {
    DownloadNow,
    VideoTimestamp,
}

impl TimeSource {
    pub fn label(self) -> &'static str {
        match self {
            TimeSource::DownloadNow => "下載當下時間 (epoch)",
            TimeSource::VideoTimestamp => "影片時間戳 (timestamp)",
        }
    }

    pub fn ytdlp_field(self) -> &'static str {
        match self {
            TimeSource::DownloadNow => "epoch",
            TimeSource::VideoTimestamp => "timestamp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeFormat {
    HhMmDash,
    HhMmSsDash,
    HhMmCompact,
    HhMmSsCompact,
}

impl TimeFormat {
    pub const ALL: [TimeFormat; 4] = [
        TimeFormat::HhMmDash,
        TimeFormat::HhMmSsDash,
        TimeFormat::HhMmCompact,
        TimeFormat::HhMmSsCompact,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TimeFormat::HhMmDash => "HH-MM (h/min)",
            TimeFormat::HhMmSsDash => "HH-MM-SS (h/min/s)",
            TimeFormat::HhMmCompact => "HHMM",
            TimeFormat::HhMmSsCompact => "HHMMSS",
        }
    }

    pub fn strftime(self) -> &'static str {
        match self {
            TimeFormat::HhMmDash => "%H-%M",
            TimeFormat::HhMmSsDash => "%H-%M-%S",
            TimeFormat::HhMmCompact => "%H%M",
            TimeFormat::HhMmSsCompact => "%H%M%S",
        }
    }

    pub fn sample_preview(self) -> &'static str {
        match self {
            TimeFormat::HhMmDash => "18-09",
            TimeFormat::HhMmSsDash => "18-09-30",
            TimeFormat::HhMmCompact => "1809",
            TimeFormat::HhMmSsCompact => "180930",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingBlock {
    NumberSeq {
        source: NumberSeqSource,
        digits: u8,
        zero_pad: bool,
    },
    Date {
        source: DateSource,
        format: DateFormat,
    },
    Time {
        source: TimeSource,
        format: TimeFormat,
    },
    Title,
    CustomText(String),
}

impl NamingBlock {
    pub fn kind_name(&self) -> &'static str {
        match self {
            NamingBlock::NumberSeq { .. } => "編號序號",
            NamingBlock::Date { .. } => "日期",
            NamingBlock::Time { .. } => "時間",
            NamingBlock::Title => "影片標題",
            NamingBlock::CustomText(_) => "自訂文字",
        }
    }

    pub fn to_ytdlp_fragment(&self) -> String {
        match self {
            NamingBlock::NumberSeq {
                source,
                digits,
                zero_pad,
            } => {
                let d = (*digits).clamp(1, 6);
                match source {
                    NumberSeqSource::Autonumber => {
                        if *zero_pad && d > 1 {
                            format!("%(autonumber)0{d}d")
                        } else {
                            "%(autonumber)d".to_string()
                        }
                    }
                    NumberSeqSource::PlaylistIndex => {
                        if *zero_pad && d > 1 {
                            format!("%(playlist_index&{{:0{d}d}}|)s")
                        } else {
                            "%(playlist_index&{}|)s".to_string()
                        }
                    }
                }
            }
            NamingBlock::Date { source, format } => {
                format!("%({}>{})s", source.ytdlp_field(), format.strftime())
            }
            NamingBlock::Time { source, format } => {
                format!("%({}>{})s", source.ytdlp_field(), format.strftime())
            }
            NamingBlock::Title => "%(title)s".to_string(),
            NamingBlock::CustomText(text) => sanitize_windows_text(text),
        }
    }

    pub fn to_preview_fragment(&self, autonumber_start: u32) -> String {
        match self {
            NamingBlock::NumberSeq {
                digits, zero_pad, ..
            } => {
                let d = (*digits).clamp(1, 6) as usize;
                if *zero_pad && d > 1 {
                    format!("{autonumber_start:0d$}")
                } else {
                    autonumber_start.to_string()
                }
            }
            NamingBlock::Date { format, .. } => format.sample_preview().to_string(),
            NamingBlock::Time { format, .. } => format.sample_preview().to_string(),
            NamingBlock::Title => "影片標題".to_string(),
            NamingBlock::CustomText(text) => sanitize_windows_text(text),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingBlockItem {
    pub enabled: bool,
    pub block: NamingBlock,
}

impl NamingBlockItem {
    pub fn new(block: NamingBlock) -> Self {
        Self {
            enabled: true,
            block,
        }
    }
}

pub fn sanitize_windows_text(input: &str) -> String {
    const ILLEGAL: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    input
        .chars()
        .filter(|c| !ILLEGAL.contains(c) && !c.is_control())
        .collect()
}

pub fn default_modular_blocks() -> Vec<NamingBlockItem> {
    vec![
        NamingBlockItem::new(NamingBlock::CustomText("EP".to_string())),
        NamingBlockItem::new(NamingBlock::NumberSeq {
            source: NumberSeqSource::Autonumber,
            digits: 3,
            zero_pad: true,
        }),
        NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
        NamingBlockItem::new(NamingBlock::Title),
        NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
        NamingBlockItem::new(NamingBlock::Date {
            source: DateSource::UploadDate,
            format: DateFormat::DashYmd,
        }),
        NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
        NamingBlockItem::new(NamingBlock::Time {
            source: TimeSource::DownloadNow,
            format: TimeFormat::HhMmSsDash,
        }),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingRulePreset {
    Autonumber4,
    Autonumber3,
    Autonumber2,
    PlaylistIndex,
    UploadDate,
    NoNumber,
    Custom,
}

impl NamingRulePreset {
    pub const ALL: [NamingRulePreset; 7] = [
        NamingRulePreset::Autonumber4,
        NamingRulePreset::Autonumber3,
        NamingRulePreset::Autonumber2,
        NamingRulePreset::PlaylistIndex,
        NamingRulePreset::UploadDate,
        NamingRulePreset::NoNumber,
        NamingRulePreset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NamingRulePreset::Autonumber4 => "4 位數序號 (0001 - 標題)",
            NamingRulePreset::Autonumber3 => "3 位數序號 (001 - 標題)",
            NamingRulePreset::Autonumber2 => "2 位數序號 (01 - 標題)",
            NamingRulePreset::PlaylistIndex => "清單原始順序 (playlist_index - 標題)",
            NamingRulePreset::UploadDate => "發布日期前綴 (YYYYMMDD - 標題)",
            NamingRulePreset::NoNumber => "無編號 (僅標題)",
            NamingRulePreset::Custom => "自訂規則...",
        }
    }

    pub fn uses_autonumber(self, modular_blocks: &[NamingBlockItem]) -> bool {
        match self {
            NamingRulePreset::Autonumber4
            | NamingRulePreset::Autonumber3
            | NamingRulePreset::Autonumber2 => true,
            NamingRulePreset::Custom => modular_blocks.iter().any(|item| {
                item.enabled
                    && matches!(
                        item.block,
                        NamingBlock::NumberSeq {
                            source: NumberSeqSource::Autonumber,
                            ..
                        }
                    )
            }),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieSource {
    AutoLocal,
    None,
    Chrome,
    Edge,
    Firefox,
    CustomFile,
}

#[derive(Debug, Clone)]
pub struct DownloadConfig {
    pub base_dir: PathBuf,
    pub urls_text: String,
    pub output_dir: PathBuf,
    pub custom_subfolder: String,
    pub mode: DownloadMode,
    pub audio_format: AudioFormat,
    pub audio_quality: AudioQuality,
    pub custom_bitrate: String,
    pub video_container: VideoContainer,
    pub video_resolution: VideoResolution,
    pub cookie_source: CookieSource,
    pub custom_cookie_file: Option<PathBuf>,
    pub naming_preset: NamingRulePreset,
    pub modular_blocks: Vec<NamingBlockItem>,
    pub autonumber_start: u32,
    pub continue_dl: bool,
    pub ignore_errors: bool,
    pub concurrent_downloads: bool,
    pub max_concurrent: usize,
}

pub fn parse_urls(urls_text: &str) -> Vec<String> {
    urls_text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn parse_progress_percentage(line: &str) -> Option<f32> {
    if !line.contains("[download]") {
        return None;
    }
    let pct_pos = line.find('%')?;
    let before = &line[..pct_pos];
    let num_str = before.split_whitespace().last()?;
    let val: f32 = num_str.parse().ok()?;
    Some((val / 100.0).clamp(0.0, 1.0))
}

pub fn compile_modular_template(items: &[NamingBlockItem]) -> String {
    let body: String = items
        .iter()
        .filter(|item| item.enabled)
        .map(|item| item.block.to_ytdlp_fragment())
        .collect();
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "%(title)s.%(ext)s".to_string()
    } else if trimmed.contains("%(ext)s") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.%(ext)s")
    }
}

pub fn resolve_filename_template(config: &DownloadConfig) -> String {
    match config.naming_preset {
        NamingRulePreset::Autonumber4 => "%(autonumber)04d - %(title)s.%(ext)s".to_string(),
        NamingRulePreset::Autonumber3 => "%(autonumber)03d - %(title)s.%(ext)s".to_string(),
        NamingRulePreset::Autonumber2 => "%(autonumber)02d - %(title)s.%(ext)s".to_string(),
        NamingRulePreset::PlaylistIndex => {
            "%(playlist_index&{:03d} - |)s%(title)s.%(ext)s".to_string()
        }
        NamingRulePreset::UploadDate => {
            "%(upload_date>%Y%m%d|)s - %(title)s.%(ext)s".to_string()
        }
        NamingRulePreset::NoNumber => "%(title)s.%(ext)s".to_string(),
        NamingRulePreset::Custom => compile_modular_template(&config.modular_blocks),
    }
}

pub fn active_extension(config: &DownloadConfig) -> &'static str {
    match config.mode {
        DownloadMode::Audio => config.audio_format.as_str(),
        DownloadMode::Video => config.video_container.as_str(),
        DownloadMode::SubtitlesOnly => "srt",
    }
}

pub fn preview_filename(config: &DownloadConfig) -> String {
    let ext = active_extension(config);
    let start = config.autonumber_start;
    match config.naming_preset {
        NamingRulePreset::Autonumber4 => format!("{start:04} - 影片標題.{ext}"),
        NamingRulePreset::Autonumber3 => format!("{start:03} - 影片標題.{ext}"),
        NamingRulePreset::Autonumber2 => format!("{start:02} - 影片標題.{ext}"),
        NamingRulePreset::PlaylistIndex => format!("001 - 影片標題.{ext}"),
        NamingRulePreset::UploadDate => format!("20261204 - 影片標題.{ext}"),
        NamingRulePreset::NoNumber => format!("影片標題.{ext}"),
        NamingRulePreset::Custom => {
            let body: String = config
                .modular_blocks
                .iter()
                .filter(|item| item.enabled)
                .map(|item| item.block.to_preview_fragment(start))
                .collect();
            let trimmed = body.trim();
            if trimmed.is_empty() {
                format!("影片標題.{ext}")
            } else {
                format!("{trimmed}.{ext}")
            }
        }
    }
}

pub fn build_paths_arg(config: &DownloadConfig) -> String {
    let raw = config.output_dir.to_string_lossy();
    let trimmed = raw.trim_end_matches(['\\', '/']);
    if trimmed.ends_with(':') {
        format!(r"{trimmed}\")
    } else if trimmed.is_empty() {
        raw.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn build_output_arg(config: &DownloadConfig) -> String {
    let filename_template = resolve_filename_template(config);
    let sub = sanitize_windows_text(config.custom_subfolder.trim());
    if sub.is_empty() {
        format!(r"%(playlist_title|.)s\{filename_template}")
    } else {
        format!(r"{sub}\{filename_template}")
    }
}

pub fn build_ytdlp_args(config: &DownloadConfig, urls: &[String]) -> (Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let ffmpeg_dir = ffmpeg_bin_dir(&config.base_dir);
    let paths_arg = build_paths_arg(config);
    let output_arg = build_output_arg(config);

    let mut args: Vec<String> = vec![
        "--newline".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
        "-P".to_string(),
        paths_arg,
        "-o".to_string(),
        output_arg,
        "--ffmpeg-location".to_string(),
        ffmpeg_dir.to_string_lossy().to_string(),
        "--windows-filenames".to_string(),
        "--trim-filenames".to_string(),
        "180".to_string(),
        "--extractor-args".to_string(),
        "youtube:lang=zh-TW,zh-Hant,zh,en".to_string(),
        "--retries".to_string(),
        "5".to_string(),
        "--fragment-retries".to_string(),
        "5".to_string(),
    ];

    if config.naming_preset.uses_autonumber(&config.modular_blocks) && config.autonumber_start != 1 {
        args.push("--autonumber-start".to_string());
        args.push(config.autonumber_start.to_string());
    }

    if config.continue_dl {
        args.push("--continue".to_string());
    }
    if config.ignore_errors {
        args.push("--ignore-errors".to_string());
    }

    match config.cookie_source {
        CookieSource::AutoLocal => {
            let local_cookie = config.base_dir.join("cookies.txt");
            if local_cookie.is_file() {
                notes.push("[設定] 偵測到同目錄 cookies.txt，已自動套用。".to_string());
                args.push("--cookies".to_string());
                args.push(local_cookie.to_string_lossy().to_string());
            }
        }
        CookieSource::None => {}
        CookieSource::Chrome => {
            args.push("--cookies-from-browser".to_string());
            args.push("chrome".to_string());
        }
        CookieSource::Edge => {
            args.push("--cookies-from-browser".to_string());
            args.push("edge".to_string());
        }
        CookieSource::Firefox => {
            args.push("--cookies-from-browser".to_string());
            args.push("firefox".to_string());
        }
        CookieSource::CustomFile => {
            if let Some(ref cookie_file) = config.custom_cookie_file {
                if Path::new(cookie_file).is_file() {
                    args.push("--cookies".to_string());
                    args.push(cookie_file.to_string_lossy().to_string());
                } else {
                    notes.push(
                        "[警告] 指定的 Cookies 檔案不存在，將不使用 Cookies 繼續。".to_string(),
                    );
                }
            }
        }
    }

    match config.mode {
        DownloadMode::Audio => {
            if config.audio_format.supports_thumbnail() {
                args.push("--embed-thumbnail".to_string());
            }
            args.extend([
                "--add-metadata".to_string(),
                "--extract-audio".to_string(),
                "--audio-format".to_string(),
                config.audio_format.as_str().to_string(),
            ]);

            if !config.audio_format.is_lossless() {
                let quality_arg = match config.audio_quality {
                    AudioQuality::K128 => "128K".to_string(),
                    AudioQuality::K192 => "192K".to_string(),
                    AudioQuality::K256 => "256K".to_string(),
                    AudioQuality::K320 => "320K".to_string(),
                    AudioQuality::BestLossless => "0".to_string(),
                    AudioQuality::Custom => {
                        let trimmed = config.custom_bitrate.trim();
                        if trimmed.is_empty() || trimmed.parse::<u32>().is_err() {
                            "192K".to_string()
                        } else if trimmed == "0" {
                            "0".to_string()
                        } else {
                            format!("{trimmed}K")
                        }
                    }
                };
                args.push("--audio-quality".to_string());
                args.push(quality_arg);
            }
        }
        DownloadMode::Video => {
            if let Some(h) = config.video_resolution.max_height() {
                args.extend([
                    "-f".to_string(),
                    format!("bv*[height<={h}]+ba/b[height<={h}]"),
                ]);
                if config.video_container.prefers_h264_aac() {
                    args.extend(["-S".to_string(), format!("res:{h},vcodec:h264,acodec:aac")]);
                } else {
                    args.extend(["-S".to_string(), format!("res:{h}")]);
                }
            } else {
                args.extend(["-f".to_string(), "bv*+ba/b".to_string()]);
                if config.video_container.prefers_h264_aac() {
                    args.extend(["-S".to_string(), "vcodec:h264,acodec:aac".to_string()]);
                }
            }

            if config.video_container.supports_thumbnail() {
                args.push("--embed-thumbnail".to_string());
            }

            let container = config.video_container.as_str().to_string();
            args.extend([
                "--add-metadata".to_string(),
                "--merge-output-format".to_string(),
                container.clone(),
            ]);

            if config.video_container.prefers_h264_aac() {
                args.extend(["--remux-video".to_string(), container]);
            }
        }
        DownloadMode::SubtitlesOnly => {
            args.extend([
                "--skip-download".to_string(),
                "--write-subs".to_string(),
                "--write-auto-subs".to_string(),
                "--sub-langs".to_string(),
                "zh-TW,zh-Hant,zh,en".to_string(),
                "--convert-subs".to_string(),
                "srt".to_string(),
            ]);
        }
    }

    for u in urls {
        args.push(u.clone());
    }

    (args, notes)
}

#[cfg(windows)]
mod win_proc {
    use core::ffi::c_void;

    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> *mut c_void;
        fn CloseHandle(hObject: *mut c_void) -> i32;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(ProcessHandle: *mut c_void) -> i32;
        fn NtResumeProcess(ProcessHandle: *mut c_void) -> i32;
    }

    pub fn suspend(pid: u32) -> Result<(), String> {
        unsafe {
            let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if handle.is_null() {
                return Err(format!("無法開啟行程 PID {pid} 進行暫停"));
            }
            let status = NtSuspendProcess(handle);
            CloseHandle(handle);
            if status == 0 {
                Ok(())
            } else {
                Err(format!("NtSuspendProcess 失敗 (NTSTATUS: 0x{status:08X})"))
            }
        }
    }

    pub fn resume(pid: u32) -> Result<(), String> {
        unsafe {
            let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if handle.is_null() {
                return Err(format!("無法開啟行程 PID {pid} 進行繼續"));
            }
            let status = NtResumeProcess(handle);
            CloseHandle(handle);
            if status == 0 {
                Ok(())
            } else {
                Err(format!("NtResumeProcess 失敗 (NTSTATUS: 0x{status:08X})"))
            }
        }
    }
}

pub fn suspend_process(pid: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_proc::suspend(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err("僅支援 Windows 平台暫停行程".to_string())
    }
}

pub fn resume_process(pid: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_proc::resume(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err("僅支援 Windows 平台繼續行程".to_string())
    }
}

pub fn stop_process_tree(pid: u32) -> Result<(), String> {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/F", "/T", "/PID", &pid.to_string()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("無法執行 taskkill: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("終止行程失敗: {err}"))
    }
}

pub fn suspend_all_processes(active_pids: &Arc<Mutex<HashSet<u32>>>) -> Result<usize, String> {
    let pids: Vec<u32> = active_pids
        .lock()
        .map(|g| g.iter().copied().collect())
        .unwrap_or_default();
    let mut count = 0;
    for pid in pids {
        suspend_process(pid)?;
        count += 1;
    }
    Ok(count)
}

pub fn resume_all_processes(active_pids: &Arc<Mutex<HashSet<u32>>>) -> Result<usize, String> {
    let pids: Vec<u32> = active_pids
        .lock()
        .map(|g| g.iter().copied().collect())
        .unwrap_or_default();
    let mut count = 0;
    for pid in pids {
        resume_process(pid)?;
        count += 1;
    }
    Ok(count)
}

pub fn stop_all_processes(active_pids: &Arc<Mutex<HashSet<u32>>>) -> Result<usize, String> {
    let pids: Vec<u32> = active_pids
        .lock()
        .map(|g| g.iter().copied().collect())
        .unwrap_or_default();
    let mut count = 0;
    for pid in pids {
        stop_process_tree(pid)?;
        count += 1;
    }
    Ok(count)
}

fn update_aggregate_progress(
    progress_slots: &Arc<Mutex<Vec<f32>>>,
    task_idx: usize,
    value: f32,
    tx: &Sender<WorkerMsg>,
) {
    if let Ok(mut slots) = progress_slots.lock() {
        if let Some(slot) = slots.get_mut(task_idx) {
            *slot = value.clamp(0.0, 1.0);
        }
        let total = slots.len().max(1) as f32;
        let sum: f32 = slots.iter().sum();
        let _ = tx.send(WorkerMsg::DownloadProgress((sum / total).clamp(0.0, 1.0)));
    }
}

pub fn start_download(
    config: DownloadConfig,
    cancel_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    active_pids: Arc<Mutex<HashSet<u32>>>,
    tx: Sender<WorkerMsg>,
) {
    std::thread::spawn(move || {
        if let Ok(mut guard) = active_pids.lock() {
            guard.clear();
        }

        let exe = ytdlp_path(&config.base_dir);
        if !exe.is_file() {
            let _ = tx.send(WorkerMsg::Log(
                "[錯誤] 找不到 ytdlp.exe，請先初始化環境。".to_string(),
            ));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: false });
            return;
        }

        let urls = parse_urls(&config.urls_text);
        if urls.is_empty() {
            let _ = tx.send(WorkerMsg::Log(
                "[錯誤] 請輸入至少一個有效的網址。".to_string(),
            ));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: false });
            return;
        }

        if let Err(e) = fs::create_dir_all(&config.output_dir) {
            let _ = tx.send(WorkerMsg::Log(format!(
                "[錯誤] 無法建立輸出資料夾 {}: {e}",
                config.output_dir.display()
            )));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: false });
            return;
        }

        let total = urls.len();
        let worker_count = if config.concurrent_downloads {
            config.max_concurrent.clamp(2, 5).min(total)
        } else {
            1
        };

        let mode_desc = if config.concurrent_downloads && worker_count > 1 {
            format!("並行模式 (最多 {worker_count} 個任務同時下載)")
        } else {
            "循序模式 (逐一獨立執行)".to_string()
        };

        let _ = tx.send(WorkerMsg::DownloadStatus(format!(
            "正在下載中... (0/{total})"
        )));
        let _ = tx.send(WorkerMsg::Log(format!(
            "[開始] 共 {total} 個獨立任務（{mode_desc}），輸出至: {}",
            config.output_dir.display()
        )));

        let queue = Arc::new(Mutex::new(
            urls.into_iter().enumerate().collect::<VecDeque<(usize, String)>>(),
        ));
        let progress_slots = Arc::new(Mutex::new(vec![0.0_f32; total]));
        let completed_count = Arc::new(AtomicUsize::new(0));
        let failed_count = Arc::new(AtomicUsize::new(0));

        let mut worker_handles = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let queue_c = queue.clone();
            let config_c = config.clone();
            let exe_c = exe.clone();
            let cancel_c = cancel_flag.clone();
            let paused_c = paused_flag.clone();
            let pids_c = active_pids.clone();
            let progress_c = progress_slots.clone();
            let completed_c = completed_count.clone();
            let failed_c = failed_count.clone();
            let tx_c = tx.clone();

            let handle = std::thread::spawn(move || loop {
                if cancel_c.load(Ordering::SeqCst) {
                    break;
                }

                let next_task = {
                    let mut q = match queue_c.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    q.pop_front()
                };

                let Some((task_idx, url)) = next_task else {
                    break;
                };
                let task_num = task_idx + 1;
                let tag = format!("[任務 #{task_num}]");

                let single_url = [url.clone()];
                let (args, notes) = build_ytdlp_args(&config_c, &single_url);
                for note in notes {
                    let _ = tx_c.send(WorkerMsg::Log(format!("{tag} {note}")));
                }
                let _ = tx_c.send(WorkerMsg::Log(format!("{tag} 開始處理: {url}")));

                let mut cmd = Command::new(&exe_c);
                cmd.args(&args)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());

                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                match cmd.spawn() {
                    Ok(mut child) => {
                        let pid = child.id();
                        if let Ok(mut guard) = pids_c.lock() {
                            guard.insert(pid);
                        }
                        let _ = tx_c.send(WorkerMsg::DownloadStarted);

                        if paused_c.load(Ordering::SeqCst) {
                            let _ = suspend_process(pid);
                        }

                        let stdout_handle = child.stdout.take().map(|stdout| {
                            let tx_out = tx_c.clone();
                            let progress_out = progress_c.clone();
                            let tag_out = tag.clone();
                            std::thread::spawn(move || {
                                let reader = BufReader::new(stdout);
                                for line in reader.lines().map_while(Result::ok) {
                                    if let Some(pct) = parse_progress_percentage(&line) {
                                        update_aggregate_progress(
                                            &progress_out,
                                            task_idx,
                                            pct,
                                            &tx_out,
                                        );
                                    }
                                    let _ = tx_out.send(WorkerMsg::Log(format!("{tag_out} {line}")));
                                }
                            })
                        });

                        let stderr_handle = child.stderr.take().map(|stderr| {
                            let tx_err = tx_c.clone();
                            let tag_err = tag.clone();
                            std::thread::spawn(move || {
                                let reader = BufReader::new(stderr);
                                for line in reader.lines().map_while(Result::ok) {
                                    let _ = tx_err
                                        .send(WorkerMsg::Log(format!("{tag_err} [stderr] {line}")));
                                }
                            })
                        });

                        let success = child.wait().map(|s| s.success()).unwrap_or(false);
                        if let Some(h) = stdout_handle {
                            let _ = h.join();
                        }
                        if let Some(h) = stderr_handle {
                            let _ = h.join();
                        }

                        if let Ok(mut guard) = pids_c.lock() {
                            guard.remove(&pid);
                        }

                        if cancel_c.load(Ordering::SeqCst) {
                            break;
                        }

                        let done = completed_c.fetch_add(1, Ordering::SeqCst) + 1;
                        if success {
                            update_aggregate_progress(&progress_c, task_idx, 1.0, &tx_c);
                            let _ = tx_c.send(WorkerMsg::Log(format!("{tag} 下載完成。")));
                        } else {
                            failed_c.fetch_add(1, Ordering::SeqCst);
                            let _ = tx_c.send(WorkerMsg::Log(format!(
                                "{tag} [失敗] yt-dlp 回傳非零狀態碼。"
                            )));
                        }
                        let _ = tx_c.send(WorkerMsg::DownloadStatus(format!(
                            "正在下載中... ({done}/{total})"
                        )));
                    }
                    Err(e) => {
                        failed_c.fetch_add(1, Ordering::SeqCst);
                        let done = completed_c.fetch_add(1, Ordering::SeqCst) + 1;
                        let _ = tx_c.send(WorkerMsg::Log(format!(
                            "{tag} [錯誤] 無法啟動 ytdlp.exe: {e}"
                        )));
                        let _ = tx_c.send(WorkerMsg::DownloadStatus(format!(
                            "正在下載中... ({done}/{total})"
                        )));
                    }
                }
            });
            worker_handles.push(handle);
        }

        for handle in worker_handles {
            let _ = handle.join();
        }

        if let Ok(mut guard) = active_pids.lock() {
            guard.clear();
        }

        let cancelled = cancel_flag.load(Ordering::SeqCst);
        let failed = failed_count.load(Ordering::SeqCst);
        if cancelled {
            let _ = tx.send(WorkerMsg::DownloadStatus("已停止".to_string()));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: true });
        } else if failed == 0 {
            let _ = tx.send(WorkerMsg::DownloadProgress(1.0));
            let _ = tx.send(WorkerMsg::DownloadStatus("下載完成！".to_string()));
            let _ = tx.send(WorkerMsg::Log(format!(
                "[完成] 全部 {total} 個任務已順利完成。"
            )));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: false });
        } else {
            let _ = tx.send(WorkerMsg::DownloadStatus(format!(
                "下載結束（{failed}/{total} 個任務失敗）"
            )));
            let _ = tx.send(WorkerMsg::Log(format!(
                "[警告] 共 {failed}/{total} 個任務失敗，請檢查上方日誌訊息。"
            )));
            let _ = tx.send(WorkerMsg::DownloadFinished { cancelled: false });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> DownloadConfig {
        DownloadConfig {
            base_dir: PathBuf::from("C:\\Tools"),
            urls_text: String::new(),
            output_dir: PathBuf::from("C:\\Users\\Test\\Downloads\\YTDownloader"),
            custom_subfolder: String::new(),
            mode: DownloadMode::Audio,
            audio_format: AudioFormat::Mp3,
            audio_quality: AudioQuality::K192,
            custom_bitrate: String::new(),
            video_container: VideoContainer::Mp4,
            video_resolution: VideoResolution::Best,
            cookie_source: CookieSource::None,
            custom_cookie_file: None,
            naming_preset: NamingRulePreset::Autonumber4,
            modular_blocks: default_modular_blocks(),
            autonumber_start: 1,
            continue_dl: true,
            ignore_errors: true,
            concurrent_downloads: false,
            max_concurrent: 3,
        }
    }

    #[test]
    fn test_parse_progress_percentage() {
        let p = parse_progress_percentage("[download]  45.2% of ~ 12.34MiB at  1.23MiB/s ETA 00:05")
            .unwrap();
        assert!((p - 0.452).abs() < 1e-6);
        assert_eq!(
            parse_progress_percentage("[download] 100% of 10.00MiB in 00:02"),
            Some(1.0)
        );
        assert_eq!(parse_progress_percentage("[info] Downloading 1 format(s)"), None);
    }

    #[test]
    fn test_modular_zero_pad_and_unpadded() {
        let mut cfg = sample_config();
        cfg.naming_preset = NamingRulePreset::Custom;
        cfg.autonumber_start = 5;

        // Zero-padded 3 digits
        cfg.modular_blocks = vec![
            NamingBlockItem::new(NamingBlock::CustomText("EP".to_string())),
            NamingBlockItem::new(NamingBlock::NumberSeq {
                source: NumberSeqSource::Autonumber,
                digits: 3,
                zero_pad: true,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Title),
        ];
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "EP%(autonumber)03d_%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "EP005_影片標題.mp3");

        // Unpadded autonumber -> %(autonumber)d -> 5
        cfg.modular_blocks[1].block = NamingBlock::NumberSeq {
            source: NumberSeqSource::Autonumber,
            digits: 3,
            zero_pad: false,
        };
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "EP%(autonumber)d_%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "EP5_影片標題.mp3");

        // Playlist index zero-padded & unpadded
        let pl_padded = NamingBlock::NumberSeq {
            source: NumberSeqSource::PlaylistIndex,
            digits: 4,
            zero_pad: true,
        };
        assert_eq!(
            pl_padded.to_ytdlp_fragment(),
            "%(playlist_index&{:04d}|)s"
        );
        let pl_unpadded = NamingBlock::NumberSeq {
            source: NumberSeqSource::PlaylistIndex,
            digits: 4,
            zero_pad: false,
        };
        assert_eq!(pl_unpadded.to_ytdlp_fragment(), "%(playlist_index&{}|)s");
    }

    #[test]
    fn test_modular_date_time_and_reordering() {
        let mut cfg = sample_config();
        cfg.naming_preset = NamingRulePreset::Custom;
        cfg.modular_blocks = vec![
            NamingBlockItem::new(NamingBlock::CustomText("EP/\\:*?\"<>|".to_string())),
            NamingBlockItem::new(NamingBlock::NumberSeq {
                source: NumberSeqSource::Autonumber,
                digits: 3,
                zero_pad: true,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Title),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Date {
                source: DateSource::UploadDate,
                format: DateFormat::SlashYmd,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Time {
                source: TimeSource::DownloadNow,
                format: TimeFormat::HhMmSsDash,
            }),
        ];

        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "EP%(autonumber)03d_%(title)s_%(upload_date>%Y-%m-%d)s_%(epoch>%H-%M-%S)s.%(ext)s"
        );
        assert_eq!(
            preview_filename(&cfg),
            "EP001_影片標題_2026-12-04_18-09-30.mp3"
        );

        // Reorder: move Date to front and swap time format to HHMM
        cfg.modular_blocks = vec![
            NamingBlockItem::new(NamingBlock::Date {
                source: DateSource::DownloadToday,
                format: DateFormat::CompactShortYmd,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("-".to_string())),
            NamingBlockItem::new(NamingBlock::Time {
                source: TimeSource::VideoTimestamp,
                format: TimeFormat::HhMmCompact,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Title),
        ];
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "%(epoch>%y%m%d)s-%(timestamp>%H%M)s_%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "261204-1809_影片標題.mp3");
    }

    #[test]
    fn test_audio_lossless_and_thumbnail_rules() {
        let urls = vec!["https://youtu.be/abc".to_string()];

        let mut cfg = sample_config();
        cfg.audio_format = AudioFormat::Flac;
        cfg.audio_quality = AudioQuality::K320;
        let (flac_args, _) = build_ytdlp_args(&cfg, &urls);
        assert!(flac_args.windows(2).any(|w| w == ["--audio-format", "flac"]));
        assert!(!flac_args.contains(&"--audio-quality".to_string()));
        assert!(flac_args.contains(&"--embed-thumbnail".to_string()));

        for fmt in [AudioFormat::Wav, AudioFormat::Alac] {
            cfg.audio_format = fmt;
            let (args, _) = build_ytdlp_args(&cfg, &urls);
            assert!(!args.contains(&"--audio-quality".to_string()));
            assert!(!args.contains(&"--embed-thumbnail".to_string()));
        }
    }

    #[test]
    fn test_video_containers_and_autonumber_start() {
        let urls = vec!["https://youtu.be/abc".to_string()];
        let mut cfg = sample_config();
        cfg.mode = DownloadMode::Video;
        cfg.naming_preset = NamingRulePreset::Custom;
        cfg.autonumber_start = 12;
        cfg.video_resolution = VideoResolution::P1080;
        cfg.video_container = VideoContainer::Mov;

        let (args, _) = build_ytdlp_args(&cfg, &urls);
        assert!(args.windows(2).any(|w| w == ["--autonumber-start", "12"]));
        assert!(args.windows(2).any(|w| w == ["--merge-output-format", "mov"]));
        assert!(args.windows(2).any(|w| w == ["--remux-video", "mov"]));
        assert!(!args.contains(&"--embed-thumbnail".to_string()));
    }

    #[test]
    fn test_modular_enable_disable_and_all_disabled_fallback() {
        let mut cfg = sample_config();
        cfg.naming_preset = NamingRulePreset::Custom;
        cfg.modular_blocks = vec![
            NamingBlockItem::new(NamingBlock::CustomText("EP".to_string())),
            NamingBlockItem::new(NamingBlock::NumberSeq {
                source: NumberSeqSource::Autonumber,
                digits: 3,
                zero_pad: true,
            }),
            NamingBlockItem::new(NamingBlock::CustomText("_".to_string())),
            NamingBlockItem::new(NamingBlock::Title),
        ];

        // Disable EP and NumberSeq -> only "_影片標題.mp3"
        cfg.modular_blocks[0].enabled = false;
        cfg.modular_blocks[1].enabled = false;
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "_%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "_影片標題.mp3");
        assert!(!cfg.naming_preset.uses_autonumber(&cfg.modular_blocks));

        // Disable all -> fallback to %(title)s.%(ext)s
        cfg.modular_blocks[2].enabled = false;
        cfg.modular_blocks[3].enabled = false;
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "影片標題.mp3");

        // Re-enable EP and Title -> "EP影片標題.mp3"
        cfg.modular_blocks[0].enabled = true;
        cfg.modular_blocks[3].enabled = true;
        assert_eq!(
            compile_modular_template(&cfg.modular_blocks),
            "EP%(title)s.%(ext)s"
        );
        assert_eq!(preview_filename(&cfg), "EP影片標題.mp3");
    }

    #[test]
    fn test_paths_and_output_separation() {
        let urls = vec!["https://youtu.be/abc".to_string()];
        let mut cfg = sample_config();
        cfg.naming_preset = NamingRulePreset::Autonumber3;

        // Default: -P is pure physical root dir, -o uses %(playlist_title|.)s\<filename>
        let (args, _) = build_ytdlp_args(&cfg, &urls);
        assert!(args
            .windows(2)
            .any(|w| { w == ["-P", r"C:\Users\Test\Downloads\YTDownloader"] }));
        assert!(args.windows(2).any(|w| {
            w == ["-o", r"%(playlist_title|.)s\%(autonumber)03d - %(title)s.%(ext)s"]
        }));
        assert!(!args.contains(&"--output".to_string()));

        // Custom subfolder -> -P stays pure root dir, -o uses <sub_folder>\<filename>
        cfg.custom_subfolder = "MyPodcast/Test".to_string();
        let (args_sub, _) = build_ytdlp_args(&cfg, &urls);
        assert!(args_sub
            .windows(2)
            .any(|w| { w == ["-P", r"C:\Users\Test\Downloads\YTDownloader"] }));
        assert!(args_sub.windows(2).any(|w| {
            w == ["-o", r"MyPodcastTest\%(autonumber)03d - %(title)s.%(ext)s"]
        }));
    }

    #[test]
    fn test_multi_url_splitting_and_independent_autonumber() {
        let mut cfg = sample_config();
        cfg.urls_text = "\n  https://www.youtube.com/playlist?list=AAA  \n\nhttps://www.youtube.com/playlist?list=BBB\n".to_string();
        cfg.autonumber_start = 5;

        let urls = parse_urls(&cfg.urls_text);
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0], "https://www.youtube.com/playlist?list=AAA");
        assert_eq!(urls[1], "https://www.youtube.com/playlist?list=BBB");

        // Each URL generates its own independent ytdlp.exe invocation with independent autonumber-start
        let (args_a, _) = build_ytdlp_args(&cfg, &[urls[0].clone()]);
        let (args_b, _) = build_ytdlp_args(&cfg, &[urls[1].clone()]);

        assert_eq!(args_a.last().unwrap(), "https://www.youtube.com/playlist?list=AAA");
        assert_eq!(args_b.last().unwrap(), "https://www.youtube.com/playlist?list=BBB");
        assert!(!args_a.contains(&urls[1]));
        assert!(!args_b.contains(&urls[0]));
        assert!(args_a.windows(2).any(|w| w == ["--autonumber-start", "5"]));
        assert!(args_b.windows(2).any(|w| w == ["--autonumber-start", "5"]));
    }
}

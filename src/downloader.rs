use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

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
    Flac,
    Wav,
    Opus,
}

impl AudioFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Flac => "flac",
            AudioFormat::Wav => "wav",
            AudioFormat::Opus => "opus",
        }
    }

    pub fn supports_thumbnail(self) -> bool {
        !matches!(self, AudioFormat::Wav)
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
}

impl VideoContainer {
    pub fn as_str(self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "mp4",
            VideoContainer::Mkv => "mkv",
            VideoContainer::Webm => "webm",
        }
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
    pub auto_number: bool,
    pub autonumber_digits: u8,
    pub autonumber_start: u32,
    pub continue_dl: bool,
    pub ignore_errors: bool,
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

pub fn build_output_template(config: &DownloadConfig) -> String {
    let sub = config.custom_subfolder.trim();
    let prefix = if sub.is_empty() {
        "%(playlist_title&{}/|)s".to_string()
    } else {
        format!("{sub}/")
    };

    let filename = if config.auto_number {
        let digits = config.autonumber_digits.clamp(2, 5);
        format!("%(autonumber)0{digits}d - %(title)s.%(ext)s")
    } else {
        "%(title)s.%(ext)s".to_string()
    };

    let template = config.output_dir.join(format!("{prefix}{filename}"));
    template.to_string_lossy().to_string()
}

pub fn build_ytdlp_args(config: &DownloadConfig, urls: &[String]) -> (Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let ffmpeg_dir = ffmpeg_bin_dir(&config.base_dir);
    let out_template = build_output_template(config);

    let mut args: Vec<String> = vec![
        "--newline".to_string(),
        "--encoding".to_string(),
        "utf-8".to_string(),
        "--output".to_string(),
        out_template,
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

    if config.auto_number && config.autonumber_start != 1 {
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

            if config.audio_format.supports_thumbnail() {
                args.push("--embed-thumbnail".to_string());
            }
            args.extend([
                "--add-metadata".to_string(),
                "--extract-audio".to_string(),
                "--audio-format".to_string(),
                config.audio_format.as_str().to_string(),
                "--audio-quality".to_string(),
                quality_arg,
            ]);
        }
        DownloadMode::Video => {
            if let Some(h) = config.video_resolution.max_height() {
                args.extend([
                    "-f".to_string(),
                    format!("bv*[height<={h}]+ba/b[height<={h}]"),
                    "-S".to_string(),
                    format!("res:{h}"),
                ]);
            } else {
                args.extend(["-f".to_string(), "bv*+ba/b".to_string()]);
            }
            args.extend([
                "--embed-thumbnail".to_string(),
                "--add-metadata".to_string(),
                "--merge-output-format".to_string(),
                config.video_container.as_str().to_string(),
            ]);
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

pub fn start_download(config: DownloadConfig, tx: Sender<WorkerMsg>) {
    std::thread::spawn(move || {
        let exe = ytdlp_path(&config.base_dir);
        if !exe.is_file() {
            let _ = tx.send(WorkerMsg::Log(
                "[錯誤] 找不到 ytdlp.exe，請先初始化環境。".to_string(),
            ));
            let _ = tx.send(WorkerMsg::DownloadFinished(false));
            return;
        }

        let urls: Vec<String> = config
            .urls_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        if urls.is_empty() {
            let _ = tx.send(WorkerMsg::Log(
                "[錯誤] 請輸入至少一個有效的網址。".to_string(),
            ));
            let _ = tx.send(WorkerMsg::DownloadFinished(false));
            return;
        }

        if let Err(e) = fs::create_dir_all(&config.output_dir) {
            let _ = tx.send(WorkerMsg::Log(format!(
                "[錯誤] 無法建立輸出資料夾 {}: {e}",
                config.output_dir.display()
            )));
            let _ = tx.send(WorkerMsg::DownloadFinished(false));
            return;
        }

        let (args, notes) = build_ytdlp_args(&config, &urls);
        for note in notes {
            let _ = tx.send(WorkerMsg::Log(note));
        }

        let _ = tx.send(WorkerMsg::DownloadStatus("正在下載中...".to_string()));
        let _ = tx.send(WorkerMsg::Log(format!(
            "[開始] 共 {} 個目標網址，輸出至: {}",
            urls.len(),
            config.output_dir.display()
        )));

        let mut cmd = Command::new(&exe);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                let stdout_handle = child.stdout.take().map(|stdout| {
                    let tx_out = tx.clone();
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().map_while(Result::ok) {
                            if let Some(pct) = parse_progress_percentage(&line) {
                                let _ = tx_out.send(WorkerMsg::DownloadProgress(pct));
                            }
                            let _ = tx_out.send(WorkerMsg::Log(line));
                        }
                    })
                });

                let stderr_handle = child.stderr.take().map(|stderr| {
                    let tx_err = tx.clone();
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            let _ = tx_err.send(WorkerMsg::Log(format!("[stderr] {line}")));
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

                if success {
                    let _ = tx.send(WorkerMsg::DownloadProgress(1.0));
                    let _ = tx.send(WorkerMsg::DownloadStatus("下載完成！".to_string()));
                    let _ = tx.send(WorkerMsg::Log("[完成] 所有下載任務已順利完成。".to_string()));
                } else {
                    let _ = tx.send(WorkerMsg::DownloadStatus(
                        "下載結束（部分或全部任務失敗）".to_string(),
                    ));
                    let _ = tx.send(WorkerMsg::Log(
                        "[失敗] yt-dlp 回傳非零狀態碼，請檢查上方日誌訊息。".to_string(),
                    ));
                }
                let _ = tx.send(WorkerMsg::DownloadFinished(success));
            }
            Err(e) => {
                let _ = tx.send(WorkerMsg::DownloadStatus("啟動失敗".to_string()));
                let _ = tx.send(WorkerMsg::Log(format!("[錯誤] 無法啟動 ytdlp.exe: {e}")));
                let _ = tx.send(WorkerMsg::DownloadFinished(false));
            }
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
            auto_number: true,
            autonumber_digits: 4,
            autonumber_start: 1,
            continue_dl: true,
            ignore_errors: true,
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
    fn test_build_output_template_digits_and_custom() {
        let mut cfg = sample_config();
        cfg.autonumber_digits = 2;
        assert!(build_output_template(&cfg)
            .contains("%(playlist_title&{}/|)s%(autonumber)02d - %(title)s.%(ext)s"));

        cfg.autonumber_digits = 5;
        assert!(build_output_template(&cfg)
            .contains("%(playlist_title&{}/|)s%(autonumber)05d - %(title)s.%(ext)s"));

        cfg.custom_subfolder = "MyMusic".to_string();
        cfg.auto_number = false;
        assert!(build_output_template(&cfg).contains("MyMusic/%(title)s.%(ext)s"));
    }

    #[test]
    fn test_build_args_audio_formats_and_quality() {
        let mut cfg = sample_config();
        cfg.audio_format = AudioFormat::Flac;
        cfg.audio_quality = AudioQuality::BestLossless;
        cfg.autonumber_start = 10;
        let urls = vec!["https://youtu.be/abc?list=123&index=1".to_string()];
        let (args, _) = build_ytdlp_args(&cfg, &urls);

        assert!(args.windows(2).any(|w| w == ["--audio-format", "flac"]));
        assert!(args.windows(2).any(|w| w == ["--audio-quality", "0"]));
        assert!(args.windows(2).any(|w| w == ["--autonumber-start", "10"]));
        assert!(args.contains(&"--embed-thumbnail".to_string()));

        cfg.audio_format = AudioFormat::Wav;
        let (wav_args, _) = build_ytdlp_args(&cfg, &urls);
        assert!(!wav_args.contains(&"--embed-thumbnail".to_string()));
    }

    #[test]
    fn test_build_args_video_resolution_and_container() {
        let mut cfg = sample_config();
        cfg.mode = DownloadMode::Video;
        cfg.video_container = VideoContainer::Mkv;
        cfg.video_resolution = VideoResolution::P1080;
        let urls = vec!["https://youtu.be/abc".to_string()];
        let (args, _) = build_ytdlp_args(&cfg, &urls);

        assert!(args
            .windows(2)
            .any(|w| w == ["-f", "bv*[height<=1080]+ba/b[height<=1080]"]));
        assert!(args.windows(2).any(|w| w == ["-S", "res:1080"]));
        assert!(args
            .windows(2)
            .any(|w| w == ["--merge-output-format", "mkv"]));
    }
}

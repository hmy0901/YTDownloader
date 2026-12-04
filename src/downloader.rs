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
    Mp3,
    Mp4,
    BestQuality,
    SubtitlesOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioQuality {
    K192,
    K320,
    Custom,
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
    pub audio_quality: AudioQuality,
    pub custom_bitrate: String,
    pub cookie_source: CookieSource,
    pub custom_cookie_file: Option<PathBuf>,
    pub auto_number: bool,
    pub continue_dl: bool,
    pub ignore_errors: bool,
}

fn parse_progress_percentage(line: &str) -> Option<f32> {
    // yt-dlp --newline outputs lines like:
    // [download]  45.2% of ~ 12.34MiB at  1.23MiB/s ETA 00:05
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
        // When single video, playlist_title is empty/NA so %(playlist_title&{}/|)s evaluates to empty (no NA folder).
        "%(playlist_title&{}/|)s".to_string()
    } else {
        format!("{sub}/")
    };

    let filename = if config.auto_number {
        "%(autonumber)04d - %(title)s.%(ext)s"
    } else {
        "%(title)s.%(ext)s"
    };

    let template = config.output_dir.join(format!("{prefix}{filename}"));
    template.to_string_lossy().to_string()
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
            let _ = tx.send(WorkerMsg::Log("[錯誤] 請輸入至少一個有效的網址。".to_string()));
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

        let ffmpeg_dir = ffmpeg_bin_dir(&config.base_dir);
        let out_template = build_output_template(&config);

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

        if config.continue_dl {
            args.push("--continue".to_string());
        }
        if config.ignore_errors {
            args.push("--ignore-errors".to_string());
        }

        // Cookies handling
        match config.cookie_source {
            CookieSource::AutoLocal => {
                let local_cookie = config.base_dir.join("cookies.txt");
                if local_cookie.is_file() {
                    let _ = tx.send(WorkerMsg::Log(format!(
                        "[設定] 偵測到同目錄 cookies.txt，已自動套用。"
                    )));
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
                        let _ = tx.send(WorkerMsg::Log(
                            "[警告] 指定的 Cookies 檔案不存在，將不使用 Cookies 繼續。".to_string(),
                        ));
                    }
                }
            }
        }

        // Mode-specific options
        match config.mode {
            DownloadMode::Mp3 => {
                let bitrate = match config.audio_quality {
                    AudioQuality::K192 => "192".to_string(),
                    AudioQuality::K320 => "320".to_string(),
                    AudioQuality::Custom => {
                        let trimmed = config.custom_bitrate.trim();
                        if trimmed.is_empty() || trimmed.parse::<u32>().is_err() {
                            "192".to_string()
                        } else {
                            trimmed.to_string()
                        }
                    }
                };
                args.extend([
                    "--embed-thumbnail".to_string(),
                    "--add-metadata".to_string(),
                    "--extract-audio".to_string(),
                    "--audio-format".to_string(),
                    "mp3".to_string(),
                    "--audio-quality".to_string(),
                    format!("{bitrate}K"),
                ]);
            }
            DownloadMode::Mp4 => {
                args.extend([
                    "--embed-thumbnail".to_string(),
                    "--add-metadata".to_string(),
                    "--merge-output-format".to_string(),
                    "mp4".to_string(),
                ]);
            }
            DownloadMode::BestQuality => {
                args.extend([
                    "-f".to_string(),
                    "bv*+ba/b".to_string(),
                    "--embed-thumbnail".to_string(),
                    "--add-metadata".to_string(),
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

        for u in &urls {
            args.push(u.clone());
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
    fn test_build_output_template_default_and_custom() {
        let mut cfg = DownloadConfig {
            base_dir: PathBuf::from("C:\\Tools"),
            urls_text: String::new(),
            output_dir: PathBuf::from("C:\\Users\\Test\\Downloads\\YTDownloader"),
            custom_subfolder: String::new(),
            mode: DownloadMode::Mp3,
            audio_quality: AudioQuality::K192,
            custom_bitrate: String::new(),
            cookie_source: CookieSource::AutoLocal,
            custom_cookie_file: None,
            auto_number: true,
            continue_dl: true,
            ignore_errors: true,
        };
        let tmpl = build_output_template(&cfg);
        assert!(tmpl.contains("%(playlist_title&{}/|)s%(autonumber)04d - %(title)s.%(ext)s"));

        cfg.custom_subfolder = "MyMusic".to_string();
        cfg.auto_number = false;
        let tmpl2 = build_output_template(&cfg);
        assert!(tmpl2.contains("MyMusic/%(title)s.%(ext)s"));
    }
}


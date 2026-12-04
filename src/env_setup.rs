use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const YTDLP_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
pub const FFMPEG_ZIP_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

#[derive(Debug, Clone)]
pub enum WorkerMsg {
    Log(String),
    EnvProgress { label: String, progress: f32 },
    EnvFinished { ok: bool, ytdlp_ok: bool, ffmpeg_ok: bool },
    DownloadStarted(u32),
    DownloadProgress(f32),
    DownloadStatus(String),
    DownloadFinished { cancelled: bool },
    UpdateFinished(bool),
}

pub fn get_base_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn ytdlp_path(base_dir: &Path) -> PathBuf {
    base_dir.join("ytdlp.exe")
}

pub fn ffmpeg_bin_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("ffmpeg").join("bin")
}

pub fn ffmpeg_exe_path(base_dir: &Path) -> PathBuf {
    ffmpeg_bin_dir(base_dir).join("ffmpeg.exe")
}

pub fn ffprobe_exe_path(base_dir: &Path) -> PathBuf {
    ffmpeg_bin_dir(base_dir).join("ffprobe.exe")
}

pub fn check_env(base_dir: &Path) -> (bool, bool) {
    let ytdlp_ok = ytdlp_path(base_dir).is_file();
    let ffmpeg_ok = ffmpeg_exe_path(base_dir).is_file() && ffprobe_exe_path(base_dir).is_file();
    (ytdlp_ok, ffmpeg_ok)
}

pub fn default_download_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        PathBuf::from(profile).join("Downloads").join("YTDownloader")
    } else {
        get_base_dir().join("Downloads")
    }
}

fn download_file_with_progress(
    url: &str,
    dest: &Path,
    label: &str,
    tx: &Sender<WorkerMsg>,
) -> Result<(), String> {
    let _ = tx.send(WorkerMsg::Log(format!("[環境初始化] 開始下載 {label}...")));
    let _ = tx.send(WorkerMsg::EnvProgress {
        label: format!("正在下載 {label}..."),
        progress: 0.0,
    });

    let resp = ureq::get(url)
        .set("User-Agent", "YTDownloader/7.4.2")
        .call()
        .map_err(|e| format!("下載 {label} 失敗: {e}"))?;

    let total_size: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok());

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗: {e}"))?;
    }

    let tmp_dest = dest.with_extension("downloading");
    let mut file = File::create(&tmp_dest).map_err(|e| format!("建立暫存檔失敗: {e}"))?;
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_reported_pct: i32 = -1;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("讀取網路串流失敗: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("寫入檔案失敗: {e}"))?;
        downloaded += n as u64;

        if let Some(total) = total_size {
            if total > 0 {
                let pct = (downloaded as f32 / total as f32).clamp(0.0, 1.0);
                let pct_int = (pct * 100.0) as i32;
                if pct_int != last_reported_pct {
                    last_reported_pct = pct_int;
                    let mb_done = downloaded as f64 / (1024.0 * 1024.0);
                    let mb_total = total as f64 / (1024.0 * 1024.0);
                    let _ = tx.send(WorkerMsg::EnvProgress {
                        label: format!(
                            "正在下載 {label} ({pct_int}% - {mb_done:.1} / {mb_total:.1} MB)"
                        ),
                        progress: pct,
                    });
                }
            }
        }
    }

    drop(file);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp_dest, dest).map_err(|e| format!("重新命名檔案失敗: {e}"))?;
    let _ = tx.send(WorkerMsg::Log(format!("[環境初始化] {label} 下載完成。")));
    Ok(())
}

fn extract_ffmpeg_from_zip(
    zip_path: &Path,
    bin_dir: &Path,
    tx: &Sender<WorkerMsg>,
) -> Result<(), String> {
    let _ = tx.send(WorkerMsg::EnvProgress {
        label: "正在解壓縮 ffmpeg.exe 與 ffprobe.exe...".to_string(),
        progress: 0.95,
    });
    let _ = tx.send(WorkerMsg::Log(
        "[環境初始化] 正在從壓縮包提取 ffmpeg.exe 與 ffprobe.exe...".to_string(),
    ));

    fs::create_dir_all(bin_dir).map_err(|e| format!("建立 ffmpeg\\bin 目錄失敗: {e}"))?;

    let file = File::open(zip_path).map_err(|e| format!("開啟 zip 失敗: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("讀取 zip 失敗: {e}"))?;

    let mut found_ffmpeg = false;
    let mut found_ffprobe = false;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("讀取 zip 項目失敗: {e}"))?;
        let name = entry.name().replace('\\', "/");

        let target_name = if name.ends_with("/bin/ffmpeg.exe") {
            found_ffmpeg = true;
            Some("ffmpeg.exe")
        } else if name.ends_with("/bin/ffprobe.exe") {
            found_ffprobe = true;
            Some("ffprobe.exe")
        } else {
            None
        };

        if let Some(fname) = target_name {
            let out_path = bin_dir.join(fname);
            let mut out_file =
                File::create(&out_path).map_err(|e| format!("建立 {fname} 失敗: {e}"))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("寫入 {fname} 失敗: {e}"))?;
            let _ = tx.send(WorkerMsg::Log(format!(
                "[環境初始化] 已解壓 {fname} -> {}",
                out_path.display()
            )));
        }
    }

    if !found_ffmpeg || !found_ffprobe {
        return Err("壓縮包中找不到預期的 ffmpeg.exe 或 ffprobe.exe".to_string());
    }

    Ok(())
}

pub fn initialize_environment(base_dir: PathBuf, tx: Sender<WorkerMsg>) {
    std::thread::spawn(move || {
        let (mut ytdlp_ok, mut ffmpeg_ok) = check_env(&base_dir);
        let mut all_ok = true;

        if !ytdlp_ok {
            let dest = ytdlp_path(&base_dir);
            match download_file_with_progress(YTDLP_URL, &dest, "ytdlp.exe", &tx) {
                Ok(()) => ytdlp_ok = true,
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Log(format!("[錯誤] {e}")));
                    all_ok = false;
                }
            }
        }

        if !ffmpeg_ok {
            let zip_dest = base_dir.join("ffmpeg_tmp.zip");
            match download_file_with_progress(
                FFMPEG_ZIP_URL,
                &zip_dest,
                "FFmpeg (Windows 64-bit GPL)",
                &tx,
            ) {
                Ok(()) => {
                    let bin_dir = ffmpeg_bin_dir(&base_dir);
                    match extract_ffmpeg_from_zip(&zip_dest, &bin_dir, &tx) {
                        Ok(()) => ffmpeg_ok = true,
                        Err(e) => {
                            let _ = tx.send(WorkerMsg::Log(format!("[錯誤] {e}")));
                            all_ok = false;
                        }
                    }
                    let _ = fs::remove_file(&zip_dest);
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Log(format!("[錯誤] {e}")));
                    all_ok = false;
                }
            }
        }

        let _ = tx.send(WorkerMsg::EnvFinished {
            ok: all_ok && ytdlp_ok && ffmpeg_ok,
            ytdlp_ok,
            ffmpeg_ok,
        });
    });
}

pub fn update_ytdlp(base_dir: PathBuf, tx: Sender<WorkerMsg>) {
    std::thread::spawn(move || {
        let exe = ytdlp_path(&base_dir);
        if !exe.is_file() {
            let _ = tx.send(WorkerMsg::Log(
                "[更新] 找不到 ytdlp.exe，請先執行環境初始化。".to_string(),
            ));
            let _ = tx.send(WorkerMsg::UpdateFinished(false));
            return;
        }

        let _ = tx.send(WorkerMsg::Log("[更新] 正在檢查 ytdlp.exe 更新...".to_string()));
        let mut cmd = Command::new(&exe);
        cmd.arg("-U")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let tx_out = tx.clone();
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().map_while(Result::ok) {
                            let _ = tx_out.send(WorkerMsg::Log(line));
                        }
                    });
                }
                if let Some(stderr) = child.stderr.take() {
                    let tx_err = tx.clone();
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            let _ = tx_err.send(WorkerMsg::Log(line));
                        }
                    });
                }
                let success = child.wait().map(|s| s.success()).unwrap_or(false);
                let _ = tx.send(WorkerMsg::UpdateFinished(success));
            }
            Err(e) => {
                let _ = tx.send(WorkerMsg::Log(format!("[錯誤] 無法執行 ytdlp.exe: {e}")));
                let _ = tx.send(WorkerMsg::UpdateFinished(false));
            }
        }
    });
}

pub fn create_desktop_shortcut() -> Result<PathBuf, String> {
    let exe_path =
        std::env::current_exe().map_err(|e| format!("無法取得執行檔路徑: {e}"))?;
    let work_dir = exe_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let exe_str = exe_path.to_string_lossy().replace('\'', "''");
    let work_str = work_dir.to_string_lossy().replace('\'', "''");

    let ps_script = format!(
        "$desktop = [Environment]::GetFolderPath('Desktop'); \
         $lnk = Join-Path $desktop 'YTDownloader.lnk'; \
         $ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut($lnk); \
         $sc.TargetPath = '{exe_str}'; \
         $sc.WorkingDirectory = '{work_str}'; \
         $sc.Description = 'YTDownloader GUI'; \
         $sc.Save(); \
         Write-Output $lnk"
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("執行 PowerShell 建立捷徑失敗: {e}"))?;

    if output.status.success() {
        let out_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(PathBuf::from(out_path))
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("建立桌面捷徑失敗: {err}"))
    }
}

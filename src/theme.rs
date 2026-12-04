use eframe::egui::{
    self, Color32, FontId, Margin, Rect, RichText, Rounding, Sense, Stroke, Ui,
};

/// Modern Windows 11 inspired colour palette (dark / light).
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub accent: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    pub btn_active: Color32,
    pub input_bg: Color32,
    pub log_bg: Color32,
    pub track: Color32,
    pub ok_bg: Color32,
    pub ok_fg: Color32,
    pub warn_bg: Color32,
    pub warn_fg: Color32,
    pub err_bg: Color32,
    pub err_fg: Color32,
    pub amber: Color32,
    pub blue: Color32,
    pub danger: Color32,
    log_success: Color32,
    log_error: Color32,
    log_task: Color32,
    log_warn: Color32,
    log_normal: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Palette {
    pub const fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: rgb(0x181A1F),
                card: rgb(0x21242B),
                border: rgb(0x303540),
                text: rgb(0xE8EAEE),
                text_weak: rgb(0x9AA3B2),
                accent: rgb(0xFF3B4E),
                btn: rgb(0x2B2F38),
                btn_hover: rgb(0x353A45),
                btn_active: rgb(0x404655),
                input_bg: rgb(0x1A1D23),
                log_bg: rgb(0x13151A),
                track: rgb(0x2B2F38),
                ok_bg: rgb(0x1D3B2B),
                ok_fg: rgb(0x66D9A0),
                warn_bg: rgb(0x45361A),
                warn_fg: rgb(0xFFC95E),
                err_bg: rgb(0x4A1F26),
                err_fg: rgb(0xFF8A96),
                amber: rgb(0xF5A524),
                blue: rgb(0x3B82F6),
                danger: rgb(0xFF5468),
                log_success: rgb(0x5FD38D),
                log_error: rgb(0xFF6B7A),
                log_task: rgb(0x4FC3F7),
                log_warn: rgb(0xFFC857),
                log_normal: rgb(0xC9CED8),
            }
        } else {
            Self {
                dark,
                bg: rgb(0xF4F6F9),
                card: rgb(0xFFFFFF),
                border: rgb(0xDCE1E8),
                text: rgb(0x2B3340),
                text_weak: rgb(0x6B7686),
                accent: rgb(0xE6283B),
                btn: rgb(0xEEF1F5),
                btn_hover: rgb(0xE3E8EF),
                btn_active: rgb(0xD8DFE8),
                input_bg: rgb(0xF7F9FB),
                log_bg: rgb(0xFAFBFD),
                track: rgb(0xE6EAF0),
                ok_bg: rgb(0xDDF5E6),
                ok_fg: rgb(0x1E7B45),
                warn_bg: rgb(0xFFF1CC),
                warn_fg: rgb(0x8A5A00),
                err_bg: rgb(0xFDE3E5),
                err_fg: rgb(0xB3202F),
                amber: rgb(0xF5A524),
                blue: rgb(0x2F6FE0),
                danger: rgb(0xD92D3F),
                log_success: rgb(0x1E7B45),
                log_error: rgb(0xC62839),
                log_task: rgb(0x0B7FAB),
                log_warn: rgb(0x946200),
                log_normal: rgb(0x3A4352),
            }
        }
    }

    pub fn log_color(&self, kind: LogKind) -> Color32 {
        match kind {
            LogKind::Success => self.log_success,
            LogKind::Error => self.log_error,
            LogKind::Task => self.log_task,
            LogKind::Warn => self.log_warn,
            LogKind::Normal => self.log_normal,
        }
    }
}

/// Apply the full modern theme (colours, rounding and spacing).
/// Only called when the effective theme actually changes, so idle frames stay free.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = Palette::new(dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.input_bg;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn_fg;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 90);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);

    let rounding = Rounding::same(6.0);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.noninteractive.rounding = rounding;

    v.widgets.inactive.bg_fill = p.btn;
    v.widgets.inactive.weak_bg_fill = p.btn;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.rounding = rounding;

    v.widgets.hovered.bg_fill = p.btn_hover;
    v.widgets.hovered.weak_bg_fill = p.btn_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    v.widgets.hovered.rounding = rounding;

    v.widgets.active.bg_fill = p.btn_active;
    v.widgets.active.weak_bg_fill = p.btn_active;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.text);
    v.widgets.active.rounding = rounding;

    v.widgets.open.bg_fill = p.btn_hover;
    v.widgets.open.weak_bg_fill = p.btn_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.open.rounding = rounding;

    ctx.style_mut(|s| {
        s.visuals = v;
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.window_margin = Margin::same(14.0);
        s.spacing.menu_margin = Margin::same(8.0);
    });
}

/// Rounded card container (radius 8) with subtle border.
pub fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(8.0)
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).strong().size(15.5).color(p.accent));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PillState {
    Ready,
    Busy,
    Missing,
}

pub fn status_pill(ui: &mut Ui, p: &Palette, name: &str, state: PillState) {
    let (bg, fg, suffix) = match state {
        PillState::Ready => (p.ok_bg, p.ok_fg, "就緒"),
        PillState::Busy => (p.warn_bg, p.warn_fg, "初始化中"),
        PillState::Missing => (p.err_bg, p.err_fg, "缺少"),
    };
    egui::Frame::none()
        .fill(bg)
        .rounding(12.0)
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("● {name} {suffix}"))
                    .color(fg)
                    .size(12.5)
                    .strong(),
            );
        });
}

/// Segmented toggle (one button per option, selected one filled with accent).
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: &Palette,
    value: &mut T,
    options: &[(T, &str)],
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (opt, label) in options {
            let selected = *value == *opt;
            let (fill, fg) = if selected {
                (p.accent, Color32::WHITE)
            } else {
                (p.btn, p.text)
            };
            let btn = egui::Button::new(RichText::new(*label).color(fg).strong())
                .fill(fill)
                .rounding(6.0)
                .min_size(egui::vec2(120.0, 30.0));
            if ui.add(btn).clicked() {
                *value = *opt;
            }
        }
    });
}

/// Equal-size semantic action button (primary / secondary / outline).
pub fn action_button(
    ui: &mut Ui,
    enabled: bool,
    text: &str,
    fill: Color32,
    fg: Color32,
    stroke: Stroke,
) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).color(fg).strong().size(14.5))
        .fill(fill)
        .stroke(stroke)
        .rounding(6.0)
        .min_size(egui::vec2(120.0, 36.0));
    ui.add_enabled(enabled, btn)
}

/// Tall rounded progress bar with centred text and smooth fill animation.
pub fn progress_bar(ui: &mut Ui, p: &Palette, progress: f32, text: &str, fill: Color32) {
    let height = 26.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(60.0), height),
        Sense::hover(),
    );
    let shown = ui.ctx().animate_value_with_time(
        egui::Id::new("download_progress_anim"),
        progress.clamp(0.0, 1.0),
        0.15,
    );

    let painter = ui.painter();
    let radius = height / 2.0;
    painter.rect(rect, radius, p.track, Stroke::new(1.0_f32, p.border));

    if shown > 0.001 {
        let fill_w = (rect.width() * shown).max(height).min(rect.width());
        let fill_rect = Rect::from_min_size(rect.min, egui::vec2(fill_w, height));
        painter.rect_filled(fill_rect, radius, fill);
    }

    let text_color = if shown > 0.5 { Color32::WHITE } else { p.text };
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(13.0), text_color);
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, text_color);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogKind {
    Success,
    Error,
    Task,
    Warn,
    Normal,
}

/// Classify a log line by its prefix tags for terminal-style colouring.
pub fn classify_log(line: &str) -> LogKind {
    if line.contains("[錯誤]") || line.contains("[已停止]") || line.contains("[失敗]") {
        LogKind::Error
    } else if line.contains("[完成]") || line.contains("下載完成") {
        LogKind::Success
    } else if line.contains("[警告]")
        || line.contains("[暫停]")
        || line.contains("[stderr]")
        || line.contains("[環境初始化]")
    {
        LogKind::Warn
    } else if line.starts_with("[任務 #") {
        LogKind::Task
    } else {
        LogKind::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_log_prefixes() {
        assert_eq!(classify_log("[完成] 全部 3 個任務已順利完成。"), LogKind::Success);
        assert_eq!(classify_log("[任務 #2] 下載完成。"), LogKind::Success);
        assert_eq!(classify_log("[錯誤] 找不到 ytdlp.exe"), LogKind::Error);
        assert_eq!(classify_log("[已停止] 使用者已手動中止下載任務"), LogKind::Error);
        assert_eq!(classify_log("[任務 #1] [失敗] yt-dlp 回傳非零狀態碼。"), LogKind::Error);
        assert_eq!(classify_log("[環境初始化] 開始下載 ytdlp.exe..."), LogKind::Warn);
        assert_eq!(classify_log("[任務 #1] [stderr] WARNING"), LogKind::Warn);
        assert_eq!(classify_log("[任務 #1] [download] 45.0% of 10MiB"), LogKind::Task);
        assert_eq!(classify_log("工作目錄: C:\\Tools"), LogKind::Normal);
    }

    #[test]
    fn test_palettes_follow_spec() {
        let d = Palette::new(true);
        assert_eq!(d.bg, Color32::from_rgb(0x18, 0x1A, 0x1F));
        assert_eq!(d.card, Color32::from_rgb(0x21, 0x24, 0x2B));
        assert_eq!(d.border, Color32::from_rgb(0x30, 0x35, 0x40));
        assert_eq!(d.accent, Color32::from_rgb(0xFF, 0x3B, 0x4E));
        let l = Palette::new(false);
        assert_eq!(l.bg, Color32::from_rgb(0xF4, 0xF6, 0xF9));
        assert_eq!(l.card, Color32::WHITE);
        assert_eq!(l.border, Color32::from_rgb(0xDC, 0xE1, 0xE8));
    }
}

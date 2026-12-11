//! Application state, event loop and background services.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::audio;
use crate::ntp::{self, NtpResult};
use crate::panels;
use crate::settings::Settings;
use crate::theme;
use crate::timefmt;
use crate::win;

pub struct Stopwatch {
    pub running: bool,
    pub elapsed: Duration,
    started: Option<Instant>,
}

impl Stopwatch {
    pub fn new() -> Self {
        Self {
            running: false,
            elapsed: Duration::ZERO,
            started: None,
        }
    }

    pub fn total(&self) -> Duration {
        match self.started {
            Some(t) if self.running => self.elapsed + t.elapsed(),
            _ => self.elapsed,
        }
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.elapsed = self.total();
            self.running = false;
            self.started = None;
        } else {
            self.running = true;
            self.started = Some(Instant::now());
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.elapsed = Duration::ZERO;
        self.started = None;
    }
}

pub struct Countdown {
    pub total: Duration,
    pub remaining: Duration,
    deadline: Option<Instant>,
    pub finished: bool,
}

impl Countdown {
    pub fn new(total: Duration) -> Self {
        Self {
            total,
            remaining: total,
            deadline: None,
            finished: false,
        }
    }

    pub fn running(&self) -> bool {
        self.deadline.is_some()
    }

    pub fn remaining(&self) -> Duration {
        match self.deadline {
            Some(d) => d.saturating_duration_since(Instant::now()),
            None => self.remaining,
        }
    }

    pub fn set_total(&mut self, total: Duration) {
        self.total = total;
        if !self.running() {
            self.remaining = total;
            self.finished = false;
        }
    }

    pub fn toggle(&mut self) {
        if let Some(deadline) = self.deadline {
            self.remaining = deadline.saturating_duration_since(Instant::now());
            self.deadline = None;
            return;
        }
        if self.remaining.is_zero() {
            self.remaining = self.total;
        }
        self.finished = false;
        self.deadline = Some(Instant::now() + self.remaining);
    }

    pub fn reset(&mut self) {
        self.deadline = None;
        self.remaining = self.total;
        self.finished = false;
    }

    fn poll(&mut self) -> bool {
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                self.deadline = None;
                self.remaining = Duration::ZERO;
                self.finished = true;
                return true;
            }
        }
        false
    }
}

const TRAY_MENU_SIZE: [f32; 2] = [196.0, 148.0];
const TRAY_MENU_GRACE: Duration = Duration::from_millis(250);

/// Smallest window the card may scale down to, in logical points.
pub const MIN_W: f32 = 48.0;
pub const MIN_H: f32 = 24.0;

/// The only corners that resize the card: scaling stays diagonal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Nw,
    Ne,
    Sw,
    Se,
}

impl Corner {
    fn east(self) -> bool {
        matches!(self, Corner::Ne | Corner::Se)
    }

    fn south(self) -> bool {
        matches!(self, Corner::Sw | Corner::Se)
    }
}

/// A window edge that can be grabbed to scale the card proportionally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    North,
    South,
    East,
    West,
}

/// Anything grabbable at the window perimeter: a corner or an edge. Every
/// grab scales the whole card; only the anchor point differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Corner(Corner),
    Edge(Edge),
}

/// A live scale: the window keeps its aspect ratio, so the clock always
/// fills it instead of leaving uneven slack at the top and bottom.
/// `current` is the smoothed size actually applied; it chases the pointer
/// target so a fast flick never jumps the window in one frame.
#[derive(Clone, Copy, Debug)]
struct ResizeState {
    grab: Grab,
    origin_cursor: (i32, i32),
    /// Physical window rectangle: left, top, width, height.
    origin: (i32, i32, i32, i32),
    current: (f32, f32),
}

/// A live custom move: the window follows the pointer in physical pixels while
/// the left button is held, so the clock keeps ticking during the drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DragState {
    origin_cursor: (i32, i32),
    origin_window: (i32, i32),
}

fn drag_target(
    origin_window: (i32, i32),
    origin_cursor: (i32, i32),
    cursor: (i32, i32),
) -> (i32, i32) {
    (
        origin_window.0 + (cursor.0 - origin_cursor.0),
        origin_window.1 + (cursor.1 - origin_cursor.1),
    )
}

fn resize_target(
    width: f32,
    height: f32,
    dx: f32,
    dy: f32,
    grab: Grab,
    min_width: f32,
    min_height: f32,
) -> (f32, f32) {
    if width <= 0.0 || height <= 0.0 {
        return (min_width.max(1.0), min_height.max(1.0));
    }
    let scale = match grab {
        Grab::Corner(corner) => {
            // Project the pointer motion onto the corner diagonal: one smooth
            // axis, no switch between horizontal and vertical scaling.
            let sx = if corner.east() { 1.0 } else { -1.0 };
            let sy = if corner.south() { 1.0 } else { -1.0 };
            let diagonal = (width * width + height * height).sqrt();
            let along = (dx * sx * width + dy * sy * height) / diagonal;
            1.0 + along / diagonal
        }
        Grab::Edge(Edge::East) => (width + dx) / width,
        Grab::Edge(Edge::West) => (width - dx) / width,
        Grab::Edge(Edge::South) => (height + dy) / height,
        Grab::Edge(Edge::North) => (height - dy) / height,
    };
    let min_scale = (min_width / width).max(min_height / height);
    let scale = scale.max(min_scale).max(0.01);
    (width * scale, height * scale)
}

fn resize_origin(
    origin: (i32, i32, i32, i32),
    grab: Grab,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let (x, y, origin_width, origin_height) = origin;
    match grab {
        Grab::Corner(corner) => {
            let x = if corner.east() {
                x
            } else {
                x + origin_width - width
            };
            let y = if corner.south() {
                y
            } else {
                y + origin_height - height
            };
            (x, y)
        }
        Grab::Edge(Edge::East) => (x, y + (origin_height - height) / 2),
        Grab::Edge(Edge::West) => (x + origin_width - width, y + (origin_height - height) / 2),
        Grab::Edge(Edge::South) => (x + (origin_width - width) / 2, y),
        Grab::Edge(Edge::North) => (x + (origin_width - width) / 2, y + origin_height - height),
    }
}

const SIZE_ANIM_MS: u64 = 200;

/// An eased window-size transition. Fits, settings open/close and wheel zoom
/// all route through here so the card never teleports to a new size.
#[derive(Clone, Copy, Debug)]
struct SizeAnim {
    from: egui::Vec2,
    to: egui::Vec2,
    from_pos: Option<egui::Pos2>,
    to_pos: Option<egui::Pos2>,
    started: Instant,
}

impl SizeAnim {
    fn at(&self, now: Instant) -> (egui::Vec2, Option<egui::Pos2>, bool) {
        let t = (now.saturating_duration_since(self.started).as_millis() as f32
            / SIZE_ANIM_MS as f32)
            .clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        let size = self.from + (self.to - self.from) * e;
        let pos = match (self.from_pos, self.to_pos) {
            (Some(a), Some(b)) => Some(a.lerp(b, e)),
            _ => None,
        };
        (size, pos, t >= 1.0)
    }
}

pub struct TimeHudApp {
    pub s: Settings,
    hwnd: isize,
    tray: Option<TrayIcon>,
    tray_rx: Receiver<TrayIconEvent>,
    tray_menu_open: bool,
    tray_menu_pos: egui::Pos2,
    tray_shaped: bool,
    opened_at: Instant,
    was_focused: bool,

    pub show_settings: bool,
    pub cjk_loaded: bool,
    drag: Option<DragState>,
    resize: Option<ResizeState>,

    ntp_rx: Option<Receiver<Result<NtpResult, String>>>,
    pub offset_ms: i64,
    sync_failures: u32,
    hidden: bool,

    pub stopwatch: Stopwatch,
    pub timers: Vec<Countdown>,

    last_chime_key: String,
    last_ntp: Instant,
    dirty: bool,
    dirty_since: Instant,
    pre_settings_size: Option<egui::Vec2>,
    size_anim: Option<SizeAnim>,
    fit_after_anim: bool,
    pub(crate) restore_grace: u8,
    pub fit_pending: bool,
    /// Refit preserving the current clock point size (format/font change),
    /// instead of measuring against the window-filling size (first fit).
    pub fit_preserve: bool,
    /// Smallest window (logical points) whose content still fits: the clock
    /// at its minimum size. Manual resizing stops here instead of clipping.
    pub min_w_dyn: f32,
    pub min_h_dyn: f32,
    manual_resized: bool,
    pub last_clock_size: f32,
    seen_time_format: String,
    seen_clock_font: crate::settings::ClockFont,
    pub chrome_alpha: f32,
}

fn hwnd_from(cc: &eframe::CreationContext<'_>) -> isize {
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

/// Wait between automatic syncs after a successful sample.
const SYNC_OK_AFTER: Duration = Duration::from_secs(60 * 60);

/// Backoff after consecutive failures: 15 s, 60 s, then five minutes.
fn retry_after(failures: u32) -> Duration {
    match failures {
        0 => SYNC_OK_AFTER,
        1 => Duration::from_secs(15),
        2 => Duration::from_secs(60),
        _ => Duration::from_secs(5 * 60),
    }
}

fn needs_fit(size: Option<[f32; 2]>, layout_version: Option<u32>) -> bool {
    size.is_none() || layout_version != Some(6)
}

fn sync_due(rx_active: bool, last_attempt: Instant, failures: u32, now: Instant) -> bool {
    if rx_active {
        return false;
    }
    now.saturating_duration_since(last_attempt) >= retry_after(failures)
}

impl TimeHudApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let s = Settings::load();
        let include_cjk = theme::needs_cjk(s.language, &s.time_format);
        theme::install_fonts(&cc.egui_ctx, include_cjk);
        let fit_pending = needs_fit(s.size, s.layout_version);
        cc.egui_ctx.set_style(theme::style(s.accent(), s.text()));

        let hwnd = hwnd_from(cc);
        let timers: Vec<Countdown> = s
            .countdowns
            .iter()
            .map(|&secs| Countdown::new(Duration::from_secs(secs.max(1))))
            .collect();
        let seen_time_format = s.time_format.clone();
        let seen_clock_font = s.clock_font;
        let autostart = s.autostart;

        // Only clicks wake the loop; forwarding hover events would wake it per move.
        let (tray_tx, tray_rx) = mpsc::channel();
        let repaint = cc.egui_ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                ..
            } = &event
            {
                let _ = tray_tx.send(event);
                repaint.request_repaint();
            }
        }));

        let mut app = Self {
            s,
            hwnd,
            tray: None,
            tray_rx,
            tray_menu_open: false,
            tray_menu_pos: egui::Pos2::ZERO,
            tray_shaped: false,
            opened_at: Instant::now(),
            was_focused: false,
            show_settings: false,
            cjk_loaded: include_cjk,
            drag: None,
            resize: None,
            ntp_rx: None,
            offset_ms: 0,
            sync_failures: 0,
            hidden: false,
            stopwatch: Stopwatch::new(),
            timers,
            last_chime_key: String::new(),
            last_ntp: Instant::now(),
            dirty: false,
            dirty_since: Instant::now(),
            pre_settings_size: None,
            size_anim: None,
            fit_after_anim: false,
            restore_grace: 0,
            fit_pending,
            fit_preserve: false,
            min_w_dyn: MIN_W,
            min_h_dyn: MIN_H,
            manual_resized: false,
            last_clock_size: 0.0,
            seen_time_format,
            seen_clock_font,
            chrome_alpha: 0.0,
        };

        if autostart {
            std::thread::spawn(|| win::set_autostart(true));
        }

        app.apply_window_flags(&cc.egui_ctx);
        app.init_tray();
        app.last_chime_key = timefmt::local(&timefmt::now_utc(0))
            .format("%Y%m%d%H%M")
            .to_string();

        app.request_sync();

        app
    }

    /// Pushes the persisted window flags to the OS. Cheap enough to call on change only.
    pub fn apply_window_flags(&self, ctx: &egui::Context) {
        win::set_always_on_top(self.hwnd, self.s.always_on_top);
        // A hidden card must never capture desktop clicks.
        let passthrough = self.hidden;
        win::set_click_through(self.hwnd, passthrough);
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            if self.s.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            },
        ));
        // winit rebuilds the extended style on every flag change, so tell it too.
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(passthrough));
    }

    /// Re-applies theme colours after the user edits them.
    pub fn refresh_theme(&self, ctx: &egui::Context) {
        ctx.set_style(theme::style(self.s.accent(), self.s.text()));
    }

    fn init_tray(&mut self) {
        // No native menu: right-click opens the themed popup viewport instead.
        let icon = tray_icon::Icon::from_rgba(icon_rgba(32), 32, 32).ok();
        let mut builder = TrayIconBuilder::new()
            .with_tooltip("TimeHUD")
            .with_menu_on_left_click(false);
        if let Some(icon) = icon {
            builder = builder.with_icon(icon);
        }
        if let Ok(tray) = builder.build() {
            self.tray = Some(tray);
        }
    }

    /// The card is never OS-hidden: eframe stops rendering a hidden window, so
    /// `update` keeps running and simply draws nothing.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// The window is never actually hidden: a hidden window stops receiving frames
    /// in eframe, which froze the chime and the tray. While hidden the card simply
    /// draws nothing and lets clicks through.
    pub fn set_hidden(&mut self, ctx: &egui::Context, hidden: bool) {
        if hidden == self.hidden {
            return;
        }
        self.hidden = hidden;
        win::set_click_through(self.hwnd, hidden);
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(hidden));
        if !hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.tray_rx.try_recv() {
            let TrayIconEvent::Click {
                position,
                button,
                button_state,
                ..
            } = event
            else {
                continue;
            };
            if button_state != MouseButtonState::Up {
                continue;
            }
            match button {
                MouseButton::Left => {
                    self.tray_menu_open = false;
                    let hidden = self.hidden;
                    self.set_hidden(ctx, !hidden);
                }
                MouseButton::Right => {
                    let scale = ctx.pixels_per_point();
                    let pointer = egui::pos2(position.x as f32 / scale, position.y as f32 / scale);
                    let monitor = ctx
                        .input(|i| i.viewport().monitor_size)
                        .unwrap_or(egui::vec2(1920.0, 1080.0));
                    let max = egui::pos2(
                        (monitor.x - TRAY_MENU_SIZE[0]).max(0.0),
                        (monitor.y - TRAY_MENU_SIZE[1]).max(0.0),
                    );
                    self.tray_menu_pos = egui::pos2(
                        (pointer.x - TRAY_MENU_SIZE[0]).clamp(0.0, max.x),
                        (pointer.y - TRAY_MENU_SIZE[1]).clamp(0.0, max.y),
                    );
                    self.tray_menu_open = true;
                    self.tray_shaped = false;
                    self.opened_at = Instant::now();
                    self.was_focused = false;
                    ctx.request_repaint();
                }
                _ => {}
            }
        }
    }

    fn draw_tray_menu(&mut self, ctx: &egui::Context) {
        if !self.tray_menu_open {
            return;
        }

        let builder = egui::ViewportBuilder::default()
            .with_title("TimeHUD.Tray")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false)
            .with_inner_size(TRAY_MENU_SIZE)
            .with_position(self.tray_menu_pos);

        let opened_at = self.opened_at;
        let mut focused_once = self.was_focused;
        let mut shaped = self.tray_shaped;
        let mut close = false;
        let mut action = None;

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("timehud.tray"),
            builder,
            |popup_ctx, _class| {
                if !shaped {
                    shaped = win::shape_tray_popup(popup_ctx.pixels_per_point());
                }
                if !focused_once {
                    popup_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                if popup_ctx.input(|i| i.viewport().focused) == Some(true) {
                    focused_once = true;
                }

                let lost_focus = focused_once
                    && popup_ctx.input(|i| i.viewport().focused) == Some(false)
                    && opened_at.elapsed() >= TRAY_MENU_GRACE;
                let close_requested = popup_ctx.input(|i| i.viewport().close_requested());

                if close_requested
                    || popup_ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    || lost_focus
                {
                    close = true;
                } else if let Some(chosen) = panels::draw_tray_popup(self, popup_ctx) {
                    action = Some(chosen);
                    close = true;
                } else {
                    popup_ctx.request_repaint();
                }

                if close && !close_requested {
                    popup_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
        );

        self.was_focused = focused_once;
        self.tray_shaped = shaped;
        if close {
            self.tray_menu_open = false;
            self.tray_shaped = false;
        }
        if let Some(action) = action {
            self.apply_tray_action(ctx, action);
        } else if self.tray_menu_open {
            ctx.request_repaint();
        }
    }

    fn apply_tray_action(&mut self, ctx: &egui::Context, action: panels::TrayAction) {
        match action {
            panels::TrayAction::ShowHide => {
                let hidden = self.hidden;
                self.set_hidden(ctx, !hidden);
            }
            panels::TrayAction::Settings => {
                self.open_settings(ctx);
            }
            panels::TrayAction::AlwaysOnTop => {
                self.s.always_on_top = !self.s.always_on_top;
                self.apply_window_flags(ctx);
                self.persist();
            }
            panels::TrayAction::Close => self.quit(),
        }
    }

    /// Reveals a hidden card, opens the settings sheet and loads the CJK faces
    /// the language picker needs.
    pub fn open_settings(&mut self, ctx: &egui::Context) {
        self.set_hidden(ctx, false);
        self.show_settings = true;
        if !self.cjk_loaded {
            theme::install_fonts(ctx, true);
            self.cjk_loaded = true;
        }
        self.make_room(ctx);
    }

    pub fn toggle_settings(&mut self, ctx: &egui::Context) {
        if self.show_settings {
            self.close_settings(ctx);
        } else {
            self.open_settings(ctx);
        }
    }

    pub fn hide_or_close(&mut self, ctx: &egui::Context) {
        if self.tray.is_some() {
            self.set_hidden(ctx, true);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Leaves without waiting for eframe's shutdown: saves state, drops the
    /// tray, then exits so a quit never stalls on the event loop.
    pub fn quit(&mut self) -> ! {
        // Quitting is the last chance to persist: write even when not dirty.
        self.dirty = true;
        self.flush_persist();
        self.tray = None;
        std::process::exit(0);
    }

    pub fn close_settings(&mut self, ctx: &egui::Context) {
        self.show_settings = false;
        let pre = self.pre_settings_size.take();
        // A pending refit (format/font changed in the sheet) animates from the
        // settings size straight to the fitted card; restoring first would
        // jump there and back.
        if self.fit_pending {
            return;
        }
        if let Some(size) = pre {
            self.animate_size(ctx, size, None);
        }
    }

    /// The window can only shrink to fit an area it already contains, so give it
    /// room to measure the settings sheet before the next resize.
    pub fn make_room(&mut self, ctx: &egui::Context) {
        let current = ctx
            .input(|i| i.viewport().inner_rect.map(|r| r.size()))
            .unwrap_or(egui::vec2(360.0, 240.0));
        if self.pre_settings_size.is_none() {
            self.pre_settings_size = Some(current);
        }
        let monitor = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(egui::vec2(1920.0, 1080.0));
        let target = egui::vec2(
            current.x.clamp(400.0, 440.0),
            (monitor.y * 0.62).clamp(420.0, 780.0),
        );
        self.animate_size(ctx, target, None);
    }

    pub fn is_animating(&self) -> bool {
        self.size_anim.is_some()
    }

    fn cancel_size_anim(&mut self) {
        let was_fit = self.fit_after_anim;
        self.size_anim = None;
        self.fit_after_anim = false;
        if was_fit {
            self.fit_pending = true;
        }
    }

    /// Starts an eased transition to `target`. Interrupting an animation
    /// continues from its interpolated size, never from a stale one.
    fn animate_size(
        &mut self,
        ctx: &egui::Context,
        target: egui::Vec2,
        target_pos: Option<egui::Pos2>,
    ) {
        let now = Instant::now();
        let (from, from_pos) = match self.size_anim {
            Some(anim) => {
                let (size, pos, _) = anim.at(now);
                (size, pos)
            }
            None => (
                ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()))
                    .unwrap_or(egui::vec2(360.0, 240.0)),
                ctx.input(|i| i.viewport().outer_rect.map(|r| r.min)),
            ),
        };
        self.fit_after_anim = false;
        if (from - target).length() < 1.0 && target_pos.is_none() {
            self.size_anim = None;
            return;
        }
        self.size_anim = Some(SizeAnim {
            from,
            to: target,
            from_pos: if target_pos.is_some() { from_pos } else { None },
            to_pos: target_pos,
            started: now,
        });
        ctx.request_repaint();
    }

    fn poll_size_anim(&mut self, ctx: &egui::Context) {
        let Some(anim) = self.size_anim else { return };
        let (size, pos, done) = anim.at(Instant::now());
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        if let Some(pos) = pos {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
        if done {
            self.size_anim = None;
            self.restore_grace = 3;
            if self.fit_after_anim {
                self.fit_after_anim = false;
                self.s.size = Some([anim.to.x, anim.to.y]);
                self.s.layout_version = Some(6);
                self.persist();
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    /// Flags a refit when the time format or clock font changed since the
    /// last frame. Called once per frame from `panels::draw`; the fit itself
    /// waits until the settings sheet closes.
    pub fn check_format_change(&mut self) {
        if self.seen_time_format == self.s.time_format
            && self.seen_clock_font == self.s.clock_font
        {
            return;
        }
        self.seen_time_format = self.s.time_format.clone();
        self.seen_clock_font = self.s.clock_font;
        if !self.fit_pending {
            self.fit_preserve = true;
        }
        self.fit_pending = true;
    }

    pub fn add_timer(&mut self) {
        self.timers
            .push(Countdown::new(Duration::from_secs(300)));
        self.s.countdowns.push(300);
    }

    pub fn remove_timer(&mut self, index: usize) {
        if index < self.timers.len() {
            self.timers.remove(index);
        }
        if index < self.s.countdowns.len() {
            self.s.countdowns.remove(index);
        }
    }

    pub fn set_timer_duration(&mut self, index: usize, secs: u64) {
        let secs = secs.max(1);
        if let Some(timer) = self.timers.get_mut(index) {
            timer.set_total(Duration::from_secs(secs));
        }
        if let Some(saved) = self.s.countdowns.get_mut(index) {
            *saved = secs;
        }
    }

    pub fn now(&self) -> chrono::DateTime<chrono::Utc> {
        timefmt::now_utc(self.offset_ms)
    }

    fn tick_chime(&mut self) {
        if !self.s.chime.enabled {
            return;
        }
        let local = timefmt::local(&self.now());
        let minute = local.format("%M").to_string();
        let key = local.format("%Y%m%d%H").to_string() + &minute;
        if key == self.last_chime_key {
            return;
        }
        let strikes = self.s.chime.mode.strikes_at(minute.parse().unwrap_or(1));
        if strikes > 0 {
            audio::play_strikes(strikes, self.s.chime.volume);
        }
        self.last_chime_key = key;
    }

    pub fn request_sync(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.ntp_rx = Some(rx);
        std::thread::spawn(move || {
            let servers = ["time.cloudflare.com", "pool.ntp.org", "time.windows.com"];
            let _ = tx.send(ntp::query_any(&servers));
        });
    }

    fn poll_ntp(&mut self) {
        let Some(rx) = &self.ntp_rx else { return };
        match rx.try_recv() {
            Ok(Ok(result)) => {
                self.offset_ms = result.offset_ms;
                self.sync_failures = 0;
                self.last_ntp = Instant::now();
                self.ntp_rx = None;
            }
            Ok(Err(_)) => {
                self.sync_failures = self.sync_failures.saturating_add(1);
                self.last_ntp = Instant::now();
                self.ntp_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ntp_rx = None;
            }
        }
    }

    /// Marks the settings dirty; `update` writes them once the edits settle.
    pub fn persist(&mut self) {
        self.dirty = true;
        self.dirty_since = Instant::now();
    }

    /// Writes pending settings now. The debounce only delays, it never drops.
    fn flush_persist(&mut self) {
        if self.dirty {
            self.s.save();
            self.dirty = false;
        }
    }

    /// Grows a too-small window (restored from an older session) up to the
    /// dynamic content minimum. Stays out of the way once the user resizes
    /// by hand during this session.
    pub fn ensure_min_size(&mut self, ctx: &egui::Context) {
        if self.manual_resized
            || self.show_settings
            || self.hidden
            || self.resize.is_some()
            || self.drag.is_some()
            || self.size_anim.is_some()
        {
            return;
        }
        let current = ctx.screen_rect().size();
        let target = egui::vec2(
            current.x.max(self.min_w_dyn),
            current.y.max(self.min_h_dyn),
        );
        if (current - target).length() > 0.5 {
            self.animate_size(ctx, target, None);
        }
    }

    /// Shrinks the window to the clock once, then leaves resizing to the user.
    pub fn finish_fit(&mut self, ctx: &egui::Context, clock: egui::Vec2) {
        let metrics = panels::layout_metrics(ctx.screen_rect().size());
        let target = egui::vec2(
            clock.x + 2.0 * metrics.margin_x,
            clock.y + 2.0 * metrics.margin_y,
        );
        let target = egui::vec2(target.x.max(MIN_W), target.y.max(MIN_H));
        let fitted = panels::layout_metrics(target);
        let target = egui::vec2(
            clock.x + 2.0 * fitted.margin_x,
            clock.y + 2.0 * fitted.margin_y,
        );
        let target = egui::vec2(target.x.max(MIN_W), target.y.max(MIN_H));

        self.fit_pending = false;
        self.fit_preserve = false;
        let current = ctx.screen_rect().size();
        if (current - target).length() < 1.0 {
            self.s.size = Some([target.x, target.y]);
            self.s.layout_version = Some(6);
            self.restore_grace = 2;
            self.persist();
            return;
        }
        self.animate_size(ctx, target, None);
        if self.size_anim.is_some() {
            self.fit_after_anim = true;
        } else {
            self.s.size = Some([target.x, target.y]);
            self.s.layout_version = Some(6);
            self.persist();
        }
    }

    fn track_manual_size(&mut self, ctx: &egui::Context) {
        if self.restore_grace > 0 {
            self.restore_grace -= 1;
            return;
        }
        if self.fit_pending
            || self.show_settings
            || self.hidden
            || self.size_anim.is_some()
            || self.resize.is_some()
        {
            return;
        }
        let Some(current) = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size())) else {
            return;
        };
        let changed = self
            .s
            .size
            .map(|[w, h]| (w - current.x).abs() > 1.0 || (h - current.y).abs() > 1.0)
            .unwrap_or(true);
        if changed {
            self.s.size = Some([current.x, current.y]);
            self.persist();
        }
    }

    fn save_position(&mut self, ctx: &egui::Context) {
        if self.hidden || self.drag.is_some() || self.resize.is_some() {
            return;
        }
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            let pos = [rect.min.x, rect.min.y];
            let changed = self
                .s
                .pos
                .map(|p| (p[0] - pos[0]).abs() > 1.0 || (p[1] - pos[1]).abs() > 1.0)
                .unwrap_or(true);
            if changed {
                self.s.pos = Some(pos);
                self.persist();
            }
        }
    }

    /// Records where the card and the cursor are so the next frames can move the
    /// window by the pointer delta. Settings and the hidden state keep the card put.
    pub fn start_drag(&mut self) {
        if self.show_settings || self.hidden || self.resize.is_some() {
            return;
        }
        self.cancel_size_anim();
        let Some(cursor) = win::cursor_pos() else {
            return;
        };
        let Some((left, top, _, _)) = win::window_rect(self.hwnd) else {
            return;
        };
        self.drag = Some(DragState {
            origin_cursor: cursor,
            origin_window: (left, top),
        });
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Follows the pointer while the physical left button is held. Polling the
    /// button rather than pointer events ends the move even outside the window.
    fn poll_drag(&mut self, ctx: &egui::Context) {
        let Some(drag) = self.drag else {
            return;
        };
        if !win::left_button_down() {
            self.drag = None;
            self.persist();
            return;
        }
        let Some(cursor) = win::cursor_pos() else {
            return;
        };
        let target = drag_target(drag.origin_window, drag.origin_cursor, cursor);
        win::move_window(self.hwnd, target.0, target.1);
        // `main.rs` applies `pos` as egui points; the OS moves in physical pixels.
        let scale = ctx.pixels_per_point();
        self.s.pos = Some([target.0 as f32 / scale, target.1 as f32 / scale]);
        ctx.request_repaint();
    }

    pub fn is_resizing(&self) -> bool {
        self.resize.is_some()
    }

    pub fn start_resize(&mut self, grab: Grab) {
        if self.show_settings || self.hidden || self.resize.is_some() {
            return;
        }
        self.manual_resized = true;
        self.cancel_size_anim();
        let Some(cursor) = win::cursor_pos() else {
            return;
        };
        let Some((left, top, right, bottom)) = win::window_rect(self.hwnd) else {
            return;
        };
        let (width, height) = (right - left, bottom - top);
        if width <= 0 || height <= 0 {
            return;
        }
        self.resize = Some(ResizeState {
            grab,
            origin_cursor: cursor,
            origin: (left, top, width, height),
            current: (width as f32, height as f32),
        });
    }

    fn apply_resize(&mut self, ctx: &egui::Context, state: ResizeState, size: (f32, f32)) {
        let scale = ctx.pixels_per_point();
        let width = size.0.round().max(1.0) as i32;
        let height = size.1.round().max(1.0) as i32;
        let (x, y) = resize_origin(state.origin, state.grab, width, height);
        win::set_window_rect(self.hwnd, x, y, width, height);
        self.s.size = Some([width as f32 / scale, height as f32 / scale]);
        self.s.pos = Some([x as f32 / scale, y as f32 / scale]);
    }

    fn poll_resize(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.resize else {
            return;
        };
        let scale = ctx.pixels_per_point();
        let min_w = self.min_w_dyn.max(MIN_W) * scale;
        let min_h = self.min_h_dyn.max(MIN_H) * scale;
        let target_of = |cursor: (i32, i32)| {
            resize_target(
                state.origin.2 as f32,
                state.origin.3 as f32,
                (cursor.0 - state.origin_cursor.0) as f32,
                (cursor.1 - state.origin_cursor.1) as f32,
                state.grab,
                min_w,
                min_h,
            )
        };
        if !win::left_button_down() {
            if let Some(cursor) = win::cursor_pos() {
                let target = target_of(cursor);
                self.apply_resize(ctx, state, target);
            }
            self.resize = None;
            self.persist();
            return;
        }
        let Some(cursor) = win::cursor_pos() else {
            return;
        };
        let target = target_of(cursor);
        let step = 0.45;
        let next = (
            state.current.0 + (target.0 - state.current.0) * step,
            state.current.1 + (target.1 - state.current.1) * step,
        );
        let next = if (next.0 - target.0).abs() < 1.5 && (next.1 - target.1).abs() < 1.5 {
            target
        } else {
            next
        };
        state.current = next;
        self.resize = Some(state);
        self.apply_resize(ctx, state, next);
        ctx.request_repaint();
    }

    fn repaint_delay(&self) -> Duration {
        if self.resize.is_some() || self.size_anim.is_some() {
            return Duration::from_millis(16);
        }
        if self.drag.is_some() {
            return Duration::from_millis(16);
        }
        if self.stopwatch.running || self.timers.iter().any(|t| t.running()) {
            return Duration::from_millis(50);
        }
        next_repaint_delay(self.now().timestamp_subsec_millis())
    }

    fn handle_countdown_finish(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        for timer in &mut self.timers {
            if timer.poll() {
                finished = true;
            }
        }
        if finished {
            audio::play_strikes(2, self.s.chime.volume);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }
}

/// Milliseconds until the next whole second, so the clock repaints on the tick.
fn next_repaint_delay(subsec_millis: u32) -> Duration {
    Duration::from_millis(u64::from(1000 - subsec_millis.min(999)))
}

impl eframe::App for TimeHudApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if win::show_requested() {
            self.set_hidden(ctx, false);
        }
        self.poll_tray(ctx);
        self.poll_ntp();
        self.poll_drag(ctx);
        self.poll_resize(ctx);
        self.poll_size_anim(ctx);
        if sync_due(
            self.ntp_rx.is_some(),
            self.last_ntp,
            self.sync_failures,
            Instant::now(),
        ) {
            self.request_sync();
        }
        self.tick_chime();
        self.handle_countdown_finish(ctx);
        self.draw_tray_menu(ctx);

        panels::draw(self, ctx);

        if self.dirty && self.dirty_since.elapsed() > Duration::from_millis(500) {
            self.flush_persist();
        }
        self.save_position(ctx);
        self.track_manual_size(ctx);

        ctx.request_repaint_after(self.repaint_delay());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_persist();
        self.tray = None;
    }
}

/// Renders the application icon at runtime so the binary ships without assets.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let c = (s - 1.0) / 2.0;
    let half = s * 0.5 - 0.5;
    let tile_radius = (s * 0.23).max(1.0);
    let ring_radius = s * 0.315;
    let ring_width = (s * 0.058).max(1.0);
    let hand_width = (s * 0.05).max(1.0);

    let tile = [21u8, 24, 30];
    let glyph = [233u8, 237, 243];

    let rounded_box_distance = |px: f32, py: f32| -> f32 {
        let qx = px.abs() - half + tile_radius;
        let qy = py.abs() - half + tile_radius;
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - tile_radius
    };

    let segment_distance = |dx: f32, dy: f32, angle: f32, len: f32| -> f32 {
        let (sn, cs) = angle.sin_cos();
        let (ex, ey) = (cs * len, sn * len);
        let vx = dx;
        let vy = dy;
        let t = ((vx * ex + vy * ey) / (len * len)).clamp(0.0, 1.0);
        let (px, py) = (vx - ex * t, vy - ey * t);
        (px * px + py * py).sqrt()
    };

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist_from_centre = (dx * dx + dy * dy).sqrt();

            let tile_cover = (0.5 - rounded_box_distance(dx, dy)).clamp(0.0, 1.0);
            if tile_cover <= 0.0 {
                continue;
            }

            let ring =
                (0.5 - ((dist_from_centre - ring_radius).abs() - ring_width * 0.5)).clamp(0.0, 1.0);
            let hands =
                (0.5 - (segment_distance(dx, dy, -2.62, ring_radius * 0.52)
                    .min(segment_distance(dx, dy, -0.52, ring_radius * 0.78))
                    - hand_width * 0.5))
                    .clamp(0.0, 1.0);
            let knob = (0.5 - (dist_from_centre - hand_width * 0.62)).clamp(0.0, 1.0);
            let mark = ring.max(hands).max(knob);

            let rgb = [
                tile[0] as f32 + (glyph[0] as f32 - tile[0] as f32) * mark,
                tile[1] as f32 + (glyph[1] as f32 - tile[1] as f32) * mark,
                tile[2] as f32 + (glyph[2] as f32 - tile[2] as f32) * mark,
            ];

            rgba[idx] = rgb[0] as u8;
            rgba[idx + 1] = rgb[1] as u8;
            rgba[idx + 2] = rgb[2] as u8;
            rgba[idx + 3] = (tile_cover * 255.0) as u8;
        }
    }
    rgba
}

pub fn rounded_frame(
    fill: egui::Color32,
    stroke: egui::Stroke,
    radius: f32,
    margin: egui::Margin,
) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(radius)
        .inner_margin(margin)
}

pub fn app_icon() -> egui::IconData {
    let size = 64;
    egui::IconData {
        rgba: icon_rgba(size),
        width: size,
        height: size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_fit_until_the_layout_version_is_six() {
        assert!(needs_fit(None, None));
        assert!(needs_fit(Some([340.0, 220.0]), None));
        assert!(needs_fit(Some([340.0, 220.0]), Some(4)));
        assert!(!needs_fit(Some([340.0, 220.0]), Some(6)));
        assert!(needs_fit(None, Some(6)));
    }

    #[test]
    fn corner_resize_projects_onto_the_diagonal() {
        let (w, h) = resize_target(
            400.0,
            200.0,
            100.0,
            50.0,
            Grab::Corner(Corner::Se),
            48.0,
            24.0,
        );
        assert!((w - 500.0).abs() < 0.01, "width {w}");
        assert!((h - 250.0).abs() < 0.01, "height {h}");
        let (w, h) = resize_target(
            400.0,
            200.0,
            100.0,
            0.0,
            Grab::Corner(Corner::Se),
            48.0,
            24.0,
        );
        assert!((w - 480.0).abs() < 0.01, "width {w}");
        assert!((h - 240.0).abs() < 0.01, "height {h}");
        let (w, h) = resize_target(
            400.0,
            200.0,
            -300.0,
            0.0,
            Grab::Corner(Corner::Se),
            48.0,
            24.0,
        );
        assert!((w - 160.0).abs() < 0.01, "width {w}");
        assert!((h - 80.0).abs() < 0.01, "height {h}");
    }

    #[test]
    fn corner_resize_stops_at_the_minimum() {
        let (w, h) = resize_target(
            400.0,
            200.0,
            -800.0,
            0.0,
            Grab::Corner(Corner::Se),
            48.0,
            24.0,
        );
        assert!((w - 48.0).abs() < 0.01, "width {w}");
        assert!((h - 24.0).abs() < 0.01, "height {h}");
    }

    #[test]
    fn edge_resize_scales_proportionally() {
        let (w, h) = resize_target(400.0, 200.0, 100.0, 0.0, Grab::Edge(Edge::East), 48.0, 24.0);
        assert_eq!((w, h), (500.0, 250.0));
        let (w, h) = resize_target(400.0, 200.0, 0.0, 50.0, Grab::Edge(Edge::South), 48.0, 24.0);
        assert_eq!((w, h), (500.0, 250.0));
        let (w, h) = resize_target(400.0, 200.0, 100.0, 0.0, Grab::Edge(Edge::West), 48.0, 24.0);
        assert_eq!((w, h), (300.0, 150.0));
    }

    #[test]
    fn corner_resize_anchors_the_opposite_corner() {
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Corner(Corner::Se), 500, 250),
            (100, 100)
        );
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Corner(Corner::Nw), 500, 250),
            (0, 50)
        );
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Corner(Corner::Ne), 500, 250),
            (100, 50)
        );
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Corner(Corner::Sw), 500, 250),
            (0, 100)
        );
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Edge(Edge::East), 500, 250),
            (100, 75)
        );
        assert_eq!(
            resize_origin((100, 100, 400, 200), Grab::Edge(Edge::North), 500, 250),
            (50, 50)
        );
    }

    #[test]
    fn next_repaint_delay_waits_for_the_next_second() {
        assert_eq!(next_repaint_delay(0), Duration::from_millis(1000));
        assert_eq!(next_repaint_delay(1), Duration::from_millis(999));
        assert_eq!(next_repaint_delay(500), Duration::from_millis(500));
        assert_eq!(next_repaint_delay(999), Duration::from_millis(1));
    }

    #[test]
    fn drag_target_follows_the_pointer_delta() {
        assert_eq!(drag_target((100, 100), (500, 500), (560, 470)), (160, 70));
        assert_eq!(drag_target((100, 100), (500, 500), (440, 530)), (40, 130));
        assert_eq!(drag_target((100, 100), (500, 500), (500, 500)), (100, 100));
        assert_eq!(drag_target((-20, 30), (-20, 30), (-60, 10)), (-60, 10));
    }

    #[test]
    fn sync_due_is_false_while_in_flight() {
        let now = Instant::now();
        assert!(!sync_due(true, now, 0, now));
        assert!(!sync_due(true, now - Duration::from_secs(10 * 60), 2, now));
    }

    #[test]
    fn sync_due_is_true_after_an_hour_without_failures() {
        let now = Instant::now();
        let last_attempt = now - Duration::from_secs(61 * 60);
        assert!(sync_due(false, last_attempt, 0, now));
    }

    #[test]
    fn sync_due_is_false_before_an_hour_without_failures() {
        let now = Instant::now();
        let last_attempt = now - Duration::from_secs(59 * 60);
        assert!(!sync_due(false, last_attempt, 0, now));
    }

    #[test]
    fn sync_due_retries_fifteen_then_sixty_seconds() {
        let now = Instant::now();
        assert!(sync_due(false, now - Duration::from_secs(15), 1, now));
        assert!(!sync_due(false, now - Duration::from_secs(14), 1, now));
        assert!(sync_due(false, now - Duration::from_secs(60), 2, now));
        assert!(!sync_due(false, now - Duration::from_secs(59), 2, now));
    }

    #[test]
    fn sync_due_retries_every_five_minutes_after_three_failures() {
        let now = Instant::now();
        assert!(sync_due(false, now - Duration::from_secs(5 * 60), 3, now));
        assert!(!sync_due(false, now - Duration::from_secs(4 * 60), 3, now));
        assert!(sync_due(false, now - Duration::from_secs(5 * 60), 9, now));
    }
}

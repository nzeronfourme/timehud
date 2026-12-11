//! Rendering: the HUD card, the settings sheet and the built-in tools.

use eframe::egui;
use egui::{Color32, RichText, Ui};

use crate::app::{Corner, Edge, Grab, TimeHudApp, MIN_H, MIN_W};
use crate::audio;
use crate::i18n::Key;
use crate::settings::{ChimeMode, ClockFont};
use crate::theme;
use crate::timefmt;
use crate::win;

pub const PANEL_ALPHA: f32 = 0.62;
pub const OPACITY_MAX: f32 = 1.0 / PANEL_ALPHA;

pub fn opacity_alpha(opacity: f32) -> f32 {
    (PANEL_ALPHA * opacity).clamp(0.0, 1.0)
}

/// Card geometry derived from the window size, so the compact card keeps
/// proportional breathing room and the edge hit band stays usable.
#[derive(Clone, Copy, Debug)]
pub struct LayoutMetrics {
    pub margin_x: f32,
    pub margin_y: f32,
    pub corner: f32,
    pub band: f32,
}

pub fn layout_metrics(size: egui::Vec2) -> LayoutMetrics {
    LayoutMetrics {
        margin_x: (size.x * 0.05).round().clamp(4.0, 18.0),
        margin_y: (size.y * 0.06).round().clamp(3.0, 12.0),
        corner: (size.x.min(size.y) * 0.08).round().clamp(6.0, 18.0),
        band: (size.x.min(size.y) * 0.08).round().clamp(6.0, 12.0),
    }
}

/// Hover controls shrink with the card instead of disappearing, so they stay
/// reachable (and clickable) at the smallest sizes.
pub fn control_button_size(size: egui::Vec2) -> egui::Vec2 {
    let w = (size.x * 0.07).clamp(14.0, 24.0);
    egui::vec2(w, (w * 0.8).clamp(12.0, 20.0))
}

fn fit_allowed(
    fit_pending: bool,
    show_settings: bool,
    hidden: bool,
    restore_grace: u8,
    busy: bool,
) -> bool {
    fit_pending && !show_settings && !hidden && restore_grace == 0 && !busy
}

const REPO_URL: &str = "https://github.com/nzeronfourme/timehud";
const DONATEX_URL: &str = "https://donatex.gg/donate/nzeronfourme";
const BOOSTY_URL: &str = "https://boosty.to/nzeronfourme/donate";
const TELEGRAM_URL: &str = "https://t.me/github_raskopki";

pub fn draw(app: &mut TimeHudApp, ctx: &egui::Context) {
    if app.is_hidden() {
        return;
    }
    app.check_format_change();
    resize_band(app, ctx);

    let rect = ctx.screen_rect();
    let pointer_in = ctx
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|pos| rect.contains(pos));
    let target = if pointer_in || app.show_settings {
        1.0
    } else {
        0.0
    };
    app.chrome_alpha += (target - app.chrome_alpha) * 0.25;
    if (target - app.chrome_alpha).abs() < 0.01 {
        app.chrome_alpha = target;
    } else {
        ctx.request_repaint();
    }

    let metrics = layout_metrics(rect.size());
    let frame = crate::app::rounded_frame(
        card_fill(app),
        theme::hairline(22),
        metrics.corner,
        egui::Margin::symmetric(metrics.margin_x as i8, metrics.margin_y as i8),
    );

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                draw_hud(app, ui);
            });
        });
}

fn card_fill(app: &TimeHudApp) -> Color32 {
    let a = opacity_alpha(app.s.opacity);
    Color32::from_rgba_unmultiplied(12, 14, 18, (a * 255.0) as u8)
}

pub enum TrayAction {
    ShowHide,
    Settings,
    AlwaysOnTop,
    Close,
}

/// Draws the themed tray menu in its own immediate viewport.
pub fn draw_tray_popup(app: &mut TimeHudApp, ctx: &egui::Context) -> Option<TrayAction> {
    let mut action = None;
    let frame = crate::app::rounded_frame(
        card_fill(app),
        theme::hairline(26),
        12.0,
        egui::Margin::same(6),
    );

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // The window region clips to a rounded shape, so the card fill
                // must reach every edge of the viewport, not just the rows.
                ui.set_min_size(ui.available_size());

                if tray_row(ui, app.s.tr(Key::ShowHide), None) {
                    action = Some(TrayAction::ShowHide);
                }
                if tray_row(ui, app.s.tr(Key::Settings), None) {
                    action = Some(TrayAction::Settings);
                }
                if tray_row(ui, app.s.tr(Key::AlwaysOnTop), Some(app.s.always_on_top)) {
                    action = Some(TrayAction::AlwaysOnTop);
                }
                ui.add_space(4.0);
                hairline(ui, 18);
                ui.add_space(4.0);
                if tray_row(ui, app.s.tr(Key::Close), None) {
                    action = Some(TrayAction::Close);
                }
            });
        });

    action
}

fn tray_row(ui: &mut Ui, label: &str, check: Option<bool>) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());

    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(6),
            Color32::from_white_alpha(28),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let color = ui.visuals().text_color();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::body(13.0), color);
    ui.painter().galley(
        egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );

    if check == Some(true) {
        let stroke = egui::Stroke::new(1.4_f32, color.gamma_multiply(0.9));
        let p = egui::pos2(rect.right() - 15.0, rect.center().y);
        ui.painter().line_segment(
            [
                egui::pos2(p.x - 5.0, p.y - 0.5),
                egui::pos2(p.x - 1.0, p.y + 3.5),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                egui::pos2(p.x - 1.0, p.y + 3.5),
                egui::pos2(p.x + 5.0, p.y - 4.0),
            ],
            stroke,
        );
    }

    response.clicked()
}

/// A frameless window has no system border, so the resize zones are handled
/// here. The whole perimeter (edges and corners) grabs; the interior drags.
fn resize_band(app: &mut TimeHudApp, ctx: &egui::Context) {
    // The settings sheet and the hidden state own the pointer: resizing there
    // fights the state the user is in.
    if app.show_settings || app.is_hidden() || app.is_dragging() || app.is_resizing() {
        return;
    }
    let rect = ctx.screen_rect();
    let band = layout_metrics(rect.size()).band;
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    let Some(grab) = grab_at(pos, rect, band) else {
        return;
    };

    ctx.set_cursor_icon(match grab {
        Grab::Corner(Corner::Nw | Corner::Se) => egui::CursorIcon::ResizeNwSe,
        Grab::Corner(Corner::Ne | Corner::Sw) => egui::CursorIcon::ResizeNeSw,
        Grab::Edge(Edge::East | Edge::West) => egui::CursorIcon::ResizeHorizontal,
        Grab::Edge(Edge::North | Edge::South) => egui::CursorIcon::ResizeVertical,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        app.start_resize(grab);
    }
}

fn grab_at(pos: egui::Pos2, rect: egui::Rect, band: f32) -> Option<Grab> {
    let left = pos.x - rect.left() <= band;
    let right = rect.right() - pos.x <= band;
    let top = pos.y - rect.top() <= band;
    let bottom = rect.bottom() - pos.y <= band;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(Grab::Corner(Corner::Nw)),
        (_, true, true, _) => Some(Grab::Corner(Corner::Ne)),
        (true, _, _, true) => Some(Grab::Corner(Corner::Sw)),
        (_, true, _, true) => Some(Grab::Corner(Corner::Se)),
        (true, _, _, _) => Some(Grab::Edge(Edge::West)),
        (_, true, _, _) => Some(Grab::Edge(Edge::East)),
        (_, _, true, _) => Some(Grab::Edge(Edge::North)),
        (_, _, _, true) => Some(Grab::Edge(Edge::South)),
        _ => None,
    }
}

fn hairline(ui: &mut Ui, alpha: u8) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, theme::hairline(alpha));
}

fn draw_hud(app: &mut TimeHudApp, ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    drag_surface(app, ui, area, "timehud.drag.card");
    let mut pending_fit: Option<egui::Vec2> = None;

    if app.show_settings {
        let block = draw_clock_at(app, ui, area.min, 34.0);
        let below =
            egui::Rect::from_min_size(area.min, egui::vec2(area.width(), block.height() + 10.0));
        ui.advance_cursor_after_rect(below);
    } else {
        let clock_area = area;

        let probe = layout_clock(app, ui, 100.0);
        let mut size = fit_clock_size(
            probe.time.size().x,
            probe.time.size().y,
            clock_area.width(),
            clock_area.height(),
        );
        let mut block = layout_clock(app, ui, size);
        let block_size = block.size();
        if block_size.x > clock_area.width() || block_size.y > clock_area.height() {
            let scale = (clock_area.width() / block_size.x)
                .min(clock_area.height() / block_size.y)
                .clamp(0.0, 1.0);
            size = (size * scale).max(8.0);
            block = layout_clock(app, ui, size);
        }
        let prev_clock_size = app.last_clock_size;
        if !(app.fit_preserve && app.fit_pending) {
            app.last_clock_size = size;
        }
        let dyn_min = dyn_minimum(layout_clock(app, ui, 8.0).size());
        app.min_w_dyn = dyn_min.x;
        app.min_h_dyn = dyn_min.y;

        let block_size = block.size();
        let top_left = egui::pos2(
            clock_area.center().x - block_size.x * 0.5,
            clock_area.center().y - block_size.y * 0.5,
        );
        block.paint(ui.painter(), top_left);

        ui.advance_cursor_after_rect(egui::Rect::from_min_size(
            area.min,
            egui::vec2(area.width(), clock_area.height()),
        ));

        let busy = app.is_resizing() || app.is_dragging() || app.is_animating();
        if fit_allowed(
            app.fit_pending,
            app.show_settings,
            app.is_hidden(),
            app.restore_grace,
            busy,
        ) {
            pending_fit = Some(if app.fit_preserve && prev_clock_size > 0.0 {
                layout_clock(app, ui, prev_clock_size).size()
            } else {
                block_size
            });
        }
    }

    draw_extras(app, ui);
    if let Some(fit_block) = pending_fit {
        app.finish_fit(ui.ctx(), fit_block);
    }
    app.ensure_min_size(ui.ctx());
    draw_controls(app, ui);
}

/// Smallest card that still shows the whole clock at its minimum size.
/// Manual scaling stops here instead of clipping the text.
fn dyn_minimum(clock_min: egui::Vec2) -> egui::Vec2 {
    let metrics = layout_metrics(egui::vec2(MIN_W, MIN_H));
    egui::vec2(
        (clock_min.x + 2.0 * metrics.margin_x).max(MIN_W),
        (clock_min.y + 2.0 * metrics.margin_y).max(MIN_H),
    )
}

pub(crate) fn fit_clock_size(text_w: f32, text_h: f32, avail_w: f32, avail_h: f32) -> f32 {
    if avail_w <= 0.0 || avail_h <= 0.0 {
        return 8.0;
    }
    if text_w <= 0.0 || text_h <= 0.0 {
        return 400.0;
    }
    (100.0 * (avail_w / text_w).min(avail_h / text_h)).clamp(8.0, 400.0)
}

fn draw_extras(app: &mut TimeHudApp, ui: &mut Ui) {
    if app.show_settings {
        ui.add_space(6.0);
        hairline(ui, 14);
        draw_settings(app, ui);
    }
}

/// Starts a native window move. Registered before its contents so that any
/// button placed on top still receives the click.
fn drag_surface(app: &mut TimeHudApp, ui: &Ui, rect: egui::Rect, id: &str) {
    let response = ui.interact(rect, egui::Id::new(id), egui::Sense::click_and_drag());
    if response.drag_started() && !near_resize_zone(ui.ctx()) && !app.is_resizing() {
        app.start_drag();
    }
}

fn near_resize_zone(ctx: &egui::Context) -> bool {
    let rect = ctx.screen_rect();
    let band = layout_metrics(rect.size()).band;
    ctx.pointer_latest_pos()
        .and_then(|pos| grab_at(pos, rect, band))
        .is_some()
}

/// Floating controls drawn in their own layer: the card clips its content, and
/// these sit partly in the card padding.
fn draw_controls(app: &mut TimeHudApp, ui: &mut Ui) {
    let screen = ui.ctx().screen_rect();

    let alpha = app.chrome_alpha;
    if alpha <= 0.02 {
        return;
    }

    let btn = control_button_size(screen.size());
    let pos = egui::pos2(
        screen.right() - 2.0 * btn.x - 6.0,
        screen.top() + 4.0,
    );

    egui::Area::new(egui::Id::new("timehud.controls"))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let gear = icon_button(ui, Icon::Settings, alpha, btn);
                if gear.clicked() {
                    app.toggle_settings(ui.ctx());
                }
                let close = icon_button(ui, Icon::Close, alpha, btn);
                if close.clicked() {
                    app.hide_or_close(ui.ctx());
                }
            });
        });
}

#[derive(Clone, Copy)]
enum Icon {
    Settings,
    Close,
}

/// Small monochrome control painted directly, so no icon font is required.
fn icon_button(ui: &mut Ui, icon: Icon, alpha: f32, size: egui::Vec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let k = (size.x / 24.0).clamp(0.5, 1.0);
    let hovered = response.hovered() && alpha > 0.05;
    let color = Color32::from_white_alpha((alpha * if hovered { 235.0 } else { 140.0 }) as u8);

    if alpha > 0.05 {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same((6.0 * k) as u8),
            Color32::from_white_alpha((alpha * if hovered { 34.0 } else { 16.0 }) as u8),
        );
    }

    let center = rect.center();
    let stroke = egui::Stroke::new(1.3 * k, color);
    let painter = ui.painter();

    match icon {
        Icon::Settings => {
            // Three faders: a track with a knob on each.
            for (dy, knob) in [(-4.0_f32, -3.0_f32), (0.0, 2.5), (4.0, -1.5)] {
                let y = center.y + dy * k;
                painter.hline(
                    egui::Rangef::new(center.x - 5.0 * k, center.x + 5.0 * k),
                    y,
                    egui::Stroke::new(1.1 * k, color.gamma_multiply(0.55)),
                );
                painter.circle_filled(egui::pos2(center.x + knob * k, y), 1.7 * k, color);
            }
        }
        Icon::Close => {
            let r = 3.8 * k;
            painter.line_segment(
                [
                    egui::pos2(center.x - r, center.y - r),
                    egui::pos2(center.x + r, center.y + r),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x - r, center.y + r),
                    egui::pos2(center.x + r, center.y - r),
                ],
                stroke,
            );
        }
    }

    response
}

fn clock_font(choice: ClockFont, size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(choice.family().into()))
}

struct ClockBlock {
    time: std::sync::Arc<egui::Galley>,
}

impl ClockBlock {
    fn size(&self) -> egui::Vec2 {
        self.time.size()
    }

    fn paint(&self, painter: &egui::Painter, top_left: egui::Pos2) {
        painter.galley(top_left, self.time.clone(), Color32::PLACEHOLDER);
    }
}

fn layout_clock(app: &TimeHudApp, ui: &Ui, size: f32) -> ClockBlock {
    let now = app.now();
    let time_text = timefmt::format_clock(
        &now,
        app.s.clock_offset_min,
        &app.s.time_format,
        app.s.language,
    );
    let time = ui.fonts(|f| {
        f.layout_no_wrap(time_text, clock_font(app.s.clock_font, size), app.s.text())
    });
    ClockBlock { time }
}

fn draw_clock_at(app: &TimeHudApp, ui: &Ui, top_left: egui::Pos2, size: f32) -> egui::Rect {
    let block = layout_clock(app, ui, size);
    block.paint(ui.painter(), top_left);
    egui::Rect::from_min_size(top_left, block.size())
}

fn fmt_duration(d: std::time::Duration, show_centis: bool) -> String {
    let total = d.as_secs();
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if show_centis {
        format!("{h:02}:{m:02}:{s:02}.{:02}", d.subsec_millis() / 10)
    } else if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn settings_tools(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool) {
    section(ui, app.s.tr(Key::Tools), |ui| {
        let text = app.s.text();
        let dim = app.s.dim();
        let accent = app.s.accent();
        let start = app.s.tr(Key::Start);
        let pause = app.s.tr(Key::Pause);
        let reset = app.s.tr(Key::Reset);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(app.s.tr(Key::Stopwatch))
                    .font(theme::body(11.5))
                    .color(dim),
            );
            ui.label(
                RichText::new(fmt_duration(app.stopwatch.total(), true))
                    .font(theme::mono(12.5))
                    .color(text),
            );
            if ui
                .small_button(if app.stopwatch.running { pause } else { start })
                .clicked()
            {
                app.stopwatch.toggle();
            }
            if ui.small_button(reset).clicked() {
                app.stopwatch.reset();
            }
        });

        let mut remove: Option<usize> = None;
        for index in 0..app.timers.len() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(app.s.tr(Key::Countdown))
                        .font(theme::body(11.5))
                        .color(dim),
                );
                let timer = &app.timers[index];
                let colour = if timer.finished { accent } else { text };
                ui.label(
                    RichText::new(fmt_duration(timer.remaining(), false))
                        .font(theme::mono(12.5))
                        .color(colour),
                );
                if ui
                    .small_button(if timer.running() { pause } else { start })
                    .clicked()
                {
                    app.timers[index].toggle();
                }
                if ui.small_button(reset).clicked() {
                    app.timers[index].reset();
                }
                if ui.small_button("\u{00d7}").clicked() {
                    remove = Some(index);
                }
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(app.s.tr(Key::Duration))
                        .font(theme::body(11.5))
                        .color(dim),
                );
                let saved = app.s.countdowns.get(index).copied().unwrap_or(300);
                let mut minutes = (saved / 60) as u32;
                let mut seconds = (saved % 60) as u32;
                let mut changed = ui
                    .add(
                        egui::DragValue::new(&mut minutes)
                            .range(0..=1440)
                            .speed(1.0)
                            .suffix(" min"),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut seconds)
                            .range(0..=59)
                            .speed(1.0)
                            .suffix(" s"),
                    )
                    .changed();
                if changed {
                    let total = (minutes as u64 * 60 + seconds as u64).max(1);
                    app.set_timer_duration(index, total);
                    *dirty = true;
                }
            });
        }
        if let Some(index) = remove {
            app.remove_timer(index);
            *dirty = true;
        }

        if ui.button(app.s.tr(Key::AddTimer)).clicked() {
            app.add_timer();
            *dirty = true;
        }
    });
}

fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(title)
            .font(theme::heading(12.0))
            .color(Color32::from_white_alpha(210)),
    );
    ui.add_space(3.0);
    hairline(ui, 12);
    ui.add_space(4.0);
    body(ui);
}

fn link_row(ui: &mut Ui, label: &str, url: &'static str) {
    let response = ui.add(
        egui::Label::new(
            RichText::new(label)
                .font(theme::body(12.0))
                .color(ui.visuals().hyperlink_color),
        )
        .sense(egui::Sense::click()),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        win::open_url(url);
    }
}

fn draw_settings(app: &mut TimeHudApp, ui: &mut Ui) {
    let mut dirty = false;
    let mut restyle = false;

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.close_settings(ui.ctx());
    }

    ui.add_space(2.0);
    let content_width = ui.available_width();
    ui.set_min_width(content_width);
    ui.set_max_width(content_width);
    egui::ScrollArea::vertical()
        .max_height((ui.available_height() - 8.0).max(200.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(content_width - 14.0);
            settings_clock(app, ui, &mut dirty);
            settings_appearance(app, ui, &mut dirty, &mut restyle);
            settings_window(app, ui, &mut dirty);
            settings_tools(app, ui, &mut dirty);
            settings_chime(app, ui, &mut dirty);
            settings_language(app, ui, &mut dirty);
            settings_support(app, ui);
            ui.add_space(6.0);
        });

    if restyle {
        app.refresh_theme(ui.ctx());
        dirty = true;
    }
    if dirty {
        app.persist();
    }
}

fn settings_clock(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool) {
    if app
        .s
        .clock_offset_min
        .is_some_and(|minutes| !timefmt::offset_valid(minutes))
    {
        app.s.clock_offset_min = None;
        *dirty = true;
    }
    section(ui, app.s.tr(Key::Clock), |ui| {
        ui.horizontal_wrapped(|ui| {
            let presets: [(&str, &str); 4] = [
                ("24h", "%H:%M"),
                ("24h : sec", "%H:%M:%S"),
                ("12h", "%I:%M %p"),
                ("12h : sec", "%I:%M:%S %p"),
            ];
            for (name, fmt) in presets {
                if ui
                    .selectable_label(app.s.time_format == fmt, name)
                    .clicked()
                {
                    app.s.time_format = fmt.to_owned();
                    *dirty = true;
                }
            }
        });
        ui.add_space(2.0);
        egui::Grid::new("cfg.clock")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(app.s.tr(Key::TimeFormat));
                *dirty |= ui.text_edit_singleline(&mut app.s.time_format).changed();
                ui.end_row();

                ui.label(app.s.tr(Key::ClockTimeZone));
                let system_local = format!(
                    "{} ({})",
                    app.s.tr(Key::SystemLocal),
                    timefmt::local_offset_label(&app.now())
                );
                let selected_text = match app.s.clock_offset_min {
                    Some(minutes) if timefmt::offset_valid(minutes) => {
                        timefmt::offset_label_from_minutes(minutes)
                    }
                    _ => system_local.clone(),
                };
                let offset = &mut app.s.clock_offset_min;
                if egui::ComboBox::from_id_salt("cfg.clock.offset")
                    .selected_text(selected_text)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        let mut changed = false;
                        changed |= ui
                            .selectable_value(offset, None, system_local.as_str())
                            .changed();
                        for &minutes in timefmt::OFFSET_CHOICES {
                            changed |= ui
                                .selectable_value(
                                    offset,
                                    Some(minutes),
                                    timefmt::offset_label_from_minutes(minutes),
                                )
                                .changed();
                        }
                        if let Some(minutes) = *offset {
                            if timefmt::offset_valid(minutes)
                                && !timefmt::OFFSET_CHOICES.contains(&minutes)
                            {
                                changed |= ui
                                    .selectable_value(
                                        offset,
                                        Some(minutes),
                                        timefmt::offset_label_from_minutes(minutes),
                                    )
                                    .changed();
                            }
                        }
                        changed
                    })
                    .inner
                    .unwrap_or(false)
                {
                    *dirty = true;
                }
                ui.end_row();
            });
    });
}

fn settings_appearance(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool, restyle: &mut bool) {
    section(ui, app.s.tr(Key::Appearance), |ui| {
        egui::Grid::new("cfg.appearance")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(app.s.tr(Key::Font));
                let current = app.s.clock_font.label();
                if egui::ComboBox::from_id_salt("cfg.font")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        let mut changed = false;
                        for choice in ClockFont::ALL {
                            changed |= ui
                                .selectable_value(&mut app.s.clock_font, choice, choice.label())
                                .changed();
                        }
                        changed
                    })
                    .inner
                    .unwrap_or(false)
                {
                    *dirty = true;
                }
                ui.end_row();

                ui.label(app.s.tr(Key::TextColor));
                *restyle |= ui.color_edit_button_srgb(&mut app.s.text_color).changed();
                ui.end_row();

                ui.label(app.s.tr(Key::AccentColor));
                *restyle |= ui.color_edit_button_srgb(&mut app.s.accent_color).changed();
                ui.end_row();

                ui.label(app.s.tr(Key::MutedColor));
                *restyle |= ui.color_edit_button_srgb(&mut app.s.dim_color).changed();
                ui.end_row();

                ui.label(app.s.tr(Key::Opacity));
                *dirty |= ui
                    .add(
                        egui::Slider::new(&mut app.s.opacity, 0.15..=OPACITY_MAX).show_value(false),
                    )
                    .changed();
                ui.end_row();
            });
    });
}

fn settings_window(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool) {
    section(ui, app.s.tr(Key::Window), |ui| {
        egui::Grid::new("cfg.window")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(app.s.tr(Key::AlwaysOnTop));
                if ui.checkbox(&mut app.s.always_on_top, "").changed() {
                    app.apply_window_flags(ui.ctx());
                    *dirty = true;
                }
                ui.end_row();

                ui.label(app.s.tr(Key::StartWithWindows));
                if ui.checkbox(&mut app.s.autostart, "").changed() {
                    win::set_autostart(app.s.autostart);
                    *dirty = true;
                }
                ui.end_row();
            });
    });
}

fn settings_chime(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool) {
    section(ui, app.s.tr(Key::Chime), |ui| {
        egui::Grid::new("cfg.chime")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(app.s.tr(Key::Enabled));
                *dirty |= ui.checkbox(&mut app.s.chime.enabled, "").changed();
                ui.end_row();

                ui.label(app.s.tr(Key::When));
                if egui::ComboBox::from_id_salt("cfg.chime.mode")
                    .selected_text(match app.s.chime.mode {
                        ChimeMode::Hour => app.s.tr(Key::EveryHour),
                        ChimeMode::Half => app.s.tr(Key::EveryHalf),
                        ChimeMode::Quarter => app.s.tr(Key::EveryQuarter),
                    })
                    .show_ui(ui, |ui| {
                        let mut changed = false;
                        let modes = [
                            (ChimeMode::Hour, app.s.tr(Key::EveryHour)),
                            (ChimeMode::Half, app.s.tr(Key::EveryHalf)),
                            (ChimeMode::Quarter, app.s.tr(Key::EveryQuarter)),
                        ];
                        for (mode, label) in modes {
                            changed |= ui
                                .selectable_value(&mut app.s.chime.mode, mode, label)
                                .changed();
                        }
                        changed
                    })
                    .inner
                    .unwrap_or(false)
                {
                    *dirty = true;
                }
                ui.end_row();

                ui.label(app.s.tr(Key::Volume));
                *dirty |= ui
                    .add(egui::Slider::new(&mut app.s.chime.volume, 0.0..=1.0).show_value(false))
                    .changed();
                ui.end_row();
            });
        if ui.button(app.s.tr(Key::Preview)).clicked() {
            audio::play_strikes(3, app.s.chime.volume);
        }
    });
}

fn settings_language(app: &mut TimeHudApp, ui: &mut Ui, dirty: &mut bool) {
    section(ui, app.s.tr(Key::Language), |ui| {
        if egui::ComboBox::from_id_salt("cfg.language")
            .selected_text(app.s.language.label())
            .show_ui(ui, |ui| {
                let mut changed = false;
                for language in crate::i18n::Language::ALL {
                    changed |= ui
                        .selectable_value(&mut app.s.language, language, language.label())
                        .changed();
                }
                changed
            })
            .inner
            .unwrap_or(false)
        {
            theme::install_fonts(ui.ctx(), true);
            app.cjk_loaded = true;
            app.persist();
            *dirty = true;
        }
    });
}

fn settings_support(app: &TimeHudApp, ui: &mut Ui) {
    section(ui, app.s.tr(Key::Support), |ui| {
        ui.vertical(|ui| {
            link_row(ui, app.s.tr(Key::SupportStar), REPO_URL);
            link_row(ui, app.s.tr(Key::SupportDonateX), DONATEX_URL);
            link_row(ui, app.s.tr(Key::SupportBoosty), BOOSTY_URL);
            link_row(ui, app.s.tr(Key::SupportTelegram), TELEGRAM_URL);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::{
        control_button_size, dyn_minimum, fit_allowed, fit_clock_size, grab_at, layout_metrics,
        opacity_alpha, OPACITY_MAX, PANEL_ALPHA,
    };
    use crate::app::{Corner, Edge, Grab};
    use eframe::egui;

    #[test]
    fn layout_metrics_scale_with_the_card_and_clamp() {
        let small = layout_metrics(egui::vec2(80.0, 40.0));
        let medium = layout_metrics(egui::vec2(340.0, 220.0));
        let large = layout_metrics(egui::vec2(1200.0, 800.0));

        assert_eq!(
            (small.margin_x, small.margin_y, small.corner, small.band),
            (4.0, 3.0, 6.0, 6.0)
        );
        assert_eq!(
            (medium.margin_x, medium.margin_y, medium.corner, medium.band),
            (17.0, 12.0, 18.0, 12.0)
        );
        assert_eq!(
            (large.margin_x, large.margin_y, large.corner, large.band),
            (18.0, 12.0, 18.0, 12.0)
        );

        assert!(small.margin_x <= medium.margin_x && medium.margin_x <= large.margin_x);
        assert!(small.margin_y <= medium.margin_y && medium.margin_y <= large.margin_y);
        assert!(small.corner <= medium.corner && medium.corner <= large.corner);
        assert!(small.band <= medium.band && medium.band <= large.band);
    }

    #[test]
    fn dyn_minimum_covers_the_clock_at_minimum_size() {
        let bare = dyn_minimum(egui::vec2(30.0, 12.0));
        assert_eq!(bare, egui::vec2(48.0, 24.0));
        let wide = dyn_minimum(egui::vec2(120.0, 20.0));
        assert_eq!(wide, egui::vec2(128.0, 26.0));
    }

    #[test]
    fn control_buttons_shrink_but_never_vanish() {
        let tiny = control_button_size(egui::vec2(48.0, 24.0));
        assert_eq!(tiny, egui::vec2(14.0, 12.0));
        let large = control_button_size(egui::vec2(340.0, 220.0));
        assert!((large.x - 23.8).abs() < 0.01, "width {}", large.x);
        assert!((large.y - 19.04).abs() < 0.01, "height {}", large.y);
        assert!(tiny.x < large.x && tiny.y < large.y);
    }

    #[test]
    fn the_whole_perimeter_starts_a_resize() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0));
        assert_eq!(
            grab_at(egui::pos2(1.0, 1.0), rect, 7.0),
            Some(Grab::Corner(Corner::Nw))
        );
        assert_eq!(
            grab_at(egui::pos2(299.0, 1.0), rect, 7.0),
            Some(Grab::Corner(Corner::Ne))
        );
        assert_eq!(
            grab_at(egui::pos2(1.0, 199.0), rect, 7.0),
            Some(Grab::Corner(Corner::Sw))
        );
        assert_eq!(
            grab_at(egui::pos2(299.0, 199.0), rect, 7.0),
            Some(Grab::Corner(Corner::Se))
        );
        assert_eq!(
            grab_at(egui::pos2(150.0, 1.0), rect, 7.0),
            Some(Grab::Edge(Edge::North))
        );
        assert_eq!(
            grab_at(egui::pos2(299.0, 100.0), rect, 7.0),
            Some(Grab::Edge(Edge::East))
        );
        assert_eq!(
            grab_at(egui::pos2(150.0, 199.0), rect, 7.0),
            Some(Grab::Edge(Edge::South))
        );
        assert_eq!(
            grab_at(egui::pos2(1.0, 100.0), rect, 7.0),
            Some(Grab::Edge(Edge::West))
        );
        assert_eq!(grab_at(egui::pos2(150.0, 100.0), rect, 7.0), None);
    }

    #[test]
    fn fit_is_skipped_while_settings_hidden_restoring_or_busy() {
        assert!(fit_allowed(true, false, false, 0, false));
        assert!(!fit_allowed(true, true, false, 0, false));
        assert!(!fit_allowed(true, false, true, 0, false));
        assert!(!fit_allowed(true, false, false, 2, false));
        assert!(!fit_allowed(false, false, false, 0, false));
        assert!(!fit_allowed(true, false, false, 0, true));
    }

    #[test]
    fn smallest_card_keeps_a_legible_time() {
        let size = egui::vec2(48.0, 24.0);
        let metrics = layout_metrics(size);
        let content_width = size.x - 2.0 * metrics.margin_x;
        let content_height = size.y - 2.0 * metrics.margin_y;
        let clock = fit_clock_size(480.0, 100.0, content_width, content_height);
        assert!(clock >= 8.0, "clock size {clock} is below 8 px");
    }

    #[test]
    fn opacity_at_default_keeps_base_alpha() {
        assert!((opacity_alpha(1.0) - PANEL_ALPHA).abs() < 1e-6);
    }

    #[test]
    fn opacity_at_max_is_fully_opaque() {
        assert!((opacity_alpha(OPACITY_MAX) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn opacity_at_zero_is_transparent() {
        assert_eq!(opacity_alpha(0.0), 0.0);
    }

    #[test]
    fn fit_clock_size_grows_with_a_wider_area() {
        let narrow = fit_clock_size(200.0, 50.0, 200.0, 200.0);
        let wide = fit_clock_size(200.0, 50.0, 400.0, 200.0);
        assert!(
            wide > narrow,
            "wide {wide} is not larger than narrow {narrow}"
        );
    }

    #[test]
    fn fit_clock_size_taller_area_never_shrinks() {
        let short = fit_clock_size(100.0, 200.0, 200.0, 400.0);
        let tall = fit_clock_size(100.0, 200.0, 200.0, 800.0);
        assert!(tall >= short, "tall {tall} is smaller than short {short}");
    }

    #[test]
    fn fit_clock_size_zero_area_clamps_to_min() {
        assert_eq!(fit_clock_size(100.0, 20.0, 0.0, 100.0), 8.0);
        assert_eq!(fit_clock_size(100.0, 20.0, 100.0, 0.0), 8.0);
        assert_eq!(fit_clock_size(100.0, 20.0, 0.0, 0.0), 8.0);
    }

    #[test]
    fn fit_clock_size_zero_text_uses_max() {
        assert_eq!(fit_clock_size(0.0, 20.0, 100.0, 100.0), 400.0);
        assert_eq!(fit_clock_size(100.0, 0.0, 100.0, 100.0), 400.0);
    }

    #[test]
    fn fit_clock_size_is_monotonic() {
        let mut previous = 0.0;
        for step in 1..=200 {
            let area = step as f32 * 4.0;
            let size = fit_clock_size(300.0, 100.0, area, area);
            assert!(
                size >= previous,
                "size shrank at area {area}: {size} < {previous}"
            );
            previous = size;
        }
    }

    #[test]
    fn fit_clock_size_clamps_to_8_and_400() {
        assert_eq!(fit_clock_size(1.0e-6, 1.0e-6, 1.0e9, 1.0e9), 400.0);
        assert_eq!(fit_clock_size(1.0e9, 1.0e9, 1.0, 1.0), 8.0);
    }
}

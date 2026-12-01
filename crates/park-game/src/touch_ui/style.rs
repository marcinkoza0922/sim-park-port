//! Shared touch-friendly `egui` theme, safe-area layout helpers, and large tap widgets used
//! across Settings, Save/Load, Game Menu, modal dialogs, Name Input, and Android Data Setup.

use park_platform::{Insets, egui};

/// Minimum touch target height in density-independent points (Android Material / WCAG 48 dp).
pub const TOUCH_BTN_H: f32 = 44.0;
/// Compact floating HUD pill height.
pub const HUD_BTN_H: f32 = 34.0;

/// Palette accents inspired by SimPark's forest greens and warm parchment highlights.
pub const BG_PANEL: egui::Color32 = egui::Color32::from_rgb(24, 34, 28);
pub const BG_CARD: egui::Color32 = egui::Color32::from_rgb(35, 49, 40);
pub const BG_CARD_SELECTED: egui::Color32 = egui::Color32::from_rgb(47, 92, 62);
pub const BG_BACKDROP: egui::Color32 = egui::Color32::from_rgba_premultiplied(0, 0, 0, 155);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(88, 178, 104);
pub const ACCENT_DANGER: egui::Color32 = egui::Color32::from_rgb(184, 68, 58);
pub const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(242, 245, 236);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(174, 190, 178);
pub const BORDER_SUBTLE: egui::Color32 = egui::Color32::from_rgb(66, 92, 74);

/// Applies a high-contrast, touch-friendly visual style to `ui`.
pub fn apply_touch_style(ui: &mut egui::Ui) {
    let style = ui.style_mut();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 10.0);
    style.spacing.interact_size = egui::vec2(TOUCH_BTN_H, TOUCH_BTN_H);
    style.spacing.slider_width = 220.0;
    style.spacing.slider_rail_height = 10.0;
    style.spacing.icon_width = 22.0;
    style.spacing.icon_width_inner = 12.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 10.0,
        handle_min_length: 36.0,
        ..egui::style::ScrollStyle::solid()
    };

    style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(21.0));
    style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(16.0));
    style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(16.0));
    style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = egui::Color32::from_rgb(16, 24, 19);
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = BG_CARD_SELECTED;
    v.selection.stroke = egui::Stroke::new(1.5, ACCENT);
    v.widgets.inactive.bg_fill = BG_CARD;
    v.widgets.inactive.weak_bg_fill = BG_CARD;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.hovered.bg_fill = egui::Color32::from_rgb(46, 66, 53);
    v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(46, 66, 53);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, ACCENT);
    v.widgets.active.bg_fill = BG_CARD_SELECTED;
    v.widgets.active.weak_bg_fill = BG_CARD_SELECTED;
    v.widgets.active.bg_stroke = egui::Stroke::new(2.0, ACCENT);
}

/// Computes the usable `egui` logical rectangle after subtracting display safe-area insets.
pub fn safe_screen_rect(ctx: &egui::Context, insets: Insets) -> egui::Rect {
    let screen = ctx.content_rect();
    let ppp = ctx.pixels_per_point().max(0.5);
    let left = insets.left as f32 / ppp;
    let top = insets.top as f32 / ppp;
    let right = insets.right as f32 / ppp;
    let bottom = insets.bottom as f32 / ppp;
    let min = egui::pos2(screen.min.x + left, screen.min.y + top);
    let max = egui::pos2(
        (screen.max.x - right).max(min.x + 120.0),
        (screen.max.y - bottom).max(min.y + 120.0),
    );
    egui::Rect::from_min_max(min, max)
}

/// Draws a full-screen dimmed backdrop that absorbs pointer clicks behind a modal overlay.
/// Returns `true` if the backdrop itself was clicked.
pub fn draw_backdrop(ctx: &egui::Context, id: &str) -> bool {
    let screen = ctx.content_rect();
    let mut clicked = false;
    egui::Area::new(egui::Id::unique(id))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, BG_BACKDROP);
            clicked = resp.clicked();
        });
    clicked
}

/// Frame used for centred touch modal cards.
pub fn modal_frame() -> egui::Frame {
    egui::Frame::window(&egui::Style::default())
        .fill(BG_PANEL)
        .stroke(egui::Stroke::new(1.5, BORDER_SUBTLE))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
}

/// A full-width or wide primary touch button.
pub fn primary_button(ui: &mut egui::Ui, label: &str, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).strong().color(egui::Color32::WHITE))
        .fill(ACCENT)
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(min_w, TOUCH_BTN_H));
    ui.add(btn)
}

/// A secondary touch button.
pub fn secondary_button(ui: &mut egui::Ui, label: &str, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
        .fill(BG_CARD)
        .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(min_w, TOUCH_BTN_H));
    ui.add(btn)
}

/// A destructive-action touch button (delete / quit / give up).
pub fn danger_button(ui: &mut egui::Ui, label: &str, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).strong().color(egui::Color32::WHITE))
        .fill(ACCENT_DANGER)
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(min_w, TOUCH_BTN_H));
    ui.add(btn)
}

/// A full-width toggle row with clear ON/OFF pill feedback.
pub fn toggle_row(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (text, fill) = if *value { ("ON", ACCENT) } else { ("OFF", BG_CARD) };
            let btn = egui::Button::new(egui::RichText::new(text).strong().color(TEXT_PRIMARY))
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(72.0, 38.0));
            if ui.add(btn).clicked() {
                *value = !*value;
                changed = true;
            }
        });
    });
    changed
}

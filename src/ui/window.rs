//! Main settings window.
//!
//! The layout follows a warm, single-column "settings sheet": a large page
//! title, terracotta section labels, rounded white rows with icon discs, and a
//! floating pill at the bottom for the overlay toggle and About. Everything is
//! plain GTK4: no images, no blur, and no animations.

use crate::app::Controller;
use crate::assets;
use crate::model::{
    DisplayInfo, FpsCorner, PositionMode, Theme, APP_NAME, APP_VERSION, PARAMETRIC_CROSSHAIR,
};
use crate::overlay::Backend;
use crate::ui::designer;
use crate::ui::gallery::{self, ThumbCache};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Ui {
    pub window: gtk4::ApplicationWindow,
    pub sync: Rc<Cell<bool>>,
    pub thumb_cache: ThumbCache,

    pub overlay_toggle: gtk4::ToggleButton,
    pub master_toggle: gtk4::ToggleButton,
    pub master_label: gtk4::Label,
    pub theme_buttons: RefCell<Vec<(Theme, gtk4::ToggleButton)>>,

    pub preview_picture: gtk4::Picture,
    pub preview_caption: gtk4::Label,

    pub size_scale: gtk4::Scale,
    pub size_value: gtk4::Label,
    pub hue_scale: gtk4::Scale,
    pub hue_value: gtk4::Label,
    pub rotation_scale: gtk4::Scale,
    pub rotation_value: gtk4::Label,
    pub opacity_scale: gtk4::Scale,
    pub opacity_value: gtk4::Label,
    pub outline_switch: gtk4::Switch,
    pub outline_width_scale: gtk4::Scale,
    pub outline_width_value: gtk4::Label,
    pub gap_scale: gtk4::Scale,
    pub gap_value: gtk4::Label,
    pub arm_scale: gtk4::Scale,
    pub arm_value: gtk4::Label,
    pub thickness_scale: gtk4::Scale,
    pub thickness_value: gtk4::Label,
    pub dot_scale: gtk4::Scale,
    pub dot_value: gtk4::Label,
    pub shape_use: gtk4::Button,
    pub shape_hint: gtk4::Label,
    pub reset_style: gtk4::Button,

    pub builtin_button: gtk4::ToggleButton,
    pub custom_button: gtk4::ToggleButton,
    pub show_custom: Cell<bool>,
    pub crosshair_actions: gtk4::Box,
    pub tile_flow: gtk4::FlowBox,
    pub tiles: RefCell<Vec<(String, gtk4::Button)>>,
    pub tiles_theme: Cell<Option<Theme>>,
    pub tiles_dirty: Cell<bool>,
    pub customs: RefCell<Vec<(String, String)>>,

    pub display_box: gtk4::Box,
    pub display_buttons: RefCell<Vec<(String, gtk4::Button)>>,
    pub display_ids: RefCell<Vec<String>>,
    pub display_note: gtk4::Label,
    pub all_displays_switch: gtk4::Switch,

    pub auto_switch_switch: gtk4::Switch,
    pub auto_hide_switch: gtk4::Switch,
    pub fullscreen_hide_switch: gtk4::Switch,
    pub profile_name: gtk4::Entry,
    pub profile_class: gtk4::Entry,
    pub profile_title: gtk4::Entry,
    pub profile_process: gtk4::Entry,
    pub profile_add: gtk4::Button,
    pub profile_status: gtk4::Label,
    pub profiles_box: gtk4::Box,
    pub auto_hide_hint: gtk4::Label,
    pub gnome_card: gtk4::Box,
    pub gnome_hint: gtk4::Label,
    pub gnome_install: gtk4::Button,

    pub mode_buttons: RefCell<Vec<(PositionMode, gtk4::ToggleButton)>>,
    pub offset_x: gtk4::SpinButton,
    pub offset_y: gtk4::SpinButton,
    pub offset_x_label: gtk4::Label,
    pub offset_y_label: gtk4::Label,
    pub position_hint: gtk4::Label,

    pub fps_switch: gtk4::Switch,
    pub fps_corner_buttons: RefCell<Vec<(FpsCorner, gtk4::ToggleButton)>>,
    pub fps_opacity_scale: gtk4::Scale,
    pub fps_opacity_value: gtk4::Label,
    pub fps_hz_label: gtk4::Label,

    pub tray_switch: gtk4::Switch,
    pub hotkey_entry: gtk4::Entry,
    pub hotkey_apply: gtk4::Button,
    pub hotkey_status: gtk4::Label,
    pub backend_label: gtk4::Label,
    pub backend_hint: gtk4::Label,

    pub notice_revealer: gtk4::Revealer,
    pub notice_label: gtk4::Label,
    pub notice_source: RefCell<Option<glib::SourceId>>,
}

fn field_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_valign(gtk4::Align::Center);
    label
}

fn window_button(class: &str, glyph: &str, tooltip: &str) -> gtk4::Button {
    let button = gtk4::Button::with_label(glyph);
    button.add_css_class("window-button");
    button.add_css_class(class);
    button.set_tooltip_text(Some(tooltip));
    button.set_valign(gtk4::Align::Center);
    button
}

fn section_label(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("section-label");
    label
}

fn row_card() -> gtk4::Box {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    card.add_css_class("row-card");
    card
}

fn icon_disc(icon: &str) -> gtk4::CenterBox {
    let disc = gtk4::CenterBox::new();
    disc.add_css_class("row-icon");
    disc.set_halign(gtk4::Align::Center);
    disc.set_valign(gtk4::Align::Center);
    disc.set_size_request(42, 42);
    let image = gtk4::Image::from_icon_name(icon);
    image.set_pixel_size(20);
    image.set_halign(gtk4::Align::Center);
    image.set_valign(gtk4::Align::Center);
    disc.set_center_widget(Some(&image));
    disc
}

/// A row with an icon disc, a title, and an optional subtitle. The returned
/// text box is not needed by callers today, so only the row is returned.
fn setting_row(icon: &str, title: &str, subtitle: Option<&str>) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
    row.set_valign(gtk4::Align::Center);
    row.append(&icon_disc(icon));

    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(gtk4::Align::Center);
    let title_label = gtk4::Label::new(Some(title));
    title_label.set_xalign(0.0);
    title_label.add_css_class("row-title");
    text.append(&title_label);
    if let Some(subtitle) = subtitle {
        let sub = gtk4::Label::new(Some(subtitle));
        sub.set_xalign(0.0);
        sub.set_wrap(true);
        sub.add_css_class("row-sub");
        text.append(&sub);
    }
    row.append(&text);
    row
}

fn switch_row(
    icon: &str,
    title: &str,
    subtitle: &str,
    switch: &gtk4::Switch,
) -> gtk4::Box {
    let row = setting_row(icon, title, Some(subtitle));
    switch.set_valign(gtk4::Align::Center);
    row.append(switch);
    row
}

fn heading(title: &str, subtitle: Option<&str>) -> gtk4::Box {
    let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    let label = gtk4::Label::new(Some(title));
    label.set_xalign(0.0);
    label.add_css_class("row-title");
    box_.append(&label);
    if let Some(subtitle) = subtitle {
        let sub = gtk4::Label::new(Some(subtitle));
        sub.set_xalign(0.0);
        sub.set_wrap(true);
        sub.add_css_class("row-sub");
        box_.append(&sub);
    }
    box_
}

fn tutorial_step(number: &str, text: &str) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_valign(gtk4::Align::Start);
    let badge = gtk4::Label::new(Some(number));
    badge.add_css_class("step-badge");
    badge.set_valign(gtk4::Align::Start);
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_hexpand(true);
    label.add_css_class("tutorial-text");
    row.append(&badge);
    row.append(&label);
    row
}

fn tutorial_card() -> gtk4::Box {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    card.add_css_class("row-card");
    card.add_css_class("tutorial-card");
    card.set_valign(gtk4::Align::Start);
    card.set_width_request(184);

    let title = gtk4::Label::new(Some("How to make one"));
    title.set_xalign(0.0);
    title.add_css_class("row-title");
    card.append(&title);
    card.append(&tutorial_step("1", "Focus the game window."));
    card.append(&tutorial_step(
        "2",
        "Name it and fill in Window class. Title and process are optional.",
    ));
    card.append(&tutorial_step("3", "Click Save current style as profile."));
    card.append(&tutorial_step(
        "4",
        "Turn on Switch profiles automatically.",
    ));

    let note = gtk4::Label::new(Some(
        "Leave the matchers empty to use the focused window. Window class is the most reliable match.",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("hint");
    card.append(&note);
    card
}

fn slider_row(title: &str, scale: &gtk4::Scale, value: &gtk4::Label) -> gtk4::Box {
    let container = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    container.add_css_class("slider-row");
    let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    head.add_css_class("slider-head");
    head.set_valign(gtk4::Align::Center);
    let label = gtk4::Label::new(Some(title));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.add_css_class("slider-title");
    value.add_css_class("value-pill");
    head.append(&label);
    head.append(value);
    container.append(&head);
    container.append(scale);
    container
}

fn preview_stage(stage_height: i32, picture_size: i32) -> (gtk4::Overlay, gtk4::Picture) {
    let overlay = gtk4::Overlay::new();
    overlay.add_css_class("preview-stage");
    overlay.set_halign(gtk4::Align::Fill);
    overlay.set_height_request(stage_height);

    let base = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    base.set_hexpand(true);
    base.set_vexpand(true);
    overlay.set_child(Some(&base));

    let picture = gtk4::Picture::new();
    picture.set_can_shrink(true);
    picture.set_content_fit(gtk4::ContentFit::Contain);
    picture.set_size_request(picture_size, picture_size);
    picture.set_halign(gtk4::Align::Center);
    picture.set_valign(gtk4::Align::Center);
    overlay.add_overlay(&picture);
    (overlay, picture)
}

fn segmented(buttons: &[&gtk4::ToggleButton]) -> gtk4::Box {
    let box_ = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    box_.add_css_class("segmented");
    for button in buttons {
        button.set_hexpand(true);
        button.add_css_class("segment-button");
        box_.append(*button);
    }
    box_
}

fn make_scale(min: f64, max: f64, step: f64) -> gtk4::Scale {
    let scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, min, max, step);
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    scale.set_valign(gtk4::Align::Center);
    scale
}

fn value_label() -> gtk4::Label {
    let label = gtk4::Label::new(None);
    label.set_width_chars(5);
    label.set_xalign(1.0);
    label.add_css_class("value-pill");
    label
}

pub fn build(
    app: &gtk4::Application,
    controller: &Controller,
) -> (gtk4::ApplicationWindow, Rc<Ui>) {
    let sync = Rc::new(Cell::new(false));
    let window = gtk4::ApplicationWindow::builder()
        .application(app)
        .title(APP_NAME)
        .icon_name(crate::model::APP_ID)
        .default_width(700)
        .default_height(930)
        .build();
    window.set_hide_on_close(true);
    window.set_size_request(480, 560);

    // Escape leaves full screen: GTK hides the title bar while full screen, so
    // the traffic-light button is not reachable until the window is restored.
    {
        let key_controller = gtk4::EventControllerKey::new();
        let window_for_key = window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape && window_for_key.is_fullscreen() {
                window_for_key.unfullscreen();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(key_controller);
    }

    // ------------------------------------------------------------------
    // Header
    // ------------------------------------------------------------------
    let header = gtk4::HeaderBar::new();
    header.add_css_class("app-header");
    header.set_show_title_buttons(false);
    let window_buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    window_buttons.set_valign(gtk4::Align::Center);
    window_buttons.add_css_class("window-buttons");
    let close_button = window_button("close", "×", "Close");
    let minimize_button = window_button("minimize", "−", "Minimize");
    let fullscreen_button = window_button("maximize", "⤢", "Full screen (Esc to exit)");
    window_buttons.append(&close_button);
    window_buttons.append(&minimize_button);
    window_buttons.append(&fullscreen_button);
    header.pack_start(&window_buttons);
    {
        let window = window.clone();
        close_button.connect_clicked(move |_| window.close());
    }
    {
        let window = window.clone();
        minimize_button.connect_clicked(move |_| window.minimize());
    }
    {
        let window = window.clone();
        fullscreen_button.connect_clicked(move |_| {
            if window.is_fullscreen() {
                window.unfullscreen();
            } else {
                window.fullscreen();
            }
        });
    }

    let brand_icon = gtk4::Image::from_paintable(Some(&gallery::texture_from_pixmap(
        &crate::render::brand_icon(26),
    )));
    let brand_text = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let brand_title = gtk4::Label::new(Some(APP_NAME));
    brand_title.set_xalign(0.0);
    brand_title.add_css_class("brand-title");
    let brand_sub = gtk4::Label::new(Some("Crosshair overlay for Linux"));
    brand_sub.set_xalign(0.0);
    brand_sub.add_css_class("brand-sub");
    brand_text.append(&brand_title);
    brand_text.append(&brand_sub);
    let brand = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    brand.set_valign(gtk4::Align::Center);
    brand.append(&brand_icon);
    brand.append(&brand_text);
    header.set_title_widget(Some(&brand));

    // Master switch: the same state as the floating Overlay pill, but visible
    // from anywhere in the window, including the top of the settings list.
    let master_toggle = gtk4::ToggleButton::new();
    master_toggle.add_css_class("master-toggle");
    master_toggle.set_valign(gtk4::Align::Center);
    master_toggle.set_tooltip_text(Some("Switch the crosshair overlay on or off"));
    let master_content = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
    master_content.set_valign(gtk4::Align::Center);
    let master_icon = gtk4::Image::from_icon_name("system-shutdown-symbolic");
    let master_label = gtk4::Label::new(Some("Off"));
    master_content.append(&master_icon);
    master_content.append(&master_label);
    master_toggle.set_child(Some(&master_content));
    header.pack_end(&master_toggle);

    window.set_titlebar(Some(&header));

    // ------------------------------------------------------------------
    // Content scaffolding
    // ------------------------------------------------------------------
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_kinetic_scrolling(true);

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    content.set_margin_top(18);
    content.set_margin_bottom(104);
    content.set_margin_start(22);
    content.set_margin_end(22);
    scroller.set_child(Some(&content));

    let page_overlay = gtk4::Overlay::new();
    page_overlay.set_child(Some(&scroller));
    window.set_child(Some(&page_overlay));

    let page_title = gtk4::Label::new(Some("Settings"));
    page_title.set_xalign(0.0);
    page_title.add_css_class("page-title");
    content.append(&page_title);
    let page_sub = gtk4::Label::new(Some("Tune the crosshair, its position, and the FPS counter."));
    page_sub.set_xalign(0.0);
    page_sub.set_wrap(true);
    page_sub.add_css_class("page-sub");
    page_sub.set_margin_bottom(6);
    content.append(&page_sub);

    let notice_revealer = gtk4::Revealer::new();
    notice_revealer.set_transition_type(gtk4::RevealerTransitionType::None);
    notice_revealer.set_reveal_child(false);
    let notice_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    notice_box.add_css_class("notice");
    let notice_icon = gtk4::Image::from_icon_name("dialog-information-symbolic");
    notice_icon.add_css_class("green");
    let notice_label = gtk4::Label::new(None);
    notice_label.set_xalign(0.0);
    notice_label.set_hexpand(true);
    notice_label.set_wrap(true);
    let notice_close = gtk4::Button::from_icon_name("window-close-symbolic");
    notice_close.set_has_frame(false);
    notice_close.set_valign(gtk4::Align::Center);
    notice_box.append(&notice_icon);
    notice_box.append(&notice_label);
    notice_box.append(&notice_close);
    notice_revealer.set_child(Some(&notice_box));
    content.append(&notice_revealer);
    {
        let revealer = notice_revealer.clone();
        notice_close.connect_clicked(move |_| revealer.set_reveal_child(false));
    }

    // ------------------------------------------------------------------
    // Appearance
    // ------------------------------------------------------------------
    content.append(&section_label("Appearance"));
    let appearance_card = row_card();
    appearance_card.append(&heading(
        "Color mode",
        Some("The cream palette is the default. Every theme keeps the same layout."),
    ));
    let theme_buttons = create_theme_buttons();
    let theme_segmented = segmented(
        &theme_buttons
            .iter()
            .map(|(_, button)| button)
            .collect::<Vec<_>>(),
    );
    appearance_card.append(&theme_segmented);
    content.append(&appearance_card);

    // ------------------------------------------------------------------
    // Crosshair
    // ------------------------------------------------------------------
    content.append(&section_label("Crosshair"));

    let preview_card = row_card();
    let (stage, preview_picture) = preview_stage(190, 150);
    preview_card.append(&stage);
    let preview_caption = gtk4::Label::new(None);
    preview_caption.set_xalign(0.0);
    preview_caption.set_wrap(true);
    preview_caption.set_max_width_chars(48);
    preview_caption.add_css_class("preview-caption");
    preview_card.append(&preview_caption);
    content.append(&preview_card);

    let style_card = row_card();
    style_card.append(&heading("Style", Some("Size, color, rotation, and opacity.")));
    let style_grid = gtk4::Grid::new();
    style_grid.set_column_spacing(12);
    style_grid.set_row_spacing(0);
    style_grid.set_hexpand(true);
    let size_scale = make_scale(16.0, 256.0, 1.0);
    let size_value = value_label();
    let hue_scale = make_scale(0.0, 360.0, 1.0);
    let hue_value = value_label();
    let rotation_scale = make_scale(-180.0, 180.0, 1.0);
    let rotation_value = value_label();
    let opacity_scale = make_scale(0.05, 1.0, 0.01);
    let opacity_value = value_label();
    style_grid.attach(&slider_row("Size", &size_scale, &size_value), 0, 0, 2, 1);
    style_grid.attach(&slider_row("Color hue", &hue_scale, &hue_value), 0, 1, 2, 1);
    style_grid.attach(
        &slider_row("Rotation", &rotation_scale, &rotation_value),
        0,
        2,
        2,
        1,
    );
    style_grid.attach(
        &slider_row("Opacity", &opacity_scale, &opacity_value),
        0,
        3,
        2,
        1,
    );
    style_card.append(&style_grid);
    let reset_style = gtk4::Button::with_label("Reset style");
    reset_style.add_css_class("ghost-button");
    reset_style.set_halign(gtk4::Align::Start);
    reset_style.set_tooltip_text(Some(
        "Restore the default size, color, rotation, opacity, shape, and outline",
    ));
    style_card.append(&reset_style);
    content.append(&style_card);

    let effects_card = row_card();
    effects_card.append(&heading(
        "Effects",
        Some("Keep the crosshair readable on bright and dark scenes."),
    ));
    let outline_switch = gtk4::Switch::new();
    effects_card.append(&switch_row(
        "image-x-generic-symbolic",
        "Outline",
        "Draw a contrasting rim around the crosshair.",
        &outline_switch,
    ));
    let outline_width_scale = make_scale(1.0, 5.0, 1.0);
    let outline_width_value = value_label();
    effects_card.append(&slider_row(
        "Outline width",
        &outline_width_scale,
        &outline_width_value,
    ));
    content.append(&effects_card);

    let shape_card = row_card();
    shape_card.append(&heading(
        "Custom shape",
        Some("A four-arm crosshair you can tune. Moving a slider switches to it."),
    ));
    let shape_grid = gtk4::Grid::new();
    shape_grid.set_column_spacing(12);
    shape_grid.set_row_spacing(0);
    shape_grid.set_hexpand(true);
    let gap_scale = make_scale(0.0, 14.0, 0.5);
    let gap_value = value_label();
    let arm_scale = make_scale(1.0, 16.0, 0.5);
    let arm_value = value_label();
    let thickness_scale = make_scale(0.5, 8.0, 0.25);
    let thickness_value = value_label();
    let dot_scale = make_scale(0.0, 8.0, 0.25);
    let dot_value = value_label();
    shape_grid.attach(&slider_row("Center gap", &gap_scale, &gap_value), 0, 0, 2, 1);
    shape_grid.attach(&slider_row("Arm length", &arm_scale, &arm_value), 0, 1, 2, 1);
    shape_grid.attach(
        &slider_row("Thickness", &thickness_scale, &thickness_value),
        0,
        2,
        2,
        1,
    );
    shape_grid.attach(
        &slider_row("Center dot", &dot_scale, &dot_value),
        0,
        3,
        2,
        1,
    );
    shape_card.append(&shape_grid);
    let shape_use = gtk4::Button::with_label("Use custom shape");
    shape_use.add_css_class("ghost-button");
    shape_use.set_halign(gtk4::Align::Start);
    shape_use.set_tooltip_text(Some("Switch the overlay to this parametric crosshair"));
    shape_card.append(&shape_use);
    let shape_hint = gtk4::Label::new(None);
    shape_hint.set_xalign(0.0);
    shape_hint.set_wrap(true);
    shape_hint.add_css_class("hint");
    shape_card.append(&shape_hint);
    content.append(&shape_card);

    let crosshair_card = row_card();
    crosshair_card.append(&heading("Library", Some("Pick a built-in design or one of your imports.")));
    let builtin_tab = gtk4::ToggleButton::with_label("Built-in");
    let custom_tab = gtk4::ToggleButton::with_label("Custom");
    custom_tab.set_group(Some(&builtin_tab));
    let starts_custom = controller.config().style.crosshair.starts_with("file:");
    builtin_tab.set_active(!starts_custom);
    custom_tab.set_active(starts_custom);
    let crosshair_tabs = segmented(&[&builtin_tab, &custom_tab]);
    crosshair_card.append(&crosshair_tabs);

    let tile_flow = gtk4::FlowBox::new();
    tile_flow.set_selection_mode(gtk4::SelectionMode::None);
    tile_flow.set_homogeneous(true);
    tile_flow.set_column_spacing(8);
    tile_flow.set_row_spacing(8);
    tile_flow.set_min_children_per_line(5);
    tile_flow.set_max_children_per_line(8);
    tile_flow.set_valign(gtk4::Align::Start);
    crosshair_card.append(&tile_flow);

    let import_button = gtk4::Button::with_label("Import…");
    import_button.set_tooltip_text(Some("Copy an SVG or PNG into your crosshair collection"));
    let design_button = gtk4::Button::with_label("Design…");
    design_button.set_tooltip_text(Some("Create a crosshair from simple shapes"));
    let reload_button = gtk4::Button::from_icon_name("view-refresh-symbolic");
    reload_button.set_tooltip_text(Some("Rescan the crosshair folder"));
    let crosshair_actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    crosshair_actions.append(&import_button);
    crosshair_actions.append(&design_button);
    crosshair_actions.append(&reload_button);
    crosshair_actions.set_visible(false);
    crosshair_card.append(&crosshair_actions);
    content.append(&crosshair_card);

    // ------------------------------------------------------------------
    // Position
    // ------------------------------------------------------------------
    content.append(&section_label("Position"));
    let position_card = row_card();
    position_card.append(&heading("Placement", Some("Center it, place it by pixel, or follow the cursor.")));
    let center_button = gtk4::ToggleButton::with_label("Center");
    let custom_button = gtk4::ToggleButton::with_label("Custom");
    let follow_button = gtk4::ToggleButton::with_label("Follow");
    custom_button.set_group(Some(&center_button));
    follow_button.set_group(Some(&center_button));
    position_card.append(&segmented(&[&center_button, &custom_button, &follow_button]));
    content.append(&position_card);

    let offset_card = row_card();
    offset_card.append(&heading("Fine tuning", Some("Coordinates depend on the selected placement mode.")));
    let offset_grid = gtk4::Grid::new();
    offset_grid.set_column_spacing(12);
    offset_grid.set_row_spacing(10);
    offset_grid.set_hexpand(true);
    let offset_x_label = field_label("X offset");
    let offset_y_label = field_label("Y offset");
    let offset_x = gtk4::SpinButton::with_range(-10000.0, 10000.0, 1.0);
    let offset_y = gtk4::SpinButton::with_range(-10000.0, 10000.0, 1.0);
    for spin in [&offset_x, &offset_y] {
        spin.set_digits(0);
        spin.set_width_chars(7);
        spin.set_numeric(true);
        spin.set_hexpand(true);
    }
    offset_grid.attach(&offset_x_label, 0, 0, 1, 1);
    offset_grid.attach(&offset_x, 1, 0, 1, 1);
    offset_grid.attach(&offset_y_label, 0, 1, 1, 1);
    offset_grid.attach(&offset_y, 1, 1, 1, 1);
    offset_card.append(&offset_grid);
    let position_hint = gtk4::Label::new(None);
    position_hint.set_xalign(0.0);
    position_hint.set_wrap(true);
    position_hint.add_css_class("hint");
    offset_card.append(&position_hint);
    let center_offsets = gtk4::Button::with_label("Reset offsets");
    center_offsets.add_css_class("ghost-button");
    center_offsets.set_halign(gtk4::Align::Start);
    offset_card.append(&center_offsets);
    content.append(&offset_card);

    // ------------------------------------------------------------------
    // Display
    // ------------------------------------------------------------------
    content.append(&section_label("Display"));
    let all_displays_switch = gtk4::Switch::new();
    let all_displays_card = row_card();
    all_displays_card.append(&switch_row(
        "video-display-symbolic",
        "Show on all displays",
        "Draw the crosshair on every connected monitor.",
        &all_displays_switch,
    ));
    content.append(&all_displays_card);

    let display_card = row_card();
    display_card.append(&heading("Target display", None));
    let display_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    display_card.append(&display_box);
    let display_note = gtk4::Label::new(None);
    display_note.set_xalign(0.0);
    display_note.set_wrap(true);
    display_note.add_css_class("hint");
    display_card.append(&display_note);
    content.append(&display_card);

    // ------------------------------------------------------------------
    // Games: per-game profiles and auto-hide
    // ------------------------------------------------------------------
    content.append(&section_label("Games"));
    let auto_switch_switch = gtk4::Switch::new();
    let auto_hide_switch = gtk4::Switch::new();
    let fullscreen_hide_switch = gtk4::Switch::new();
    let profiles_card = row_card();
    profiles_card.append(&heading(
        "Per-game profiles",
        Some("Save the current style and position, then match it by window class, title, or process."),
    ));
    profiles_card.append(&switch_row(
        "view-grid-symbolic",
        "Switch profiles automatically",
        "Use the matching profile whenever its game window is focused.",
        &auto_switch_switch,
    ));

    let profile_grid = gtk4::Grid::new();
    profile_grid.set_column_spacing(12);
    profile_grid.set_row_spacing(8);
    profile_grid.set_hexpand(true);
    let profile_name = gtk4::Entry::new();
    profile_name.set_placeholder_text(Some("Profile name"));
    profile_name.set_hexpand(true);
    let profile_class = gtk4::Entry::new();
    profile_class.set_placeholder_text(Some("Window class, e.g. cs2"));
    profile_class.set_hexpand(true);
    profile_class.add_css_class("mono");
    let profile_title = gtk4::Entry::new();
    profile_title.set_placeholder_text(Some("Title contains (optional)"));
    profile_title.set_hexpand(true);
    let profile_process = gtk4::Entry::new();
    profile_process.set_placeholder_text(Some("Process name (optional)"));
    profile_process.set_hexpand(true);
    profile_process.add_css_class("mono");
    profile_grid.attach(&field_label("Name"), 0, 0, 1, 1);
    profile_grid.attach(&profile_name, 1, 0, 1, 1);
    profile_grid.attach(&field_label("Window class"), 0, 1, 1, 1);
    profile_grid.attach(&profile_class, 1, 1, 1, 1);
    profile_grid.attach(&field_label("Title"), 0, 2, 1, 1);
    profile_grid.attach(&profile_title, 1, 2, 1, 1);
    profile_grid.attach(&field_label("Process"), 0, 3, 1, 1);
    profile_grid.attach(&profile_process, 1, 3, 1, 1);
    profiles_card.append(&profile_grid);

    let profile_add = gtk4::Button::with_label("Save current style as profile");
    profile_add.add_css_class("ghost-button");
    profile_add.set_halign(gtk4::Align::Start);
    profile_add.set_tooltip_text(Some(
        "Store the current crosshair and position. Empty matchers use the focused window.",
    ));
    profiles_card.append(&profile_add);

    let profiles_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    profiles_card.append(&profiles_box);
    let profile_status = gtk4::Label::new(None);
    profile_status.set_xalign(0.0);
    profile_status.set_wrap(true);
    profile_status.add_css_class("hint");
    profiles_card.append(&profile_status);
    let games_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    profiles_card.set_hexpand(true);
    games_row.append(&profiles_card);
    games_row.append(&tutorial_card());
    content.append(&games_row);

    let auto_hide_card = row_card();
    auto_hide_card.append(&heading(
        "Auto-hide",
        Some("Hide the overlay when the focused window is not a game."),
    ));
    auto_hide_card.append(&switch_row(
        "view-conceal-symbolic",
        "Hide outside profiles",
        "Show the crosshair only while a window matches one of your profiles.",
        &auto_hide_switch,
    ));
    auto_hide_card.append(&switch_row(
        "view-fullscreen-symbolic",
        "Hide when not fullscreen",
        "Show the crosshair only while the focused window is fullscreen.",
        &fullscreen_hide_switch,
    ));
    let auto_hide_hint = gtk4::Label::new(None);
    auto_hide_hint.set_xalign(0.0);
    auto_hide_hint.set_wrap(true);
    auto_hide_hint.add_css_class("hint");
    auto_hide_card.append(&auto_hide_hint);
    content.append(&auto_hide_card);

    // ------------------------------------------------------------------
    // FPS monitor
    // ------------------------------------------------------------------
    content.append(&section_label("FPS Monitor"));
    let fps_switch = gtk4::Switch::new();
    let fps_switch_card = row_card();
    fps_switch_card.append(&switch_row(
        "utilities-system-monitor-symbolic",
        "Show FPS counter",
        "A small pill that counts how often the display actually presents a frame.",
        &fps_switch,
    ));
    content.append(&fps_switch_card);

    let fps_options_card = row_card();
    fps_options_card.append(&heading(
        "Counter placement",
        Some("Pick a corner; the counter uses the same display as the crosshair."),
    ));
    let fps_corner_buttons = FpsCorner::ALL
        .iter()
        .map(|corner| {
            let button = gtk4::ToggleButton::with_label(corner.glyph());
            button.set_tooltip_text(Some(corner.label()));
            (button, *corner)
        })
        .collect::<Vec<_>>();
    for index in 1..fps_corner_buttons.len() {
        let first = fps_corner_buttons[0].0.clone();
        fps_corner_buttons[index].0.set_group(Some(&first));
    }
    fps_corner_buttons[0].0.set_active(true);
    let fps_corner_widgets = fps_corner_buttons
        .iter()
        .map(|(button, _)| button)
        .collect::<Vec<_>>();
    fps_options_card.append(&segmented(&fps_corner_widgets));

    let fps_opacity_scale =
        gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.2, 1.0, 0.05);
    fps_opacity_scale.set_draw_value(false);
    fps_opacity_scale.set_hexpand(true);
    let fps_opacity_value = gtk4::Label::new(None);
    fps_opacity_value.set_width_chars(5);
    fps_opacity_value.set_xalign(1.0);
    fps_options_card.append(&slider_row(
        "Counter opacity",
        &fps_opacity_scale,
        &fps_opacity_value,
    ));

    let hz_row = setting_row(
        "preferences-system-time-symbolic",
        "Display refresh",
        Some("Reported by the display server for the selected monitor."),
    );
    let fps_hz_label = gtk4::Label::new(None);
    fps_hz_label.add_css_class("hz-badge");
    fps_hz_label.set_valign(gtk4::Align::Center);
    hz_row.append(&fps_hz_label);
    fps_options_card.append(&hz_row);

    let fps_note = gtk4::Label::new(Some(
        "On native Wayland the counter follows compositor frame callbacks, and on X11 it samples the display clock. Under XWayland it reports the display refresh rate. A game in exclusive fullscreen may present differently; this is not an in-game FPS counter.",
    ));
    fps_note.set_xalign(0.0);
    fps_note.set_wrap(true);
    fps_note.add_css_class("hint");
    fps_options_card.append(&fps_note);
    content.append(&fps_options_card);

    // ------------------------------------------------------------------
    // General
    // ------------------------------------------------------------------
    content.append(&section_label("General"));
    let tray_switch = gtk4::Switch::new();
    let tray_card = row_card();
    tray_card.append(&switch_row(
        "preferences-desktop-notification-symbolic",
        "Tray icon",
        "Keep the crosshair reachable from the system tray.",
        &tray_switch,
    ));
    content.append(&tray_card);

    let hotkey_card = row_card();
    hotkey_card.append(&heading("Toggle hotkey", Some("Use a global shortcut such as Ctrl+Shift+X.")));
    let hotkey_entry = gtk4::Entry::new();
    hotkey_entry.set_placeholder_text(Some("Ctrl+Shift+X"));
    hotkey_entry.set_hexpand(true);
    hotkey_entry.set_width_chars(16);
    hotkey_entry.add_css_class("mono");
    let hotkey_apply = gtk4::Button::with_label("Apply");
    let hotkey_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    hotkey_row.append(&hotkey_entry);
    hotkey_row.append(&hotkey_apply);
    hotkey_card.append(&hotkey_row);
    let hotkey_status = gtk4::Label::new(None);
    hotkey_status.set_xalign(0.0);
    hotkey_status.set_wrap(true);
    hotkey_status.add_css_class("hint");
    hotkey_card.append(&hotkey_status);
    content.append(&hotkey_card);

    let gnome_card = row_card();
    gnome_card.append(&heading(
        "GNOME Wayland",
        Some("GNOME does not support wlr-layer-shell. The bundled extension draws the overlay in the Shell instead."),
    ));
    let gnome_hint = gtk4::Label::new(None);
    gnome_hint.set_xalign(0.0);
    gnome_hint.set_wrap(true);
    gnome_hint.add_css_class("hint");
    gnome_card.append(&gnome_hint);
    let gnome_install = gtk4::Button::with_label("Install GNOME extension");
    gnome_install.add_css_class("ghost-button");
    gnome_install.set_halign(gtk4::Align::Start);
    gnome_card.append(&gnome_install);
    gnome_card.set_visible(false);
    content.append(&gnome_card);

    let backend_card = row_card();
    let backend_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
    backend_row.set_valign(gtk4::Align::Center);
    backend_row.append(&icon_disc("computer-symbolic"));
    let backend_text = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    backend_text.set_hexpand(true);
    let backend_label = gtk4::Label::new(None);
    backend_label.set_xalign(0.0);
    backend_label.set_wrap(true);
    backend_label.add_css_class("row-title");
    backend_text.append(&backend_label);
    let backend_hint = gtk4::Label::new(None);
    backend_hint.set_xalign(0.0);
    backend_hint.set_wrap(true);
    backend_hint.add_css_class("row-sub");
    backend_text.append(&backend_hint);
    backend_row.append(&backend_text);
    backend_card.append(&backend_row);
    content.append(&backend_card);

    let quit_card = row_card();
    let quit_row = setting_row(
        "application-exit-symbolic",
        "Quit Crosshair Linux",
        Some("Stop the app and remove the crosshair and FPS counter."),
    );
    let quit_button = gtk4::Button::with_label("Quit");
    quit_button.add_css_class("ghost-button");
    quit_row.append(&quit_button);
    quit_card.append(&quit_row);
    content.append(&quit_card);

    // ------------------------------------------------------------------
    // Footer
    // ------------------------------------------------------------------
    let footer = gtk4::Label::new(None);
    footer.set_xalign(0.5);
    footer.set_use_markup(true);
    footer.set_wrap(true);
    footer.add_css_class("footer");
    footer.set_markup(&format!(
        "Crosshair Linux {version} · Free &amp; open source · MIT · <a href=\"https://github.com/DexytF3\">GitHub</a> · Made by Dexytf3 · Inspired by <a href=\"https://github.com/dilates/crosshair\">Dilates Crosshair</a>",
        version = APP_VERSION
    ));
    footer.connect_activate_link(|_, uri| {
        if let Err(err) = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>)
        {
            eprintln!("crosshair-linux: could not open {uri}: {err}");
        }
        glib::Propagation::Stop
    });
    content.append(&footer);

    // ------------------------------------------------------------------
    // Floating pill
    // ------------------------------------------------------------------
    let overlay_toggle = gtk4::ToggleButton::new();
    let overlay_pill_content = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let overlay_pill_icon = gtk4::Image::from_icon_name("video-display-symbolic");
    let overlay_pill_label = gtk4::Label::new(Some("Overlay"));
    overlay_pill_label.add_css_class("pill-label");
    overlay_pill_content.append(&overlay_pill_icon);
    overlay_pill_content.append(&overlay_pill_label);
    overlay_toggle.set_child(Some(&overlay_pill_content));
    overlay_toggle.set_tooltip_text(Some("Show or hide the crosshair overlay"));

    let about_button = gtk4::Button::from_icon_name("help-about-symbolic");
    about_button.add_css_class("pill-icon");
    about_button.set_tooltip_text(Some("About Crosshair Linux"));

    let pill = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    pill.add_css_class("pill-nav");
    pill.set_halign(gtk4::Align::Center);
    pill.set_valign(gtk4::Align::End);
    pill.set_margin_bottom(18);
    pill.append(&overlay_toggle);
    pill.append(&about_button);
    page_overlay.add_overlay(&pill);

    // ------------------------------------------------------------------
    // Signal handlers
    // ------------------------------------------------------------------
    {
        let controller = controller.clone();
        let sync = sync.clone();
        overlay_toggle.connect_toggled(move |button| {
            if sync.get() {
                return;
            }
            controller.set_enabled(button.is_active());
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        master_toggle.connect_toggled(move |button| {
            if sync.get() {
                return;
            }
            controller.set_enabled(button.is_active());
        });
    }
    {
        for (theme, button) in &theme_buttons {
            let controller = controller.clone();
            let sync = sync.clone();
            let theme = *theme;
            button.connect_toggled(move |button| {
                if sync.get() || !button.is_active() {
                    return;
                }
                controller.set_theme(theme);
            });
        }
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        size_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let size = scale.value().round().clamp(16.0, 256.0) as u32;
            controller.update_style(move |style| style.size = size);
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        hue_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let hue = scale.value() as f32;
            controller.update_style(move |style| style.hue = hue);
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        rotation_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let rotation = scale.value() as f32;
            controller.update_style(move |style| style.rotation = rotation);
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        opacity_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let opacity = scale.value() as f32;
            controller.update_style(move |style| style.opacity = opacity);
        });
    }
    {
        let controller = controller.clone();
        reset_style.connect_clicked(move |_| controller.reset_style());
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        outline_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            let enabled = switch.is_active();
            controller.update_style(move |style| style.outline = enabled);
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        outline_width_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let width = scale.value().round().clamp(1.0, 5.0) as u32;
            controller.update_style(move |style| style.outline_width = width);
        });
    }
    {
        let controller = controller.clone();
        shape_use.connect_clicked(move |_| {
            controller.set_crosshair(PARAMETRIC_CROSSHAIR);
        });
    }
    for (scale, update) in [
        (
            gap_scale.clone(),
            (|shape: &mut crate::model::CrosshairShape, value: f32| shape.gap = value)
                as fn(&mut crate::model::CrosshairShape, f32),
        ),
        (
            arm_scale.clone(),
            (|shape: &mut crate::model::CrosshairShape, value: f32| shape.arm_length = value)
                as fn(&mut crate::model::CrosshairShape, f32),
        ),
        (
            thickness_scale.clone(),
            (|shape: &mut crate::model::CrosshairShape, value: f32| shape.thickness = value)
                as fn(&mut crate::model::CrosshairShape, f32),
        ),
        (
            dot_scale.clone(),
            (|shape: &mut crate::model::CrosshairShape, value: f32| shape.dot_radius = value)
                as fn(&mut crate::model::CrosshairShape, f32),
        ),
    ] {
        let controller = controller.clone();
        let sync = sync.clone();
        scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            let value = scale.value() as f32;
            controller.update_style(move |style| {
                update(&mut style.shape, value);
                style.crosshair = PARAMETRIC_CROSSHAIR.to_string();
            });
        });
    }

    {
        let controller = controller.clone();
        let window = window.clone();
        import_button.connect_clicked(move |_| {
            open_import_dialog(&window, &controller);
        });
    }
    {
        let controller = controller.clone();
        let window = window.clone();
        design_button.connect_clicked(move |_| {
            designer::present(&window, &controller);
        });
    }
    {
        let controller = controller.clone();
        reload_button.connect_clicked(move |_| {
            controller.reload_crosshairs();
            controller.notice("Crosshair collection rescanned.");
        });
    }

    {
        let controller = controller.clone();
        let sync = sync.clone();
        all_displays_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_show_all(switch.is_active());
        });
    }

    {
        let controller_center = controller.clone();
        let controller_custom = controller.clone();
        let controller_follow = controller.clone();
        let sync_center = sync.clone();
        let sync_custom = sync.clone();
        let sync_follow = sync.clone();
        center_button.connect_toggled(move |button| {
            if sync_center.get() || !button.is_active() {
                return;
            }
            controller_center.set_position_mode(PositionMode::Center);
        });
        custom_button.connect_toggled(move |button| {
            if sync_custom.get() || !button.is_active() {
                return;
            }
            controller_custom.set_position_mode(PositionMode::Pixel);
        });
        follow_button.connect_toggled(move |button| {
            if sync_follow.get() || !button.is_active() {
                return;
            }
            controller_follow.set_position_mode(PositionMode::Follow);
        });
    }
    {
        let controller_x = controller.clone();
        let controller_y = controller.clone();
        let sync_x = sync.clone();
        let sync_y = sync.clone();
        offset_x.connect_value_changed(move |spin| {
            if sync_x.get() {
                return;
            }
            let value = spin.value().round() as i32;
            controller_x.update_position(move |position| position.x = value);
        });
        offset_y.connect_value_changed(move |spin| {
            if sync_y.get() {
                return;
            }
            let value = spin.value().round() as i32;
            controller_y.update_position(move |position| position.y = value);
        });
    }
    {
        let controller = controller.clone();
        center_offsets.connect_clicked(move |_| {
            controller.update_position(|position| {
                position.x = 0;
                position.y = 0;
            });
        });
    }

    {
        let controller = controller.clone();
        let sync = sync.clone();
        fps_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_fps_enabled(switch.is_active());
        });
    }
    {
        for (button, corner) in &fps_corner_buttons {
            let controller = controller.clone();
            let sync = sync.clone();
            let corner = *corner;
            button.connect_toggled(move |button| {
                if sync.get() || !button.is_active() {
                    return;
                }
                controller.set_fps_corner(corner);
            });
        }
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        fps_opacity_scale.connect_value_changed(move |scale| {
            if sync.get() {
                return;
            }
            controller.set_fps_opacity(scale.value() as f32);
        });
    }

    {
        let controller = controller.clone();
        let sync = sync.clone();
        tray_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_tray_enabled(switch.is_active());
        });
    }
    {
        let controller = controller.clone();
        let hotkey_for_button = hotkey_entry.clone();
        hotkey_apply.connect_clicked(move |_| {
            controller.apply_hotkey_entry(&hotkey_for_button);
        });
    }
    {
        let controller = controller.clone();
        hotkey_entry.connect_activate(move |entry| {
            controller.apply_hotkey_entry(entry);
        });
    }
    {
        let controller = controller.clone();
        about_button.connect_clicked(move |_| controller.show_about());
    }
    {
        let controller = controller.clone();
        quit_button.connect_clicked(move |_| controller.quit());
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        auto_switch_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_auto_switch_profiles(switch.is_active());
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        auto_hide_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_auto_hide_unmatched(switch.is_active());
        });
    }
    {
        let controller = controller.clone();
        let sync = sync.clone();
        fullscreen_hide_switch.connect_active_notify(move |switch| {
            if sync.get() {
                return;
            }
            controller.set_auto_hide_not_fullscreen(switch.is_active());
        });
    }
    {
        let controller = controller.clone();
        let name_entry = profile_name.clone();
        let class_entry = profile_class.clone();
        let title_entry = profile_title.clone();
        let process_entry = profile_process.clone();
        profile_add.connect_clicked(move |_| {
            controller.add_profile(
                &name_entry.text(),
                &class_entry.text(),
                &title_entry.text(),
                &process_entry.text(),
            );
        });
    }
    {
        let controller = controller.clone();
        gnome_install.connect_clicked(move |_| controller.install_gnome_extension());
    }

    let customs = gallery::custom_crosshairs(controller.config().custom_dir.as_deref());
    let ui = Rc::new(Ui {
        window: window.clone(),
        sync,
        thumb_cache: RefCell::new(HashMap::new()),
        overlay_toggle,
        master_toggle,
        master_label,
        theme_buttons: RefCell::new(theme_buttons),
        preview_picture,
        preview_caption,
        size_scale,
        size_value,
        hue_scale,
        hue_value,
        rotation_scale,
        rotation_value,
        opacity_scale,
        opacity_value,
        outline_switch,
        outline_width_scale,
        outline_width_value,
        gap_scale,
        gap_value,
        arm_scale,
        arm_value,
        thickness_scale,
        thickness_value,
        dot_scale,
        dot_value,
        shape_use,
        shape_hint,
        reset_style,
        builtin_button: builtin_tab,
        custom_button: custom_tab,
        show_custom: Cell::new(starts_custom),
        crosshair_actions,
        tile_flow,
        tiles: RefCell::new(Vec::new()),
        tiles_theme: Cell::new(None),
        tiles_dirty: Cell::new(true),
        customs: RefCell::new(customs),
        display_box,
        display_buttons: RefCell::new(Vec::new()),
        display_ids: RefCell::new(Vec::new()),
        display_note,
        all_displays_switch,
        auto_switch_switch,
        auto_hide_switch,
        fullscreen_hide_switch,
        profile_name,
        profile_class,
        profile_title,
        profile_process,
        profile_add,
        profile_status,
        profiles_box,
        auto_hide_hint,
        gnome_card,
        gnome_hint,
        gnome_install,
        mode_buttons: RefCell::new(vec![
            (PositionMode::Center, center_button),
            (PositionMode::Pixel, custom_button),
            (PositionMode::Follow, follow_button),
        ]),
        offset_x,
        offset_y,
        offset_x_label,
        offset_y_label,
        position_hint,
        fps_switch,
        fps_corner_buttons: RefCell::new(
            fps_corner_buttons
                .into_iter()
                .map(|(button, corner)| (corner, button))
                .collect(),
        ),
        fps_opacity_scale,
        fps_opacity_value,
        fps_hz_label,
        tray_switch,
        hotkey_entry,
        hotkey_apply,
        hotkey_status,
        backend_label,
        backend_hint,
        notice_revealer,
        notice_label,
        notice_source: RefCell::new(None),
    });

    {
        let ui_handle = ui.clone();
        let controller = controller.clone();
        ui.builtin_button.connect_toggled(move |button| {
            if ui_handle.sync.get() || !button.is_active() {
                return;
            }
            ui_handle.show_custom.set(false);
            ui_handle.tiles_dirty.set(true);
            refresh(&controller, &ui_handle);
        });
    }
    {
        let ui_handle = ui.clone();
        let controller = controller.clone();
        ui.custom_button.connect_toggled(move |button| {
            if ui_handle.sync.get() || !button.is_active() {
                return;
            }
            ui_handle.show_custom.set(true);
            ui_handle.tiles_dirty.set(true);
            refresh(&controller, &ui_handle);
        });
    }
    (window, ui)
}

fn create_theme_buttons() -> Vec<(Theme, gtk4::ToggleButton)> {
    let mut buttons = Vec::new();
    let mut first: Option<gtk4::ToggleButton> = None;
    for theme in Theme::ALL {
        let button = gtk4::ToggleButton::with_label(theme.label());
        if let Some(first) = first.as_ref() {
            button.set_group(Some(first));
        } else {
            first = Some(button.clone());
        }
        buttons.push((theme, button));
    }
    buttons
}

fn open_import_dialog(window: &gtk4::ApplicationWindow, controller: &Controller) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title("Import crosshair");
    dialog.set_modal(true);
    let filter = gtk4::FileFilter::new();
    filter.set_name(Some("Crosshair images (SVG, PNG)"));
    filter.add_pattern("*.svg");
    filter.add_pattern("*.png");
    filter.add_pattern("*.SVG");
    filter.add_pattern("*.PNG");
    let filters = gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));

    let hold = dialog.clone();
    let controller = controller.clone();
    dialog.open_multiple(
        Some(window),
        None::<&gio::Cancellable>,
        move |result| {
            let _keep_dialog_alive = &hold;
            match result {
                Ok(files) => {
                    let mut paths = Vec::new();
                    for index in 0..files.n_items() {
                        let Some(file) = files.item(index).and_downcast::<gio::File>() else {
                            continue;
                        };
                        if let Some(path) = file.path() {
                            paths.push(path);
                        }
                    }
                    if paths.is_empty() {
                        return;
                    }
                    match gallery::import_files(&paths) {
                        Ok(imported) => {
                            if let Some(first) = imported.first() {
                                controller.set_crosshair(&format!("file:{}", first.display()));
                            }
                            let count = imported.len();
                            controller.reload_crosshairs();
                            controller.notice(format!(
                                "Imported {count} crosshair{}.",
                                if count == 1 { "" } else { "s" }
                            ));
                        }
                        Err(err) => controller.notice(err),
                    }
                }
                Err(err) => {
                    if !err.matches(gio::IOErrorEnum::Cancelled) {
                        controller.notice(format!("Import failed: {err}"));
                    }
                }
            }
        },
    );
}

fn tile_button(
    ui: &Ui,
    source: &str,
    label: &str,
    tint: Option<[u8; 4]>,
) -> gtk4::Button {
    let button = gtk4::Button::new();
    button.add_css_class("tile");
    button.set_tooltip_text(Some(label));
    button.set_accessible_role(gtk4::AccessibleRole::Button);
    let texture = gallery::thumbnail(&ui.thumb_cache, source, 38, tint);
    let picture = gtk4::Picture::new();
    picture.set_paintable(Some(&texture));
    picture.set_content_fit(gtk4::ContentFit::Contain);
    picture.set_size_request(38, 38);
    button.set_child(Some(&picture));
    button
}

fn rebuild_tiles(controller: &Controller, ui: &Rc<Ui>, theme: Theme) {
    while let Some(child) = ui.tile_flow.first_child() {
        ui.tile_flow.remove(&child);
    }
    let mut tiles = Vec::new();
    if ui.show_custom.get() {
        let customs = ui.customs.borrow().clone();
        for (source, label) in customs {
            let button = tile_button(ui, &source, &label, None);
            let controller = controller.clone();
            let clicked = source.clone();
            button.connect_clicked(move |_| controller.set_crosshair(&clicked));
            ui.tile_flow.insert(&button, -1);
            tiles.push((source, button));
        }
    } else {
        let tint = gallery::theme_tint(theme);
        for (name, _) in assets::BUILTINS {
            let source = format!("builtin:{name}");
            let label = assets::pretty_name(name);
            let button = tile_button(ui, &source, &label, Some(tint));
            let controller = controller.clone();
            let clicked = source.clone();
            button.connect_clicked(move |_| controller.set_crosshair(&clicked));
            ui.tile_flow.insert(&button, -1);
            tiles.push((source, button));
        }
    }
    *ui.tiles.borrow_mut() = tiles;
    ui.tiles_theme.set(Some(theme));
    ui.tiles_dirty.set(false);
}

fn rebuild_display_buttons(controller: &Controller, ui: &Rc<Ui>, displays: &[DisplayInfo]) {
    let ids: Vec<String> = displays.iter().map(|display| display.id.clone()).collect();
    if *ui.display_ids.borrow() == ids {
        return;
    }
    while let Some(child) = ui.display_box.first_child() {
        ui.display_box.remove(&child);
    }
    let mut buttons = Vec::new();
    for display in displays {
        let button = gtk4::Button::new();
        button.add_css_class("display-card");
        button.set_valign(gtk4::Align::Center);
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let icon = gtk4::Image::from_icon_name("video-display-symbolic");
        row.append(&icon);
        let text = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
        text.set_hexpand(true);
        let name = gtk4::Label::new(Some(&display.name));
        name.set_xalign(0.0);
        name.add_css_class("display-name");
        let hz = if display.refresh_hz > 0.0 {
            format!(" · {:.0} Hz", display.refresh_hz)
        } else {
            String::new()
        };
        let resolution = gtk4::Label::new(Some(&format!(
            "{} × {} · scale {}×{}",
            display.width,
            display.height,
            display.scale.max(1),
            hz
        )));
        resolution.set_xalign(0.0);
        resolution.add_css_class("display-res");
        text.append(&name);
        text.append(&resolution);
        row.append(&text);
        if display.primary {
            let badge = gtk4::Label::new(Some("Primary"));
            badge.add_css_class("badge");
            row.append(&badge);
        }
        button.set_child(Some(&row));
        let controller = controller.clone();
        let id = display.id.clone();
        button.connect_clicked(move |_| controller.set_display(Some(id.clone())));
        ui.display_box.append(&button);
        buttons.push((display.id.clone(), button));
    }
    *ui.display_buttons.borrow_mut() = buttons;
    *ui.display_ids.borrow_mut() = ids;
}

fn update_crosshair_tabs(ui: &Ui) {
    if ui.show_custom.get() {
        ui.builtin_button.remove_css_class("active");
        ui.custom_button.add_css_class("active");
    } else {
        ui.custom_button.remove_css_class("active");
        ui.builtin_button.add_css_class("active");
    }
    ui.crosshair_actions.set_visible(ui.show_custom.get());
}

fn rebuild_profile_rows(controller: &Controller, ui: &Rc<Ui>) {
    while let Some(child) = ui.profiles_box.first_child() {
        ui.profiles_box.remove(&child);
    }
    let config = controller.config();
    if config.profiles.is_empty() {
        let empty = gtk4::Label::new(Some(
            "No profiles yet. Focus a game and save the current style to create one.",
        ));
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        empty.add_css_class("hint");
        ui.profiles_box.append(&empty);
        return;
    }
    for (index, profile) in config.profiles.iter().enumerate() {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row.add_css_class("profile-row");
        let text = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        text.set_hexpand(true);
        let name = gtk4::Label::new(Some(&profile.name));
        name.set_xalign(0.0);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        name.add_css_class("row-title");
        let matcher = gtk4::Label::new(Some(&profile.matcher_label()));
        matcher.set_xalign(0.0);
        matcher.set_wrap(true);
        matcher.add_css_class("hint");
        matcher.add_css_class("mono");
        text.append(&name);
        text.append(&matcher);
        row.append(&text);

        let load = gtk4::Button::with_label("Load");
        load.add_css_class("ghost-button");
        load.set_tooltip_text(Some("Copy this profile into the editor"));
        {
            let controller = controller.clone();
            load.connect_clicked(move |_| controller.load_profile(index));
        }
        let update = gtk4::Button::with_label("Update");
        update.add_css_class("ghost-button");
        update.set_tooltip_text(Some("Overwrite this profile with the current style"));
        {
            let controller = controller.clone();
            update.connect_clicked(move |_| controller.update_profile_from_current(index));
        }
        let delete = gtk4::Button::from_icon_name("user-trash-symbolic");
        delete.add_css_class("ghost-button");
        delete.set_tooltip_text(Some("Delete this profile"));
        {
            let controller = controller.clone();
            delete.connect_clicked(move |_| controller.remove_profile(index));
        }
        row.append(&load);
        row.append(&update);
        row.append(&delete);
        ui.profiles_box.append(&row);
    }
}

pub fn refresh(controller: &Controller, ui: &Rc<Ui>) {
    let snapshot = controller.snapshot();
    let config = &snapshot.config;
    ui.sync.set(true);

    // Header / floating pill
    ui.overlay_toggle.set_active(config.overlay_on);
    if config.overlay_on {
        ui.overlay_toggle.add_css_class("active");
    } else {
        ui.overlay_toggle.remove_css_class("active");
    }
    ui.master_toggle.set_active(config.overlay_on);
    ui.master_label.set_text(if config.overlay_on { "On" } else { "Off" });

    // Theme
    for (theme, button) in ui.theme_buttons.borrow().iter() {
        let active = *theme == config.theme;
        button.set_active(active);
        if active {
            button.add_css_class("active");
        } else {
            button.remove_css_class("active");
        }
    }

    // Preview
    let texture = gallery::preview_texture(&config.style, 160);
    ui.preview_picture.set_paintable(Some(&texture));
    ui.preview_caption.set_text(&format!(
        "{} · {} px · {:.0}% opacity",
        gallery::label_for_source(&config.style.crosshair),
        config.style.clamped_size(),
        config.style.clamped_opacity() * 100.0
    ));

    // Style
    ui.size_scale.set_value(f64::from(config.style.clamped_size()));
    ui.size_value
        .set_text(&format!("{} px", config.style.clamped_size()));
    ui.hue_scale.set_value(f64::from(config.style.hue));
    ui.hue_value
        .set_text(&format!("{:.0}°", config.style.hue));
    ui.rotation_scale.set_value(f64::from(config.style.rotation));
    ui.rotation_value
        .set_text(&format!("{:.0}°", config.style.rotation));
    ui.opacity_scale
        .set_value(f64::from(config.style.clamped_opacity()));
    ui.opacity_value.set_text(&format!(
        "{:.0}%",
        config.style.clamped_opacity() * 100.0
    ));

    // Outline effects
    ui.outline_switch.set_active(config.style.outline);
    let outline_width = config.style.outline_width.clamp(1, 5);
    ui.outline_width_scale.set_value(f64::from(outline_width));
    ui.outline_width_value
        .set_text(&format!("{outline_width} px"));
    ui.outline_width_scale.set_sensitive(config.style.outline);

    // Parametric shape
    let shape = &config.style.shape;
    ui.gap_scale.set_value(f64::from(shape.gap.clamp(0.0, 14.0)));
    ui.gap_value
        .set_text(&format!("{:.1}", shape.gap.clamp(0.0, 14.0)));
    ui.arm_scale
        .set_value(f64::from(shape.arm_length.clamp(1.0, 16.0)));
    ui.arm_value
        .set_text(&format!("{:.1}", shape.arm_length.clamp(1.0, 16.0)));
    ui.thickness_scale
        .set_value(f64::from(shape.thickness.clamp(0.5, 8.0)));
    ui.thickness_value
        .set_text(&format!("{:.2}", shape.thickness.clamp(0.5, 8.0)));
    ui.dot_scale
        .set_value(f64::from(shape.dot_radius.clamp(0.0, 8.0)));
    ui.dot_value
        .set_text(&format!("{:.2}", shape.dot_radius.clamp(0.0, 8.0)));
    let parametric = config.style.is_parametric();
    ui.shape_use.set_label(if parametric {
        "Custom shape in use"
    } else {
        "Use custom shape"
    });
    ui.shape_use.set_sensitive(!parametric);
    ui.shape_hint.set_text(if parametric {
        "Showing the custom shape. Sliders update it live."
    } else {
        "Moving a slider switches to the custom shape."
    });

    // Crosshair
    update_crosshair_tabs(ui);
    if ui.tiles_dirty.get() || ui.tiles_theme.get() != Some(config.theme) {
        rebuild_tiles(controller, ui, config.theme);
    }
    for (source, button) in ui.tiles.borrow().iter() {
        if *source == config.style.crosshair {
            button.add_css_class("selected");
        } else {
            button.remove_css_class("selected");
        }
    }

    // Displays
    rebuild_display_buttons(controller, ui, &snapshot.displays);
    ui.all_displays_switch.set_active(config.show_on_all_displays);
    ui.all_displays_switch
        .set_sensitive(config.position.mode != PositionMode::Follow);
    let effective = snapshot.effective_display.as_deref();
    for (id, button) in ui.display_buttons.borrow().iter() {
        let selected = effective == Some(id.as_str());
        if selected {
            button.add_css_class("selected");
        } else {
            button.remove_css_class("selected");
        }
        button.set_sensitive(!config.show_on_all_displays);
    }
    let display_note = if snapshot.displays.is_empty() {
        "No displays reported. The overlay backend may not be available.".to_string()
    } else if snapshot.backend == Some(Backend::Gnome) {
        "GNOME Shell extension; one click-through Shell actor per selected monitor.".to_string()
    } else if snapshot.backend == Some(Backend::Wayland) {
        "Native Wayland output via wlr-layer-shell; one surface per selected display.".to_string()
    } else if snapshot.wayland_session {
        "Running through XWayland. GNOME does not implement wlr-layer-shell.".to_string()
    } else {
        "X11 override-redirect overlay; one click-through window per selected display."
            .to_string()
    };
    ui.display_note.set_text(&display_note);

    // Per-game profiles and auto-hide
    ui.auto_switch_switch.set_active(config.auto_switch_profiles);
    ui.auto_hide_switch.set_active(config.auto_hide_unmatched);
    ui.fullscreen_hide_switch
        .set_active(config.auto_hide_not_fullscreen);
    let tracking = snapshot.tracker_source;
    let tracking_ready = tracking.is_some();
    ui.auto_switch_switch.set_sensitive(tracking_ready);
    ui.auto_hide_switch.set_sensitive(tracking_ready);
    ui.fullscreen_hide_switch.set_sensitive(tracking_ready);
    let mut hide_hint = if let Some(source) = tracking {
        if snapshot.wayland_session
            && source.starts_with("X11")
            && snapshot.gnome_session
            && !snapshot.gnome_extension
        {
            "Focus tracking sees XWayland windows only. Install the bundled GNOME extension below for native Wayland games."
                .to_string()
        } else if snapshot.wayland_session && source.starts_with("X11") {
            "Focus tracking sees XWayland windows only in this session, so native Wayland games need manual control."
                .to_string()
        } else {
            format!("Focus tracking via {source}; the overlay still follows the master toggle.")
        }
    } else if snapshot.gnome_session && !snapshot.gnome_extension {
        "Focus tracking needs the bundled GNOME extension. Install it below, then restart the app."
            .to_string()
    } else if snapshot.wayland_session {
        "Focus tracking is only available through the GNOME extension or XWayland/X11 windows in this session, so auto-hide stays off."
            .to_string()
    } else {
        "Focus tracking is not available in this session, so auto-hide stays off.".to_string()
    };
    if config.auto_hide_unmatched && config.profiles.is_empty() {
        hide_hint.push_str(
            " With no profiles yet, this stays open so the overlay is never hidden by accident.",
        );
    }
    ui.auto_hide_hint.set_text(&hide_hint);
    let mut status = match snapshot.active_window.as_ref() {
        Some(window) => format!("Focused window: {}", window.describe()),
        None if tracking_ready => "Waiting for a focused window…".to_string(),
        None => "No focused window reported.".to_string(),
    };
    let active_name = snapshot
        .active_profile
        .and_then(|index| config.profiles.get(index))
        .map(|profile| profile.name.as_str());
    if let Some(name) = active_name {
        let self_focused = snapshot
            .active_window
            .as_ref()
            .is_some_and(|window| window.is_self_window());
        if self_focused {
            status.push_str(&format!(" Editing profile: {name}."));
        } else {
            status.push_str(&format!(" Active profile: {name}."));
        }
    } else if config.auto_switch_profiles && !config.profiles.is_empty() {
        status.push_str(" No profile matches the focused window.");
    }
    ui.profile_status.set_text(&status);
    rebuild_profile_rows(controller, ui);

    // GNOME extension
    ui.gnome_card
        .set_visible(snapshot.gnome_session && snapshot.wayland_session);
    if snapshot.gnome_session && snapshot.wayland_session {
        let (text, button) = if snapshot.gnome_extension {
            (
                "The extension is connected. The overlay is drawn by GNOME Shell and focus tracking is active.",
                "Reinstall GNOME extension",
            )
        } else {
            (
                "Install the bundled extension to draw above fullscreen Wayland games and enable per-game profiles. GNOME rescans extensions at login.",
                "Install GNOME extension",
            )
        };
        ui.gnome_hint.set_text(text);
        ui.gnome_install.set_label(button);
    }

    // Position
    for (mode, button) in ui.mode_buttons.borrow().iter() {
        let active = *mode == config.position.mode;
        button.set_active(active);
        if active {
            button.add_css_class("active");
        } else {
            button.remove_css_class("active");
        }
        if *mode == PositionMode::Follow {
            button.set_sensitive(snapshot.follow_available);
            button.set_tooltip_text(Some(if snapshot.follow_available {
                "Move the crosshair with the pointer"
            } else if snapshot.backend == Some(Backend::Gnome) {
                "Restart your session to load the updated GNOME extension, then Follow will work."
            } else if snapshot.wayland_session {
                "Follow cursor needs the GNOME extension on Wayland. Install it under GNOME Wayland."
            } else {
                "Follow cursor needs the X11 overlay backend"
            }));
        }
    }
    ui.offset_x.set_value(f64::from(config.position.x));
    ui.offset_y.set_value(f64::from(config.position.y));
    let (x_label, y_label) = match config.position.mode {
        PositionMode::Pixel => ("X position", "Y position"),
        _ => ("X offset", "Y offset"),
    };
    ui.offset_x_label.set_text(x_label);
    ui.offset_y_label.set_text(y_label);
    let mut hint = match config.position.mode {
        PositionMode::Center => {
            "Coordinates are offsets from the center of the selected display.".to_string()
        }
        PositionMode::Pixel => {
            "Coordinates are measured from the top-left corner of the selected display."
                .to_string()
        }
        PositionMode::Follow => {
            "The crosshair follows the pointer; offsets are relative to the pointer."
                .to_string()
        }
    };
    if !snapshot.follow_available {
        if snapshot.backend == Some(Backend::Gnome) {
            hint.push_str(
                " Restart your session to load the updated GNOME extension, then Follow will work.",
            );
        } else if snapshot.wayland_session {
            hint.push_str(
                " Follow cursor is unavailable until the GNOME extension is installed and connected.",
            );
        } else {
            hint.push_str(" Follow cursor needs the X11 overlay backend.");
        }
    }
    ui.position_hint.set_text(&hint);

    // FPS monitor
    ui.fps_switch.set_active(config.fps.enabled);
    for (corner, button) in ui.fps_corner_buttons.borrow().iter() {
        let active = *corner == config.fps.corner;
        button.set_active(active);
        if active {
            button.add_css_class("active");
        } else {
            button.remove_css_class("active");
        }
    }
    ui.fps_opacity_scale
        .set_value(f64::from(config.fps.clamped_opacity()));
    ui.fps_opacity_value.set_text(&format!(
        "{:.0}%",
        config.fps.clamped_opacity() * 100.0
    ));
    let hz = snapshot
        .displays
        .iter()
        .find(|display| Some(display.id.as_str()) == effective)
        .map(|display| display.refresh_hz)
        .unwrap_or(0.0);
    if hz > 0.0 {
        ui.fps_hz_label.set_text(&format!("{hz:.0} Hz"));
    } else {
        ui.fps_hz_label.set_text("— Hz");
    }

    // General
    ui.tray_switch.set_active(config.tray);
    if !ui.hotkey_entry.has_focus() {
        ui.hotkey_entry.set_text(&config.toggle_hotkey);
    }
    ui.hotkey_status.remove_css_class("danger");
    if let Some(error) = snapshot.hotkey_error.as_deref() {
        ui.hotkey_status.set_text(error);
        ui.hotkey_status.add_css_class("danger");
    } else if config.toggle_hotkey.trim().is_empty() {
        ui.hotkey_status
            .set_text("Global hotkeys are disabled. Enter a shortcut to enable them.");
    } else if let Some(backend) = snapshot.hotkey_backend {
        ui.hotkey_status.set_text(&format!(
            "Registered via {}. Leave empty to disable.",
            backend.label()
        ));
    } else {
        ui.hotkey_status
            .set_text("The shortcut is not registered yet. Press Apply to retry.");
    }

    let (backend_text, backend_hint) = match snapshot.backend {
        Some(Backend::X11) => (
            format!("Overlay backend: {}", Backend::X11.label()),
            "ARGB override-redirect windows with an empty XShape input region. Requires borderless windowed games.".to_string(),
        ),
        Some(Backend::Wayland) => (
            format!("Overlay backend: {}", Backend::Wayland.label()),
            "Layer-shell overlay surfaces with an empty input region. Follow-cursor is unavailable.".to_string(),
        ),
        Some(Backend::Gnome) => (
            format!("Overlay backend: {}", Backend::Gnome.label()),
            "The bundled Shell extension draws the crosshair in GNOME's top chrome, above fullscreen Wayland windows.".to_string(),
        ),
        None => (
            "Overlay backend: unavailable".to_string(),
            "No supported display server was detected. The settings window and tray still work."
                .to_string(),
        ),
    };
    ui.backend_label.set_text(&backend_text);
    ui.backend_hint.set_text(&backend_hint);

    ui.sync.set(false);
}

pub fn reload_crosshairs(controller: &Controller, ui: &Rc<Ui>) {
    let extra = controller.config().custom_dir;
    let customs = gallery::custom_crosshairs(extra.as_deref());
    *ui.customs.borrow_mut() = customs;
    ui.tiles_dirty.set(true);
    refresh(controller, ui);
}

pub fn show_notice(ui: &Rc<Ui>, message: &str) {
    if let Some(source) = ui.notice_source.borrow_mut().take() {
        // `SourceId::remove` panics if the source already fired, so ignore the
        // return value instead of letting GLib's failure abort the app.
        unsafe {
            glib::ffi::g_source_remove(source.as_raw());
        }
    }
    ui.notice_label.set_text(message);
    ui.notice_revealer.set_reveal_child(true);
    let weak = Rc::downgrade(ui);
    let source = glib::timeout_add_seconds_local_once(7, move || {
        if let Some(ui) = weak.upgrade() {
            ui.notice_source.borrow_mut().take();
            ui.notice_revealer.set_reveal_child(false);
        }
    });
    *ui.notice_source.borrow_mut() = Some(source);
}

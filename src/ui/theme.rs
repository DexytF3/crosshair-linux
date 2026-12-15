use crate::model::Theme;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: &'static str,
    pub bg2: &'static str,
    pub card: &'static str,
    pub card_alt: &'static str,
    pub border: &'static str,
    pub border_strong: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    pub on_accent: &'static str,
    pub accent_soft: &'static str,
    pub danger: &'static str,
    pub green: &'static str,
    pub checker_a: &'static str,
    pub checker_b: &'static str,
}

pub fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Cream => Palette {
            bg: "#f2efe4",
            bg2: "#e7e6d8",
            card: "#ffffff",
            card_alt: "#f6f3e9",
            border: "#e7e2d3",
            border_strong: "#d8d1bf",
            text: "#2b2723",
            muted: "#7c7467",
            accent: "#c05a32",
            on_accent: "#fff8f0",
            accent_soft: "#f6e4da",
            danger: "#b3402a",
            green: "#5f7a4e",
            checker_a: "#eeeadc",
            checker_b: "#e5e0d0",
        },
        Theme::Light => Palette {
            bg: "#f5f3fb",
            bg2: "#ece9f6",
            card: "#ffffff",
            card_alt: "#f8f6fe",
            border: "#ded9ee",
            border_strong: "#c6bfdf",
            text: "#1d1a2a",
            muted: "#69647e",
            accent: "#6d5bd0",
            on_accent: "#ffffff",
            accent_soft: "#eee9fb",
            danger: "#dc2626",
            green: "#5f7a4e",
            checker_a: "#f0edf8",
            checker_b: "#eae6f4",
        },
        Theme::Dark => Palette {
            bg: "#1d1c2a",
            bg2: "#232132",
            card: "#262435",
            card_alt: "#2e2b40",
            border: "#3a3752",
            border_strong: "#4d496b",
            text: "#eeecf7",
            muted: "#a9a5c2",
            accent: "#b7aee4",
            on_accent: "#1d1c2a",
            accent_soft: "#332f49",
            danger: "#f28b8b",
            green: "#b7aee4",
            checker_a: "#262435",
            checker_b: "#2c2a3c",
        },
        Theme::Amoled => Palette {
            bg: "#000000",
            bg2: "#08070e",
            card: "#0c0b14",
            card_alt: "#141220",
            border: "#211e31",
            border_strong: "#322e4b",
            text: "#f4f2fb",
            muted: "#948fae",
            accent: "#c0b7ec",
            on_accent: "#14111f",
            accent_soft: "#1c1929",
            danger: "#f28b8b",
            green: "#c0b7ec",
            checker_a: "#060509",
            checker_b: "#0b0912",
        },
    }
}

pub fn apply(provider: &gtk4::CssProvider, theme: Theme) {
    if let Some(settings) = gtk4::Settings::default() {
        // The app ships its own complete palette. Use the stock Adwaita
        // widgets underneath it so shapes, sizes, and icons stay native and
        // consistent regardless of the desktop's GTK theme.
        if settings.gtk_theme_name().as_deref() != Some("Adwaita") {
            settings.set_gtk_theme_name(Some("Adwaita"));
        }
        settings.set_gtk_application_prefer_dark_theme(matches!(
            theme,
            Theme::Dark | Theme::Amoled
        ));
        // GTK's own font name is the most reliable way to pick a family: the
        // desktop theme can outrank universal CSS selectors. Sizes still come
        // from the stylesheet below.
        settings.set_gtk_font_name(Some("Comfortaa 10"));
    }
    let css = css(theme);
    provider.load_from_data(&css);
}

pub fn css(theme: Theme) -> String {
    let p = palette(theme);
    format!(
        r#"
/* Map our palette onto the standard GTK color names so built-in widgets
   (switches, scales, checks, menus) follow the selected theme. */
@define-color accent_color {accent};
@define-color accent_bg_color {accent};
@define-color accent_fg_color {on_accent};
@define-color window_bg_color {bg};
@define-color window_fg_color {text};
@define-color view_bg_color {bg2};
@define-color view_fg_color {text};
@define-color headerbar_bg_color {bg};
@define-color headerbar_fg_color {text};
@define-color headerbar_border_color {bg};
@define-color headerbar_backdrop_color {bg};
@define-color card_bg_color {card};
@define-color card_fg_color {text};
@define-color popover_bg_color {card};
@define-color popover_fg_color {text};
@define-color dialog_bg_color {card};
@define-color dialog_fg_color {text};
@define-color success_color {green};
@define-color destructive_color {danger};

* {{
    outline: none;
    box-shadow: none;
    text-shadow: none;
}}

window,
window.background,
headerbar,
popover,
label,
button,
entry,
spinbutton,
dropdown,
menubutton {{
    font-family: "Comfortaa", "Quicksand", "Nunito", "Cantarell", sans-serif;
}}

window,
window.background {{
    background-color: {bg};
    background-image: none;
    color: {text};
    border-radius: 25px;
}}

/* GTK takes most widget text colors from the desktop theme, which may be a
   dark theme even when the user picks our light palette. Own the text color
   explicitly so all palettes stay readable. */
label,
button,
entry,
entry > text,
spinbutton,
spinbutton > text,
dropdown > button,
menubutton > button,
popover,
popover label,
tooltip,
tooltip label {{
    color: {text};
}}

/* ------------------------------------------------------------------ */
/* Window chrome                                                       */
/* ------------------------------------------------------------------ */

headerbar,
headerbar.app-header {{
    background-color: {bg};
    background-image: none;
    border: none;
    border-bottom: none;
    box-shadow: none;
    min-height: 46px;
    padding: 2px 8px;
}}

headerbar windowtitle {{
    padding: 0;
}}

/* Mac-style traffic lights, kept in a quiet strip above the page title. */
headerbar .window-button {{
    min-width: 14px;
    min-height: 14px;
    padding: 0;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    background-image: none;
}}

headerbar .window-button label {{
    color: transparent;
    font-size: 10px;
    font-weight: 800;
    margin: 0;
}}

headerbar .window-button:hover label {{
    color: rgba(0, 0, 0, 0.7);
}}

headerbar .window-button.close {{
    background-color: #ff5f57;
}}

headerbar .window-button.minimize {{
    background-color: #febc2e;
}}

headerbar .window-button.maximize {{
    background-color: #28c840;
}}

.brand-title {{
    font-size: 14px;
    font-weight: 700;
    color: {text};
}}

.brand-sub {{
    font-size: 11px;
    color: {muted};
    font-weight: 400;
}}

headerbar .master-toggle {{
    background-color: {bg2};
    background-image: none;
    border: 1px solid {border};
    border-radius: 999px;
    box-shadow: none;
    min-height: 26px;
    padding: 3px 11px;
    color: {muted};
}}

headerbar .master-toggle:hover {{
    border-color: {border_strong};
}}

headerbar .master-toggle:checked {{
    background-color: {accent};
    border-color: {accent};
    color: {on_accent};
}}

headerbar .master-toggle:checked image,
headerbar .master-toggle:checked label {{
    color: {on_accent};
}}

headerbar .master-toggle label {{
    font-size: 11px;
    font-weight: 700;
}}

headerbar .master-toggle image {{
    -gtk-icon-size: 14px;
}}

/* ------------------------------------------------------------------ */
/* Page structure                                                      */
/* ------------------------------------------------------------------ */

.page-title {{
    font-size: 34px;
    font-weight: 700;
    color: {text};
}}

.page-sub {{
    font-size: 13px;
    color: {muted};
    font-weight: 400;
}}

.section-label {{
    font-size: 14px;
    font-weight: 700;
    color: {accent};
    letter-spacing: 0.6px;
    margin-top: 10px;
    margin-bottom: 0;
}}

.section-stack {{
    margin-bottom: 4px;
}}

.row-card {{
    background-color: {card};
    background-image: none;
    border: 1px solid transparent;
    border-radius: 26px;
    padding: 14px 18px;
    box-shadow: none;
}}

.row-card:hover {{
    border-color: {border};
}}

.row-title {{
    font-size: 16px;
    font-weight: 700;
    color: {text};
}}

.row-sub {{
    font-size: 11px;
    font-weight: 400;
    color: {muted};
}}

.row-icon {{
    min-width: 42px;
    min-height: 42px;
    border-radius: 999px;
    background-color: {accent_soft};
    background-image: none;
    color: {accent};
}}

.row-icon image {{
    color: {accent};
    -gtk-icon-size: 20px;
}}

.tutorial-card {{
    background-color: {card_alt};
    border-color: {border};
}}

.step-badge {{
    min-width: 20px;
    min-height: 20px;
    border-radius: 999px;
    background-color: {accent_soft};
    color: {accent};
    font-size: 11px;
    font-weight: 700;
    padding: 0;
}}

.tutorial-text {{
    font-size: 11px;
    color: {text};
}}

.tutorial-card .hint {{
    margin-top: 2px;
}}

.chevron {{
    color: {muted};
    font-size: 18px;
    font-weight: 700;
}}

.value-pill {{
    background-color: {bg2};
    background-image: none;
    border-radius: 999px;
    padding: 2px 10px;
    font-size: 12px;
    font-weight: 700;
    color: {text};
}}

.hz-badge {{
    background-color: {accent_soft};
    background-image: none;
    border-radius: 999px;
    padding: 5px 12px;
    font-size: 12px;
    font-weight: 700;
    color: {accent};
}}

.slider-head {{
    padding: 2px 0 8px 0;
}}

.slider-title {{
    font-size: 15px;
    font-weight: 700;
    color: {text};
}}

.slider-row {{
    padding: 6px 0 8px 0;
}}

/* ------------------------------------------------------------------ */
/* Segmented controls & pill navigation                                */
/* ------------------------------------------------------------------ */

.segmented {{
    background-color: {bg2};
    background-image: none;
    border-radius: 999px;
    padding: 4px;
}}

.segment-button {{
    background-color: transparent;
    background-image: none;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    color: {muted};
    font-size: 13px;
    font-weight: 700;
    padding: 8px 12px;
    min-height: 24px;
}}

.segment-button:hover {{
    color: {text};
    background-color: transparent;
}}

.segment-button:checked,
.segment-button.active {{
    background-color: {accent};
    background-image: none;
    border: none;
    color: {on_accent};
}}

.segment-button:checked label,
.segment-button.active label {{
    color: {on_accent};
}}

.pill-nav {{
    background-color: {accent};
    background-image: none;
    border-radius: 999px;
    padding: 6px;
    box-shadow: none;
}}

.pill-nav button {{
    background-color: transparent;
    background-image: none;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    color: {on_accent};
    padding: 6px 16px;
    min-height: 28px;
}}

.pill-nav button:hover {{
    background-color: alpha({on_accent}, 0.18);
}}

.pill-nav button.active,
.pill-nav button:checked {{
    background-color: {on_accent};
    color: {accent};
}}

.pill-nav button.active label,
.pill-nav button:checked label,
.pill-nav button.active image,
.pill-nav button:checked image {{
    color: {accent};
}}

.pill-nav button image {{
    color: {on_accent};
    -gtk-icon-size: 18px;
}}

.pill-nav .pill-label {{
    font-size: 14px;
    font-weight: 700;
}}

.pill-nav .pill-icon {{
    padding: 6px 12px;
}}

/* ------------------------------------------------------------------ */
/* Buttons, entries, sliders                                           */
/* ------------------------------------------------------------------ */

button {{
    background-color: {card_alt};
    background-image: none;
    border: 1px solid {border_strong};
    border-radius: 999px;
    box-shadow: none;
    min-height: 24px;
    padding: 6px 14px;
    font-weight: 700;
}}

button:hover {{
    background-color: {bg2};
    border-color: {accent};
}}

button:active {{
    background-color: {accent_soft};
    border-color: {accent};
}}

button:disabled {{
    color: {muted};
    background-color: {card_alt};
    border-color: {border};
}}

button.flat,
button.image-button {{
    background-color: transparent;
    background-image: none;
    border-color: transparent;
    border-radius: 999px;
    box-shadow: none;
}}

button.suggested-action {{
    background-color: {accent};
    color: {on_accent};
    border-color: {accent};
}}

button.suggested-action label {{
    color: {on_accent};
}}

.ghost-button {{
    background-color: transparent;
    border-color: transparent;
    color: {accent};
}}

.ghost-button:hover {{
    background-color: {accent_soft};
    border-color: transparent;
}}

.toolbar-button {{
    padding: 5px 12px;
    min-height: 24px;
}}

switch {{
    background-color: {bg2};
    background-image: none;
    border: 1px solid transparent;
    border-radius: 999px;
    box-shadow: none;
    min-width: 48px;
    min-height: 28px;
}}

switch > slider {{
    background-color: {card};
    background-image: none;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    min-width: 22px;
    min-height: 22px;
    margin: 2px;
}}

switch:checked {{
    background-color: {accent};
    border-color: {accent};
}}

switch:checked > slider {{
    background-color: {on_accent};
}}

switch:disabled {{
    border-color: {border};
}}

scale {{
    background-color: transparent;
    background-image: none;
    box-shadow: none;
}}

scale > trough {{
    background-color: {bg2};
    background-image: none;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    min-height: 8px;
    margin: 0;
}}

scale > trough > highlight {{
    background-color: {accent};
    background-image: none;
    border: none;
    border-radius: 999px;
    box-shadow: none;
    min-height: 8px;
    margin: 0;
}}

scale > trough > slider {{
    background-color: {accent};
    background-image: none;
    border: 2px solid {card};
    border-radius: 999px;
    box-shadow: none;
    min-width: 18px;
    min-height: 18px;
    margin: 0;
}}

entry,
spinbutton {{
    background-color: {bg2};
    background-image: none;
    border: 1px solid transparent;
    border-radius: 16px;
    box-shadow: none;
    padding: 5px 10px;
}}

entry:focus-within,
spinbutton:focus-within {{
    border-color: {accent};
}}

.mono {{
    font-family: "JetBrains Mono", "Fira Code", monospace;
    font-weight: 400;
}}

/* ------------------------------------------------------------------ */
/* Cards, previews, gallery                                            */
/* ------------------------------------------------------------------ */

.card {{
    background-color: {card};
    background-image: none;
    border: 1px solid transparent;
    border-radius: 26px;
    padding: 16px;
    box-shadow: none;
}}

.card-title {{
    font-size: 12px;
    font-weight: 700;
    color: {muted};
    letter-spacing: 1px;
}}

.hint {{
    font-size: 11px;
    font-weight: 400;
    color: {muted};
}}

.status-pill {{
    font-size: 11px;
    font-weight: 700;
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px solid {border_strong};
    color: {text};
    background-color: {card_alt};
}}

.status-pill.on {{
    color: {on_accent};
    background-color: {accent};
    border-color: {accent};
}}

.preview-stage {{
    background-color: {bg2};
    background-image: none;
    border: none;
    border-radius: 22px;
    box-shadow: none;
}}

.preview-caption {{
    font-size: 11px;
    color: {muted};
    font-weight: 400;
}}

.tile {{
    min-width: 54px;
    min-height: 54px;
    padding: 7px;
    background-color: {card_alt};
    background-image: none;
    border: 1px solid {border};
    border-radius: 20px;
    box-shadow: none;
}}

.tile:hover {{
    background-color: {bg2};
    border-color: {border_strong};
}}

.tile.selected {{
    background-color: {accent_soft};
    border: 2px solid {accent};
    padding: 6px;
}}

.display-card {{
    padding: 10px 14px;
    border-radius: 20px;
    background-color: {card_alt};
    background-image: none;
    border: 1px solid {border};
    box-shadow: none;
}}

.display-card:hover {{
    border-color: {border_strong};
}}

.display-card.selected {{
    background-color: {accent_soft};
    border: 2px solid {accent};
    padding: 9px 13px;
}}

.display-name {{
    font-weight: 700;
    font-size: 13px;
}}

.display-res {{
    font-size: 11px;
    font-weight: 400;
    color: {muted};
}}

.badge {{
    font-size: 10px;
    font-weight: 700;
    padding: 1px 8px;
    border-radius: 999px;
    background-color: {accent_soft};
    color: {accent};
}}

.footer {{
    color: {muted};
    font-size: 11px;
    font-weight: 400;
    padding: 4px 6px 96px 6px;
}}

.footer link {{
    color: {accent};
}}

.notice {{
    background-color: {card};
    background-image: none;
    border: 1px solid {border};
    border-radius: 20px;
    box-shadow: none;
    padding: 10px 14px;
}}

.notice button {{
    min-height: 22px;
    min-width: 22px;
    padding: 2px;
}}

.danger {{
    color: {danger};
    background-color: transparent;
    border: 1px solid {border};
}}

.danger label {{
    color: {danger};
}}

.danger:hover {{
    background-color: alpha({danger}, 0.12);
    border-color: {danger};
}}

.green {{
    color: {green};
}}

/* ------------------------------------------------------------------ */
/* About / designer / misc                                             */
/* ------------------------------------------------------------------ */

.about-title {{
    font-size: 22px;
    font-weight: 700;
    color: {text};
}}

.about-text {{
    font-size: 12px;
    font-weight: 400;
    color: {text};
}}

.about-emphasis {{
    font-size: 12px;
    font-weight: 700;
    color: {text};
}}

.license-text {{
    font-family: "JetBrains Mono", "Fira Code", monospace;
    font-size: 10px;
    font-weight: 400;
    color: {muted};
}}

.entry-invalid {{
    border: 2px solid {danger};
    box-shadow: none;
}}

.designer-grid {{
    border-spacing: 8px;
}}

popover > contents,
popover.menu > contents {{
    background-color: {card};
    background-image: none;
    border: 1px solid {border};
    border-radius: 22px;
    box-shadow: none;
}}

scrollbar {{
    background-color: transparent;
    background-image: none;
}}

scrollbar slider {{
    background-color: {border_strong};
    background-image: none;
    border-radius: 999px;
    min-width: 6px;
    min-height: 6px;
}}

checkbutton > check:checked,
checkbutton > check:indeterminate,
radiobutton > radio:checked {{
    background-color: {accent};
    color: {on_accent};
}}

progressbar > trough > progress {{
    background-color: {accent};
}}
"#,
        bg = p.bg,
        bg2 = p.bg2,
        card = p.card,
        card_alt = p.card_alt,
        border = p.border,
        border_strong = p.border_strong,
        text = p.text,
        muted = p.muted,
        accent = p.accent,
        on_accent = p.on_accent,
        accent_soft = p.accent_soft,
        danger = p.danger,
        green = p.green,
    )
}

//! Interface: how large it is, its bars and the tool menu.

use super::{Page, PageOf, SectionOf};
use crate::interface_size;
use crate::settings::held::Held;
use crate::text;
use crate::tool_menu::ToolMenuStyle;
use crate::viewport::{LayoutSwitch, TabPlacement};
use config::{Setting, Unit};

/// How large everything but the shapes is drawn, in per cent (decision
/// 0362).
pub(crate) const SIZE: Setting<u32> = Setting::new(
    "interface.size",
    interface_size::NAME,
    interface_size::STANDARD,
)
.within(
    *interface_size::RANGE.start() as f64,
    *interface_size::RANGE.end() as f64,
)
.says(text!(
    "Text, buttons and panels, not your shapes. Also with Ctrl + Plus and Ctrl + Minus"
))
.tip(text!(
    "How large everything but the shapes is, from 50% to 300%. Ctrl + Plus and Ctrl + Minus \
     change it from anywhere, and Ctrl + 0 goes back to 100%."
))
.words(text!(
    "scale zoom dpi bigger larger smaller font text high resolution 4k easier to see accessibility"
))
.unit(Unit::Sign(text!("%")))
.slider(75.0, 200.0, 5.0)
.when_let_go();
/// How the layouts are switched on the menu bar (decision 0265).
pub(crate) const LAYOUT_SWITCH: Setting<LayoutSwitch> = Setting::new(
    "interface.layout_switch",
    text!("Layout buttons"),
    LayoutSwitch::Buttons,
)
.tip(text!(
    "How the layouts (Standard, UV Edit, Sculpt, Paint, Material) are shown on the right of the \
     menu bar."
))
.words(text!("workspace tabs icons pictures"));
/// Where the scene tabs sit (decision 0266).
pub(crate) const TAB_PLACEMENT: Setting<TabPlacement> = Setting::new(
    "interface.tab_placement",
    text!("Project tabs"),
    TabPlacement::InMenuBar,
)
.tip(text!(
    "Each project open in the window has a tab: click one to switch, drag it to reorder, \
     middle-click or × to close it, + for a new one."
))
.words(text!("scene documents files"));
/// Whether the paint tools sit in the left bar (decision 0213).
pub(crate) const PAINT_TOOLS_LEFT: Setting<bool> = Setting::new(
    "interface.paint_tools_left",
    text!("Paint tools in the left bar"),
    false,
)
.says(text!("Otherwise they float along the bottom of the view"))
.tip(text!(
    "In Paint mode the paint tools (brush, eraser, projection, polygon fill, smudge, clone) and \
     in Sculpt mode the sculpt tools."
))
.words(text!("toolbar floating brush"));
/// How the tool menu looks (decision 0037).
pub(crate) const TOOL_MENU_LOOK: Setting<ToolMenuStyle> = Setting::new(
    "interface.tool_menu_look",
    text!("Tool menu's look"),
    ToolMenuStyle::ContinuousRing,
)
.tip(text!(
    "Press E for the tools of what you're working on. Every look holds the same tools in the \
     same places."
))
.words(text!("radial pie marking menu ring list"));
/// Whether each tool's key is shown outside the ring.
pub(crate) const TOOL_MENU_KEYS: Setting<bool> = Setting::new(
    "interface.tool_menu_keys",
    text!("Show keys around the ring"),
    true,
)
.tip(text!(
    "On: each tool's key sits just outside its button. Off: the key shows in the middle, with \
     the name of the tool you point at."
))
.words(text!("radial pie shortcuts tool menu"))
.rare();
/// Whether a tap keeps the tool menu open.
pub(crate) const TAP_OPENS_TOOL_MENU: Setting<bool> = Setting::new(
    "interface.tap_opens_tool_menu",
    text!("Tap E to open"),
    true,
)
.says(text!("Off: it shows only while you hold E"))
.tip(text!(
    "On: a tap opens the menu and keeps it open; tap E again to step through it, and Enter or \
     Space to use a tool. Easier if holding a key is hard. Off: let go over a tool to use it."
))
.words(text!("radial pie tool menu hold accessibility easier"));
/// Whether a right-click opens the quad menu (decision 0094).
pub(crate) const QUAD_MENU: Setting<bool> = Setting::new(
    "interface.quad_menu",
    text!("Right-click opens the quad menu"),
    true,
)
.tip(text!(
    "A right-click in the viewport opens four short lists around the mouse. A right drag that \
     turns the view never opens it. Off, a right-click does nothing."
))
.words(text!("context menu mouse button"));
/// The page the Settings window was on.
pub(crate) const SETTINGS_PAGE: Setting<Page> = Setting::new(
    "window.settings.page",
    text!("The Settings window"),
    Page::General,
);
/// Where the Settings window was left: from the left, from the top, how
/// wide and how tall, in points.
pub(crate) const SETTINGS_PLACE: Setting<Option<[f32; 4]>> =
    Setting::new("window.settings.place", text!("The Settings window"), None);
/// The sections of the Settings window whose rare settings are shown.
pub(crate) const SETTINGS_OPENED: Setting<std::collections::BTreeSet<String>> = Setting::new(
    "window.settings.opened",
    text!("The Settings window"),
    std::collections::BTreeSet::new(),
);

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Interface,
    name: text!("Interface"),
    sections: &[
        SectionOf::new(text!("Size"), &[own!(SIZE)]),
        SectionOf::new(
            text!("Bars and panels"),
            &[
                at!(LAYOUT_SWITCH, view.layout_switch),
                at!(TAB_PLACEMENT, view.tab_placement),
                at!(PAINT_TOOLS_LEFT, view.paint_tools_left),
            ],
        ),
        SectionOf::new(text!("Menus"), &[at!(QUAD_MENU, tool_menu.quad_menu)]),
        SectionOf::new(
            text!("Tool menu"),
            &[
                at!(TOOL_MENU_LOOK, tool_menu.style),
                at!(TAP_OPENS_TOOL_MENU, tool_menu.tap_to_open),
                at!(TOOL_MENU_KEYS, tool_menu.show_keys),
            ],
        ),
    ],
};

/// How the Settings window was left.
pub(super) const REMEMBERED: &[&dyn Held] = &[
    quiet!(SETTINGS_PAGE),
    quiet!(SETTINGS_PLACE),
    quiet!(SETTINGS_OPENED),
];

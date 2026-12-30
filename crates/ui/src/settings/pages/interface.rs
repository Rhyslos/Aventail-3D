//! Interface: how large it is, its bars and the tool menu.

use crate::interface_size;
use crate::settings::held::Held;
use crate::text;
use config::Setting;
use crate::tool_menu::ToolMenuStyle;
use crate::viewport::{LayoutSwitch, TabPlacement};

/// How large everything but the shapes is drawn, in per cent (decision
/// 0362).
pub(crate) const SIZE: Setting<u32> =
    Setting::new("interface.size", interface_size::NAME, interface_size::STANDARD).within(
        *interface_size::RANGE.start() as f64,
        *interface_size::RANGE.end() as f64,
    );
/// How the layouts are switched on the menu bar (decision 0265).
pub(crate) const LAYOUT_SWITCH: Setting<LayoutSwitch> = Setting::new(
    "interface.layout_switch",
    text!("Layout buttons"),
    LayoutSwitch::Buttons,
);
/// Where the scene tabs sit (decision 0266).
pub(crate) const TAB_PLACEMENT: Setting<TabPlacement> = Setting::new(
    "interface.tab_placement",
    text!("Project tabs"),
    TabPlacement::InMenuBar,
);
/// Whether the paint tools sit in the left bar (decision 0213).
pub(crate) const PAINT_TOOLS_LEFT: Setting<bool> = Setting::new(
    "interface.paint_tools_left",
    text!("Paint tools in the left bar"),
    false,
);
/// How the tool menu looks (decision 0037).
pub(crate) const TOOL_MENU_LOOK: Setting<ToolMenuStyle> = Setting::new(
    "interface.tool_menu_look",
    text!("Tool menu's look"),
    ToolMenuStyle::ContinuousRing,
);
/// Whether each tool's key is shown outside the ring.
pub(crate) const TOOL_MENU_KEYS: Setting<bool> = Setting::new(
    "interface.tool_menu_keys",
    text!("Show keys around the ring"),
    true,
);
/// Whether a tap keeps the tool menu open.
pub(crate) const TAP_OPENS_TOOL_MENU: Setting<bool> = Setting::new(
    "interface.tap_opens_tool_menu",
    text!("Tap E to open"),
    true,
);
/// Whether a right-click opens the quad menu (decision 0094).
pub(crate) const QUAD_MENU: Setting<bool> = Setting::new(
    "interface.quad_menu",
    text!("Right-click opens the quad menu"),
    true,
);

pub(super) const HELD: &[&dyn Held] = &[
    own!(SIZE),
    at!(LAYOUT_SWITCH, view.layout_switch),
    at!(TAB_PLACEMENT, view.tab_placement),
    at!(PAINT_TOOLS_LEFT, view.paint_tools_left),
    at!(TOOL_MENU_LOOK, tool_menu.style),
    at!(TOOL_MENU_KEYS, tool_menu.show_keys),
    at!(TAP_OPENS_TOOL_MENU, tool_menu.tap_to_open),
    at!(QUAD_MENU, tool_menu.quad_menu),
    remembered!(
        "keys.drawn_keyboard",
        text!("Keyboard in the Keys window"),
        view.keyboard
    ),
];

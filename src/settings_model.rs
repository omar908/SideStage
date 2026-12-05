//! Typed settings contract shared by native Settings and existing sidebar actions.
use crate::{
    custom_groups::Order,
    panel_background::Background,
    panel_geometry::{Options, Side, Target},
    preview::Backend,
    preview_size,
    sidebar_layout::Mode,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
pub enum Key {
    Layout,
    Side,
    AutoHide,
    Target,
    Peek,
    HoverSize,
    FlyoutSize,
    Background,
    Order,
    Backend,
    Monitor,
    Startup,
    Updates,
    StartWithWindows,
}
pub const KEYS: [Key; 14] = [
    Key::Layout,
    Key::Side,
    Key::AutoHide,
    Key::Target,
    Key::Peek,
    Key::HoverSize,
    Key::FlyoutSize,
    Key::Background,
    Key::Order,
    Key::Backend,
    Key::Monitor,
    Key::Startup,
    Key::Updates,
    Key::StartWithWindows,
];
pub const CATEGORIES: [&str; 5] = ["Sidebar", "Previews", "Appearance", "Groups", "Advanced"];
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub layout: Mode,
    pub panel: Options,
    pub auto_hide: bool,
    pub startup: bool,
    pub start_with_windows: bool,
    pub updates: bool,
    pub peek: bool,
    pub sizes: preview_size::Settings,
    pub background: Option<Background>,
    pub order: Order,
    pub backend: Backend,
    pub monitor: String,
}
impl Default for Values {
    fn default() -> Self {
        Self {
            layout: Mode::Previews,
            panel: Default::default(),
            auto_hide: false,
            startup: true,
            start_with_windows: false,
            updates: true,
            peek: true,
            sizes: Default::default(),
            background: None,
            order: Default::default(),
            backend: Backend::Dwm,
            monitor: String::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Layout(Mode),
    Side(Side),
    AutoHide(bool),
    Target(Target),
    Peek(bool),
    HoverSize(u16),
    FlyoutSize(u16),
    Background(Option<Background>),
    Order(Order),
    Backend(Backend),
    Monitor(String),
    Startup(bool),
    Updates(bool),
    StartWithWindows(bool),
}
impl Change {
    pub fn key(&self) -> Key {
        match self {
            Self::Layout(_) => Key::Layout,
            Self::Side(_) => Key::Side,
            Self::AutoHide(_) => Key::AutoHide,
            Self::Target(_) => Key::Target,
            Self::Peek(_) => Key::Peek,
            Self::HoverSize(_) => Key::HoverSize,
            Self::FlyoutSize(_) => Key::FlyoutSize,
            Self::Background(_) => Key::Background,
            Self::Order(_) => Key::Order,
            Self::Backend(_) => Key::Backend,
            Self::Monitor(_) => Key::Monitor,
            Self::Startup(_) => Key::Startup,
            Self::Updates(_) => Key::Updates,
            Self::StartWithWindows(_) => Key::StartWithWindows,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Target(Target::Custom(v)) => Target::parse(&v.to_string()).map(|_| ()),
            Self::HoverSize(p) | Self::FlyoutSize(p) => preview_size::validate_percent(*p),
            Self::Background(Some(b)) => b.validate(),
            _ => Ok(()),
        }
    }
    /// Pure projection for synchronization and regression tests; native application lives in ui/settings_ui.
    pub fn project(&self, v: &mut Values) -> Result<(), String> {
        self.validate()?;
        match self {
            Self::Layout(x) => {
                v.layout = *x;
            }
            Self::Side(x) => v.panel.side = *x,
            Self::AutoHide(x) => v.auto_hide = *x,
            Self::Target(x) => v.panel.target = *x,
            Self::Peek(x) => v.peek = *x,
            Self::HoverSize(x) => v.sizes.hover_percent = *x,
            Self::FlyoutSize(x) => v.sizes.flyout_percent = *x,
            Self::Background(x) => v.background = *x,
            Self::Order(x) => v.order = *x,
            Self::Backend(x) => v.backend = *x,
            Self::Monitor(x) => v.monitor = x.clone(),
            Self::Startup(x) => v.startup = *x,
            Self::Updates(x) => v.updates = *x,
            Self::StartWithWindows(x) => v.start_with_windows = *x,
        };
        Ok(())
    }
}
impl Key {
    pub fn category(self) -> usize {
        match self {
            Self::Layout
            | Self::Side
            | Self::AutoHide
            | Self::Target
            | Self::Startup
            | Self::StartWithWindows => 0,
            Self::Peek | Self::HoverSize | Self::FlyoutSize => 1,
            Self::Background => 2,
            Self::Order => 3,
            Self::Backend | Self::Monitor | Self::Updates => 4,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Layout => "Sidebar layout",
            Self::Side => "Docking side",
            Self::AutoHide => "Auto-hide",
            Self::Target => "Reveal target",
            Self::Peek => "Hover peek",
            Self::HoverSize => "Hover preview size (%)",
            Self::FlyoutSize => "Window overview size (%)",
            Self::Background => "Panel background",
            Self::Order => "Group ordering",
            Self::Backend => "Preview backend",
            Self::Monitor => "Sidebar monitor",
            Self::Startup => "Collect open windows on launch",
            Self::Updates => "Check for updates automatically",
            Self::StartWithWindows => "Start with Windows",
        }
    }
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::Layout => &["Preview tiles", "Icon rail"],
            Self::Side => &["Left", "Right"],
            Self::Order => &["Manual", "Recently used"],
            Self::Backend => &["DWM (recommended)", "WGC (experimental)"],
            _ => &[],
        }
    }
    pub fn toggle(self) -> bool {
        matches!(
            self,
            Self::AutoHide | Self::Peek | Self::Startup | Self::Updates | Self::StartWithWindows
        )
    }
    pub fn numeric(self) -> bool {
        matches!(self, Self::Target | Self::HoverSize | Self::FlyoutSize)
    }
    pub fn text(self, v: &Values) -> String {
        match self {
            Self::Layout => self.choices()[usize::from(v.layout == Mode::Icons)].into(),
            Self::Side => self.choices()[usize::from(v.panel.side == Side::Right)].into(),
            Self::AutoHide => v.auto_hide.to_string(),
            Self::Target => {
                if v.panel.target == Target::VisiblePixel {
                    "1px".into()
                } else {
                    v.panel.target.logical().to_string()
                }
            }
            Self::Peek => v.peek.to_string(),
            Self::HoverSize => v.sizes.hover_percent.to_string(),
            Self::FlyoutSize => v.sizes.flyout_percent.to_string(),
            Self::Background => v
                .background
                .map(|b| format!("{} · {}% opacity", b.hex(), b.opacity))
                .unwrap_or("Default soft look".into()),
            Self::Order => self.choices()[usize::from(v.order == Order::RecentlyUsed)].into(),
            Self::Backend => self.choices()[usize::from(v.backend == Backend::Wgc)].into(),
            Self::Monitor => v.monitor.clone(),
            Self::Startup => v.startup.to_string(),
            Self::StartWithWindows => v.start_with_windows.to_string(),
            Self::Updates => v.updates.to_string(),
        }
    }
    pub fn parse(self, text: &str) -> Result<Change, String> {
        let t = text.trim();
        let error = || format!("Choose a valid {}", self.title());
        Ok(match self {
            Self::Layout => Change::Layout(match t {
                "Preview tiles" => Mode::Previews,
                "Icon rail" => Mode::Icons,
                _ => return Err(error()),
            }),
            Self::Side => Change::Side(match t {
                "Left" => Side::Left,
                "Right" => Side::Right,
                _ => return Err(error()),
            }),
            Self::AutoHide => Change::AutoHide(t.parse().map_err(|_| error())?),
            Self::Peek => Change::Peek(t.parse().map_err(|_| error())?),
            Self::Target => Change::Target(match t {
                "1px" => Target::VisiblePixel,
                "1.5" => Target::Narrow,
                "3" => Target::Standard,
                "6" => Target::Wide,
                _ => Target::parse(t)?,
            }),
            Self::HoverSize => Change::HoverSize(preview_size::parse(t)?),
            Self::FlyoutSize => Change::FlyoutSize(preview_size::parse(t)?),
            Self::Order => Change::Order(match t {
                "Manual" => Order::Manual,
                "Recently used" => Order::RecentlyUsed,
                _ => return Err(error()),
            }),
            Self::Backend => Change::Backend(match t {
                "DWM (recommended)" => Backend::Dwm,
                "WGC (experimental)" => Backend::Wgc,
                _ => return Err(error()),
            }),
            Self::Monitor => Change::Monitor(t.into()),
            Self::Startup => Change::Startup(t.parse().map_err(|_| error())?),
            Self::Updates => Change::Updates(t.parse().map_err(|_| error())?),
            Self::StartWithWindows => Change::StartWithWindows(t.parse().map_err(|_| error())?),
            Self::Background => return Err("Use the color editor".into()),
        })
    }
    pub fn default_change(self, first_monitor: &str) -> Change {
        let defaults = Values {
            monitor: first_monitor.into(),
            ..Default::default()
        };
        if self == Self::Background {
            Change::Background(None)
        } else {
            self.parse(&self.text(&defaults))
                .expect("valid setting defaults")
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Self::Updates => "Check GitHub at startup and every six hours. Downloads and installation require confirmation.",
            Self::Startup=>"Collect open windows when SideStage launches, then show the desktop. This does not start the app when you sign in.",
            Self::StartWithWindows=>"Start at Windows sign-in. Off by default. You can also enable or disable SideStage in Task Manager → Startup apps.",
            Self::Target => "0.5–32 logical pixels, or 1px for one physical pixel.",
            Self::HoverSize | Self::FlyoutSize => {
                "50–200%. Windows scaling applies; available screen space limits size."
            }
            Self::Layout => "Switching layout preserves your auto-hide preference.",
            Self::Background => "Edit color, opacity, and saved swatches in the color picker.",
            Self::Order => {
                "Manual keeps your chosen order. Recently used moves active groups first."
            }
            Self::Backend => "WGC remains experimental. Changing backend does not move windows.",
            _ => "Changes apply immediately and save automatically.",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Feedback {
    Saved,
    Error(String),
    SaveError(String),
}
#[derive(Clone, Debug)]
pub struct Failure {
    pub message: String,
    pub persistence: bool,
}
impl Failure {
    pub fn apply(message: String) -> Self {
        Self {
            message,
            persistence: false,
        }
    }
    pub fn save(message: String) -> Self {
        Self {
            message,
            persistence: true,
        }
    }
}
#[derive(Default)]
pub struct Pending {
    items: Vec<Change>,
}
impl Pending {
    pub fn push(&mut self, c: Change) {
        self.items.retain(|p| p.key() != c.key());
        self.items.push(c);
    }
    pub fn take(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.items)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_startup_and_window_collection_are_independent() {
        let mut v = Values::default();
        assert!(v.startup);
        assert!(!v.start_with_windows);
        Change::StartWithWindows(true).project(&mut v).unwrap();
        Change::Startup(false).project(&mut v).unwrap();
        assert!(v.start_with_windows);
        assert!(!v.startup);
        Key::StartWithWindows
            .default_change("")
            .project(&mut v)
            .unwrap();
        assert!(!v.start_with_windows);
        assert!(!v.startup);
    }
    #[test]
    fn both_layout_directions_preserve_auto_hide() {
        for enabled in [false, true] {
            let mut v = Values {
                auto_hide: enabled,
                ..Default::default()
            };
            Change::Layout(Mode::Icons).project(&mut v).unwrap();
            assert_eq!(v.auto_hide, enabled);
            Change::Layout(Mode::Previews).project(&mut v).unwrap();
            assert_eq!(v.auto_hide, enabled);
        }
    }
    #[test]
    fn every_setting_has_an_independent_valid_reset() {
        let original = Values {
            sizes: preview_size::Settings {
                hover_percent: 150,
                flyout_percent: 75,
            },
            auto_hide: true,
            ..Default::default()
        };
        for key in KEYS {
            let change = key.default_change("DISPLAY1");
            assert_eq!(change.key(), key);
            change.validate().unwrap();
            let mut v = original.clone();
            change.project(&mut v).unwrap();
            assert_eq!(
                key.text(&v),
                key.text(&Values {
                    monitor: "DISPLAY1".into(),
                    ..Default::default()
                })
            );
            if key != Key::HoverSize {
                assert_eq!(v.sizes.hover_percent, 150);
            }
            if key != Key::FlyoutSize {
                assert_eq!(v.sizes.flyout_percent, 75);
            }
        }
    }
    #[test]
    fn invalid_changes_leave_values_untouched() {
        for c in [
            Change::HoverSize(201),
            Change::FlyoutSize(0),
            Change::Target(Target::Custom(f64::NAN)),
        ] {
            let mut v = Values::default();
            assert!(c.project(&mut v).is_err());
            assert_eq!(v, Values::default());
        }
        assert!(Key::HoverSize.parse("banana").is_err());
        assert!(Key::Target.parse("0").is_err());
    }
    #[test]
    fn pending_saves_coalesce_by_setting_and_retries_are_absolute() {
        let mut q = Pending::default();
        q.push(Change::AutoHide(true));
        q.push(Change::HoverSize(125));
        q.push(Change::AutoHide(false));
        assert_eq!(
            q.take(),
            vec![Change::HoverSize(125), Change::AutoHide(false)]
        );
        let mut v = Values::default();
        let retry = Change::AutoHide(true);
        retry.project(&mut v).unwrap();
        retry.project(&mut v).unwrap();
        assert!(v.auto_hide);
    }
}

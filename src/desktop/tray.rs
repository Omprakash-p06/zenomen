//! Native freedesktop StatusNotifierItem (SNI) system tray implementation over `zbus`.
//!
//! Exposes `org.kde.StatusNotifierItem` and `com.canonical.dbusmenu` directly on
//! the user session bus, eliminating heavy toolkit dependencies (GTK, Qt, Tao)
//! and maintaining the GPUI resource budget in `docs/RESOURCE-BUDGET.md` (SYS-01, SYS-10, PERF-01).

use std::collections::HashMap;
use std::sync::mpsc::SyncSender;
use zbus::blocking::Connection;
use zbus::zvariant::{ObjectPath, Value};

use crate::desktop::single_instance::DesktopAction;

pub const SNI_OBJECT_PATH: &str = "/StatusNotifierItem";
pub const MENU_OBJECT_PATH: &str = "/MenuBar";

/// StatusNotifierItem implementation.
pub struct StatusNotifierItem {
    action_sender: SyncSender<DesktopAction>,
}

impl StatusNotifierItem {
    pub fn new(action_sender: SyncSender<DesktopAction>) -> Self {
        Self { action_sender }
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl StatusNotifierItem {
    #[zbus(property)]
    pub fn category(&self) -> String {
        "ApplicationStatus".to_string()
    }

    #[zbus(property)]
    pub fn id(&self) -> String {
        "zenomen".to_string()
    }

    #[zbus(property)]
    pub fn title(&self) -> String {
        "ZenOmen".to_string()
    }

    #[zbus(property)]
    pub fn status(&self) -> String {
        "Active".to_string()
    }

    #[zbus(property)]
    pub fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    pub fn icon_name(&self) -> String {
        "zenomen".to_string()
    }

    #[zbus(property)]
    pub fn overlay_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    pub fn attention_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    pub fn attention_movie_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    pub fn menu(&self) -> ObjectPath<'_> {
        ObjectPath::from_str_unchecked(MENU_OBJECT_PATH)
    }

    #[zbus(property)]
    pub fn item_is_menu(&self) -> bool {
        false
    }

    /// User left-clicked or activated the tray item.
    pub fn activate(&self, _x: i32, _y: i32) -> zbus::fdo::Result<()> {
        if let Err(err) = self.action_sender.send(DesktopAction::PresentWindow) {
            tracing::debug!(error = %err, "tray action listener closed on Activate");
        }
        Ok(())
    }

    /// User secondary-activated (middle clicked).
    pub fn secondary_activate(&self, _x: i32, _y: i32) -> zbus::fdo::Result<()> {
        if let Err(err) = self.action_sender.send(DesktopAction::PresentWindow) {
            tracing::debug!(error = %err, "tray action listener closed on SecondaryActivate");
        }
        Ok(())
    }

    /// User right-clicked (context menu request).
    pub fn context_menu(&self, _x: i32, _y: i32) -> zbus::fdo::Result<()> {
        if let Err(err) = self.action_sender.send(DesktopAction::PresentWindow) {
            tracing::debug!(error = %err, "tray action listener closed on ContextMenu");
        }
        Ok(())
    }

    pub fn scroll(&self, _delta: i32, _orientation: String) -> zbus::fdo::Result<()> {
        Ok(())
    }
}

/// Lightweight DBusMenu service providing tray popup actions.
pub struct TrayDbusMenu {
    action_sender: SyncSender<DesktopAction>,
}

impl TrayDbusMenu {
    pub fn new(action_sender: SyncSender<DesktopAction>) -> Self {
        Self { action_sender }
    }
}

pub type DbusMenuItem<'a> = (i32, HashMap<String, Value<'a>>, Vec<Value<'a>>);
pub type DbusMenuLayout<'a> = (u32, DbusMenuItem<'a>);

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl TrayDbusMenu {
    #[zbus(property)]
    pub fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    pub fn status(&self) -> String {
        "normal".to_string()
    }

    /// Return a menu subtree, honoring the host's property and depth filters.
    pub fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> zbus::fdo::Result<DbusMenuLayout<'_>> {
        let properties = menu_properties(parent_id, &property_names)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("Unknown menu item".into()))?;
        let children = if parent_id == 0 && recursion_depth != 0 {
            [1, 2]
                .into_iter()
                .filter_map(|id| {
                    let properties = menu_properties(id, &property_names)?;
                    Some(Value::from((id, properties, Vec::<Value<'_>>::new())))
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok((1, (parent_id, properties, children)))
    }

    /// DBusMenu hosts can fetch item properties in a separate request.
    pub fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, Value<'_>>)> {
        let ids = if ids.is_empty() { vec![0, 1, 2] } else { ids };
        ids.into_iter()
            .filter_map(|id| Some((id, menu_properties(id, &property_names)?)))
            .collect()
    }

    pub fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<Value<'_>> {
        menu_properties(id, &[])
            .and_then(|mut properties| properties.remove(&name))
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("Unknown menu property".into()))
    }

    pub fn event_group(&self, events: Vec<(i32, String, Value<'_>, u32)>) -> Vec<i32> {
        events
            .into_iter()
            .filter_map(|(id, event, data, time)| {
                self.event(id, event, data, time).err().map(|_| id)
            })
            .collect()
    }

    /// Trigger menu event on item click.
    pub fn event(
        &self,
        id: i32,
        event_id: String,
        _data: Value<'_>,
        _timestamp: u32,
    ) -> zbus::fdo::Result<()> {
        if event_id == "clicked" {
            match id {
                1 => {
                    if let Err(err) = self.action_sender.send(DesktopAction::PresentWindow) {
                        tracing::debug!(error = %err, "tray action listener closed on Open ZenOmen");
                    }
                }
                2 => {
                    if let Err(err) = self.action_sender.send(DesktopAction::Quit) {
                        tracing::debug!(error = %err, "tray action listener closed on Quit ZenOmen");
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Pre-display hook queried by Ayatana/KDE/XFCE panel applets before opening menu.
    pub fn about_to_show(&self, _id: i32) -> zbus::fdo::Result<bool> {
        Ok(false)
    }
}

fn menu_properties(id: i32, requested: &[String]) -> Option<HashMap<String, Value<'static>>> {
    let properties = match id {
        0 => [("children-display", Value::from("submenu"))]
            .into_iter()
            .collect(),
        1 | 2 => [
            (
                "label",
                Value::from(if id == 1 {
                    "Open ZenOmen"
                } else {
                    "Quit ZenOmen"
                }),
            ),
            ("visible", Value::from(true)),
            ("enabled", Value::from(true)),
        ]
        .into_iter()
        .collect::<Vec<_>>(),
        _ => return None,
    };
    Some(
        properties
            .into_iter()
            .filter_map(|(key, value)| {
                (requested.is_empty() || requested.iter().any(|name| name == key))
                    .then(|| (key.to_string(), value))
            })
            .collect(),
    )
}

/// Register the StatusNotifierItem and DBusMenu on the session bus.
pub fn register_tray(
    conn: &Connection,
    action_sender: SyncSender<DesktopAction>,
) -> Result<bool, String> {
    let sni = StatusNotifierItem::new(action_sender.clone());
    let menu = TrayDbusMenu::new(action_sender);

    conn.object_server()
        .at(SNI_OBJECT_PATH, sni)
        .map_err(|e| format!("Failed to register SNI object: {e}"))?;

    conn.object_server()
        .at(MENU_OBJECT_PATH, menu)
        .map_err(|e| format!("Failed to register DBusMenu object: {e}"))?;

    // Attempt registration with StatusNotifierWatcher (if desktop environment supports it)
    match conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(SNI_OBJECT_PATH,),
    ) {
        Ok(_) => {
            let watcher = zbus::blocking::Proxy::new(
                conn,
                "org.kde.StatusNotifierWatcher",
                "/StatusNotifierWatcher",
                "org.kde.StatusNotifierWatcher",
            )
            .map_err(|error| error.to_string())?;
            watcher
                .get_property("IsStatusNotifierHostRegistered")
                .map_err(|error| error.to_string())
        }
        Err(e) => {
            // Stock GNOME without AppIndicator extension does not run a StatusNotifierWatcher.
            // Per SYS-10, the app continues without errors; D-Bus single instance provides fallback.
            tracing::info!(reason = %e, "StatusNotifierWatcher not present; tray icon optional");
            Ok(false)
        }
    }
}

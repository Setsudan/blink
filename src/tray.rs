//! System tray icon, tooltip, and menu actions.

use std::time::Duration;

use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu},
};

/// Menu actions polled from the tray on the UI thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    /// Start a break immediately.
    BreakNow,
    /// Restart the full work interval and reset snoozes.
    SkipNextBreak,
    /// Push the next break out by five minutes.
    PostponeFiveMinutes,
    /// Pause or resume the work timer.
    TogglePause,
    /// Pause until `Duration` elapses, then auto-resume.
    PauseFor(Duration),
    /// Toggle chime playback and persist the choice.
    ToggleSound,
    /// Open the platform settings dialog.
    OpenSettings,
    /// Quit the process.
    Quit,
}

/// Tray icon plus menu state. Construction fails when the host has no tray.
pub struct AppTray {
    tray: TrayIcon,
    break_now_id: MenuId,
    skip_id: MenuId,
    postpone_id: MenuId,
    pause_id: MenuId,
    pause_for_ids: Vec<(MenuId, Duration)>,
    sound_id: MenuId,
    settings_id: MenuId,
    quit_id: MenuId,
    pause_item: MenuItem,
    sound_item: CheckMenuItem,
    paused: bool,
    last_tooltip: String,
}

impl AppTray {
    /// Create the tray icon and menu. `sound_enabled` sets the Sound checkbox.
    pub fn new(sound_enabled: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let icon = load_tray_icon()?;
        let menu = Menu::new();
        let break_now = MenuItem::new("Break now", true, None);
        let skip = MenuItem::new("Skip next break", true, None);
        let postpone = MenuItem::new("Postpone 5 min", true, None);
        let pause = MenuItem::new("Pause", true, None);
        let pause_for = Submenu::new("Pause for", true);
        let pause_15 = MenuItem::new("15 minutes", true, None);
        let pause_1h = MenuItem::new("1 hour", true, None);
        let pause_4h = MenuItem::new("4 hours", true, None);
        let sound = CheckMenuItem::new("Sound", true, sound_enabled, None);
        let settings = MenuItem::new("Settings", true, None);
        let quit = MenuItem::new("Quit Blink", true, None);

        menu.append(&break_now)?;
        menu.append(&skip)?;
        menu.append(&postpone)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&pause)?;
        pause_for.append(&pause_15)?;
        pause_for.append(&pause_1h)?;
        pause_for.append(&pause_4h)?;
        menu.append(&pause_for)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&sound)?;
        menu.append(&settings)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit)?;

        let tooltip = "Blink  eye break reminder".to_owned();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(&tooltip)
            .with_icon(icon)
            .build()?;

        Ok(Self {
            tray,
            break_now_id: break_now.id().clone(),
            skip_id: skip.id().clone(),
            postpone_id: postpone.id().clone(),
            pause_id: pause.id().clone(),
            pause_for_ids: vec![
                (pause_15.id().clone(), Duration::from_secs(15 * 60)),
                (pause_1h.id().clone(), Duration::from_secs(60 * 60)),
                (pause_4h.id().clone(), Duration::from_secs(4 * 60 * 60)),
            ],
            sound_id: sound.id().clone(),
            settings_id: settings.id().clone(),
            quit_id: quit.id().clone(),
            pause_item: pause,
            sound_item: sound,
            paused: false,
            last_tooltip: tooltip,
        })
    }

    /// Drain pending menu events into app actions.
    pub fn poll(&self) -> Vec<TrayAction> {
        MenuEvent::receiver()
            .try_iter()
            .filter_map(|event| {
                if event.id == self.quit_id {
                    Some(TrayAction::Quit)
                } else if event.id == self.break_now_id {
                    Some(TrayAction::BreakNow)
                } else if event.id == self.skip_id {
                    Some(TrayAction::SkipNextBreak)
                } else if event.id == self.postpone_id {
                    Some(TrayAction::PostponeFiveMinutes)
                } else if event.id == self.pause_id {
                    Some(TrayAction::TogglePause)
                } else if let Some((_, duration)) =
                    self.pause_for_ids.iter().find(|(id, _)| event.id == *id)
                {
                    Some(TrayAction::PauseFor(*duration))
                } else if event.id == self.sound_id {
                    Some(TrayAction::ToggleSound)
                } else if event.id == self.settings_id {
                    Some(TrayAction::OpenSettings)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Update the Pause/Resume menu label.
    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        let label = if paused { "Resume" } else { "Pause" };
        self.pause_item.set_text(label);
    }

    /// Sync the Sound checkbox with config.
    pub fn set_sound_enabled(&self, enabled: bool) {
        self.sound_item.set_checked(enabled);
    }

    /// Update the hover tooltip. No-ops when the text is unchanged.
    pub fn set_tooltip(&mut self, text: &str) {
        if self.last_tooltip == text {
            return;
        }
        if self.tray.set_tooltip(Some(text)).is_ok() {
            self.last_tooltip = text.to_owned();
        }
    }
}

fn load_tray_icon() -> Result<Icon, Box<dyn std::error::Error>> {
    let image = crate::assets::rasterize_svg(
        include_str!("../assets/eye.svg"),
        "#3a7fc4",
        crate::config::TRAY_ICON_PX,
    )?;

    let [width, height] = image.size;
    let rgba: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
        .collect();

    Ok(Icon::from_rgba(rgba, width as u32, height as u32)?)
}

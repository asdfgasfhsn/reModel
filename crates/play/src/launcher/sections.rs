//! The launcher's places along the Marquee header: Channels, the Wall,
//! Together and Settings (which is the menu's, opened over the others).

use super::*;
use crate::kit::marquee;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Channels,
    Wall,
    Together,
    Settings,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Channels, Section::Wall, Section::Together, Section::Settings];

    pub fn index(self) -> usize {
        self as usize
    }
}

impl Launcher {
    /// The place the player is in.
    pub fn section(&self) -> Section {
        match self.mode {
            _ if self.settings_open => Section::Settings,
            _ if self.together => Section::Together,
            ViewMode::Wall => Section::Wall,
            _ => Section::Channels,
        }
    }

    /// Go to a place. Settings is asked for, the rest are the launcher's own.
    pub(super) fn go(&mut self, to: Section, clicks: &mut Vec<Click>) {
        match to {
            Section::Settings => clicks.push(Click::Settings),
            Section::Together => self.open_together(),
            Section::Channels => self.set_mode(ViewMode::Channels),
            Section::Wall => self.set_mode(ViewMode::Wall),
        }
    }

    /// LB and RB: the place beside, without coming round.
    pub(super) fn turn(&mut self, by: isize, clicks: &mut Vec<Click>) {
        let to = self.section().index().checked_add_signed(by).and_then(|i| Section::ALL.get(i));
        if let Some(&to) = to {
            self.go(to, clicks);
        }
    }

    /// The Together place (from Settings, whose LB past its first tab leads
    /// here).
    pub fn open_together(&mut self) {
        self.together = true;
        self.together_enter();
    }

    /// How far across the window the settings page still is from its place:
    /// it slides in with the others.
    pub fn settings_offset(&self, ctx: &egui::Context) -> f32 {
        let (full, s) = (ctx.content_rect(), crate::theme::scale(ctx));
        let at = self.front.marquee_at(ctx);
        // (Not in the row: well off the window.)
        let slot = self.front.marquee_slot(Section::Settings.index()).unwrap_or(-10.0);
        (slot - at) * marquee::step(full, s)
    }

    /// Whether the settings page, already closed, is still on its way out.
    pub fn settings_leaving(&self, ctx: &egui::Context) -> bool {
        let settings = Section::Settings.index();
        !self.settings_open && !self.front.marquee_rests_at(ctx, self.section().index()) && {
            let slot = self.front.marquee_slot(settings).unwrap_or(-10.0);
            (slot - self.front.marquee_at(ctx)).abs() < 1.0
        }
    }
}

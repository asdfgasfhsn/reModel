//! Help > Report a problem (docs/play.md, "Reporting a problem"): what went
//! wrong, what goes in the report, the saved report with its next steps,
//! and the controller check. The files and the URL are `crate::report`'s,
//! the counters of the check `crate::inputcheck`'s; this is the pages, on the
//! kit's steps.

use super::*;
use crate::inputcheck::{self, Act, Dev};
use crate::kit::spec::{Control, Entry, Group, Layout, Row, Screen, StepBack, StepBlock, Steps, TextBlock};
use crate::kit::{Event, Input, Kit, Source};
use crate::report::{self, Gather, Item, Redactor, KINDS};
use std::path::PathBuf;
use std::sync::Arc;

/// Where the report is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// 1: what went wrong.
    #[default]
    Kind,
    /// 2: what goes in the report.
    Items,
    /// 3: saved, and where to next.
    Saved,
    /// The controller check.
    Check,
    /// The exact text of what goes in (or of the check's events).
    View,
}

#[derive(Default)]
pub(super) struct State {
    pub step: Step,
    pub kind: usize,
    pub items: Vec<Item>,
    ticked: Vec<bool>,
    /// The ticks of items dropped to be read again (after the check, or
    /// Back), by item id; `enter_items` starts from them.
    kept: Vec<(&'static str, bool)>,
    /// What View shows: the note over the text, the text's lines, and the
    /// step Back goes to.
    pub(super) view: Option<(String, Arc<[String]>, Step)>,
    saved: Option<Result<PathBuf, String>>,
    /// The page shows the web address (no browser opened, or asked for).
    show_url: bool,
    /// The system summary, for Copy summary.
    sys_text: String,
    /// The check's summary, kept when it was left, and ticked on request.
    check_text: Option<String>,
    add_check: bool,
    /// The check has been entered (its counters started).
    entered: bool,
    /// The check was opened from the Controls page, not from a report.
    from_controls: bool,
    pub(super) kit: Kit,
}

/// The newest 300 lines of `text`, with a note if some were left out.
fn clip(text: &str) -> String {
    const MAX: usize = 300;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= MAX {
        return text.to_string();
    }
    format!(
        "[{} earlier lines are in the file, not shown here]\n{}",
        lines.len() - MAX,
        lines[lines.len() - MAX..].join("\n")
    )
}

/// The game's settings as lines, each marked if the game has its own.
fn settings_text(settings: &GameSettings, inherit: Option<&Inherit>, game: Option<&'static romset::Game>) -> String {
    use crate::settings::Source;
    let mut s = String::new();
    for key in KEYS {
        let own = inherit.is_some_and(|i| i.is_own(key));
        // Where a value not the built-in one comes from (the scope's name).
        let from = inherit.map(|i| i.origin(key)).filter(|o| !matches!(o, Source::Default | Source::Game));
        let note = match from {
            _ if own => "   # this game's own".to_string(),
            Some(o) => format!("   # from {}", o.scope_name(game)),
            None => String::new(),
        };
        s.push_str(&format!("{key} = {}{note}\n", settings.get(key)));
    }
    s
}

/// The longest line of the text shown: the block cuts what does not fit.
const WRAP: usize = 88;

/// `text` in lines of [`WRAP`] characters at most.
fn wrapped(text: &str, out: &mut Vec<String>) {
    for line in text.lines() {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            out.push(String::new());
        }
        out.extend(chars.chunks(WRAP).map(|c| c.iter().collect()));
    }
}

/// The exact text of each ticked item, under its file's name, and what was
/// replaced in it.
fn exact_text(items: &[Item], ticked: &[bool]) -> (String, Arc<[String]>) {
    let mut lines = Vec::new();
    let mut changed = 0;
    for (it, _) in items.iter().zip(ticked).filter(|(i, t)| **t && i.present) {
        lines.push(format!("== {}", it.name));
        if it.binary_view() {
            wrapped(&it.view, &mut lines);
            lines.push("(A dump is binary: not changed.)".to_string());
        } else {
            wrapped(&clip(&it.view), &mut lines);
            changed += it.changed;
        }
        lines.push(String::new());
    }
    let note = match changed {
        0 => "Nothing needed removing.".to_string(),
        1 => "1 place had the home folder or user name replaced by ~.".to_string(),
        n => format!("{n} places had the home folder or user name replaced by ~."),
    };
    (note, lines.into())
}

impl State {
    #[cfg(test)]
    pub(super) fn ticked(&self) -> &[bool] {
        &self.ticked
    }

    /// Drop the items so they are read again, remembering their ticks.
    fn forget_items(&mut self) {
        self.kept = self.items.iter().map(|i| i.id).zip(self.ticked.iter().copied()).collect();
        self.items.clear();
    }

    /// The ticks to start the next reading from: the items' own, else the
    /// ones kept when they were dropped.
    fn old_ticks(&mut self) -> Vec<(&'static str, bool)> {
        if self.items.is_empty() {
            return std::mem::take(&mut self.kept);
        }
        self.items.iter().map(|i| i.id).zip(self.ticked.iter().copied()).collect()
    }
}

impl Menu {
    /// The controller check is on screen: the player feeds its counters, and
    /// the keys and buttons are the check's, not the menu's.
    pub fn checking(&self) -> bool {
        self.open && self.page == Page::Report && self.report.step == Step::Check
    }

    /// The report's pages are on screen.
    pub fn reporting(&self) -> bool {
        self.open && self.page == Page::Report
    }

    /// The controller check from the Controls page: Done comes back to it.
    pub(super) fn open_check(&mut self) {
        self.go_to(Page::Report);
        self.report.from_controls = true;
        self.start_check();
    }

    /// Done on the check (Esc, B): back to the report.
    pub fn check_back(&mut self) {
        self.leave_check();
    }

    fn leave_check(&mut self) {
        let text = inputcheck::with(|l| {
            l.on = false;
            (!l.devices.is_empty() || l.acts.iter().any(|a| a.presses > 0)).then(|| l.summary(""))
        });
        if text.is_some() {
            self.report.check_text = text;
        }
        self.report.entered = false;
        if std::mem::take(&mut self.report.from_controls) {
            // (The settings screen's Controls opens it too.)
            self.from_pages = false;
            self.page = Page::Pages;
            return;
        }
        self.report.step = Step::Items;
        self.forget_items();
    }

    fn forget_items(&mut self) {
        self.report.forget_items();
    }

    fn start_check(&mut self) {
        self.report.step = Step::Check;
        self.report.entered = false;
    }

    /// The report is about no game: from the launcher's Settings. Settings
    /// opened over a game is still that game's.
    fn no_game(&self) -> bool {
        self.system && !self.over_game
    }

    /// The game a report is about, set and title: the Model 2 game being
    /// played, else the Model 3 set being played (its session fills
    /// `report::Facts::played`, `m3/report.rs`); None from System settings
    /// or the launcher.
    fn report_game(&self, view: &View) -> Option<(String, String)> {
        if self.no_game() {
            return None;
        }
        if let Some(g) = view.game {
            return Some((g.id.to_string(), g.title.to_string()));
        }
        view.playing?;
        report::facts().played.as_ref().map(|p| (p.game.clone(), p.title.clone()))
    }

    /// Read the files for step 2 (keeping the ticks of those already there).
    fn enter_items(&mut self, settings: &GameSettings, view: &View) {
        let data = crate::settings::data_dir();
        let owned = self.report_game(view);
        let game = owned.as_ref().map(|(id, title)| (id.as_str(), title.as_str()));
        let (picture, sound, speed) = summary(settings, view.game);
        // (A Model 3 set has no picture styles.)
        let how = match (game, view.game) {
            (Some(_), Some(_)) => format!("picture {picture}, {sound}, speed {speed}"),
            // A Model 3 set: one level without a music board, and no
            // smooth motion (off, a frame a display refresh).
            (Some(_), None) => {
                let _ = sound;
                let levels = match self.offers.music {
                    Some(false) => format!("Volume {}", db_text(settings.sfx_db)),
                    _ => format!("Effects {}, Music {}", db_text(settings.sfx_db), db_text(settings.music_db)),
                };
                let speed = if settings.exact { "Exact speed" } else { "a frame a display refresh" };
                format!("{levels}, speed {speed}")
            }
            (None, _) => String::new(),
        };
        let redact = Redactor::current();
        let system = report::system_text(game, &how);
        let check = self
            .report
            .check_text
            .as_ref()
            .map(|t| t.replacen("game: \n", &format!("game: {}\n", game.map_or("none", |g| g.0)), 1));
        let played = report::facts().played.clone().filter(|p| game.is_some_and(|g| g.0 == p.game));
        let g = Gather {
            pacing: played.as_ref().map(|p| p.pacing.clone()),
            net: played.as_ref().and_then(|p| p.net.clone()),
            frame: played.and_then(|p| p.frame),
            data: &data,
            game,
            kind: self.report.kind,
            settings: game.map(|_| settings_text(settings, view.inherit, view.game)),
            check,
            system,
        };
        let items = report::gather(&g, &redact);
        let old = self.report.old_ticks();
        self.report.ticked = items
            .iter()
            .map(|i| {
                let was = old.iter().find(|(id, _)| *id == i.id).map(|o| o.1);
                match (i.id, was) {
                    ("ctl", _) if self.report.add_check && i.present => true,
                    (_, Some(t)) => t && i.present,
                    _ => i.on,
                }
            })
            .collect();
        self.report.sys_text = items.iter().find(|i| i.id == "sys").map(|i| i.view.clone()).unwrap_or_default();
        self.report.items = items;
        self.report.step = Step::Items;
    }

    /// The report's pages.
    pub(super) fn report_page(
        &mut self,
        ctx: &egui::Context,
        settings: &GameSettings,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let _ = actions;
        if self.report.step == Step::Items && self.report.items.is_empty() {
            self.enter_items(settings, view);
        }
        if self.report.step == Step::View && self.report.view.is_none() {
            self.report.step = Step::Items;
        }
        let check = self.report.step == Step::Check;
        if check {
            // (On every frame of the step: Raw events and back leaves it counting.)
            let entered = std::mem::replace(&mut self.report.entered, true);
            inputcheck::with(|l| {
                l.on = true;
                l.frame = inputcheck::FRAME;
                if !entered {
                    l.clear();
                }
            });
        }
        let screen = match self.report.step {
            Step::Kind => self.kind_screen(view),
            Step::Items => self.items_screen(view),
            Step::View => self.view_screen(view),
            Step::Saved => self.saved_screen(view),
            Step::Check => self.check_screen(view),
        };
        // Every key and button is the check's: only Back leaves it, and the
        // page takes nothing but the pointer.
        let pointer = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let pad: Vec<(Nav, bool)> = navs.iter().filter(|_| !check).map(|&n| (n, false)).collect();
        if !check {
            self.report.kit.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        }
        let input = Input { pad: &pad, deaf: check && !pointer, ..Input::default() };
        let events = self.report.kit.show(ctx, &screen, &input).events;
        if check {
            ctx.request_repaint_after(Duration::from_millis(60));
            if navs.contains(&Nav::Back) || events.contains(&Event::Back) {
                self.leave_check();
                return;
            }
        }
        for event in events {
            match self.report.step {
                Step::Kind => self.kind_event(event),
                Step::Items => self.items_event(event, view),
                Step::View => self.view_event(event),
                Step::Saved => self.saved_event(ctx, event, view),
                Step::Check => self.check_event(event),
            }
        }
    }

    /// Step 1: what went wrong.
    fn kind_screen(&self, view: &View) -> Screen {
        let rows = KINDS.iter().enumerate().map(|(i, k)| Entry::Row(Row::action(KIND_IDS[i], k.label, k.sub, false)));
        steps(
            view,
            0,
            "What went wrong?",
            "Pick the closest. It sets which files are suggested and what the GitHub form says.",
            vec![vec![StepBlock::Rows(Group::new("", rows.collect()))]],
        )
    }

    fn kind_event(&mut self, event: Event) {
        match event {
            Event::Activate(id) => {
                let Some(kind) = KIND_IDS.iter().position(|k| *k == id) else { return };
                self.report.kind = kind;
                self.report.add_check = false;
                if kind == CHECK_KIND {
                    self.start_check();
                } else {
                    self.report.items.clear();
                    self.report.kept.clear();
                    self.report.step = Step::Items;
                }
            }
            Event::Back => self.back_to_pause(),
            _ => {}
        }
    }

    /// Step 2: what goes in the report, in two columns.
    fn items_screen(&self, view: &View) -> Screen {
        let (items, ticked) = (&self.report.items, &self.report.ticked);
        let rows: Vec<Entry> = items
            .iter()
            .zip(ticked)
            .map(|(it, on)| {
                let value = match (it.present, it.optional, on) {
                    (false, ..) if it.id == "ctl" => "Run the check",
                    (false, ..) => "None",
                    (true, false, _) => "Always",
                    (true, true, true) => "Yes",
                    (true, true, false) => "No",
                };
                // (In plain words; the file's own name heads its text.)
                let label = match it.id {
                    "dump" | "nv" => &it.name,
                    "perf" => "Speed log",
                    _ => &it.sub,
                };
                let mut row = Row::action(it.id, label, value, false);
                row.accept_hint = Some(
                    match (it.present, it.optional, on) {
                        (false, ..) => "Run",
                        (true, false, _) => "Goes in",
                        (true, true, true) => "Leave out",
                        (true, true, false) => "Put in",
                    }
                    .into(),
                );
                if !it.present && it.id != "ctl" {
                    row.unavailable = Some("None".into());
                }
                Entry::Row(row)
            })
            .collect();
        let total: usize = items.iter().zip(ticked).filter(|(i, t)| **t && i.present).map(|(i, _)| i.size).sum();
        let mut screen = steps(
            view,
            1,
            "What goes in the report?",
            "Each is a file in the report. A press leaves one out or puts it back.",
            columns(rows),
        );
        if let Layout::Steps(s) = &mut screen.layout {
            s.buttons = vec!["Save report".into(), "Read it all".into()];
            s.note = format!(
                "Nothing is sent. The report is a file you attach yourself, about {} before zipping.",
                human(total)
            );
            s.back = StepBack::PreviousStep;
        }
        screen
    }

    fn items_event(&mut self, event: Event, view: &View) {
        match event {
            Event::Activate(id) => {
                let Some(i) = self.report.items.iter().position(|it| it.id == id) else { return };
                let it = &self.report.items[i];
                if !it.present && it.id == "ctl" {
                    self.start_check();
                } else if it.present && it.optional {
                    self.report.ticked[i] = !self.report.ticked[i];
                }
            }
            Event::Button(0) => self.save_report(view),
            Event::Button(_) => {
                let (note, lines) = exact_text(&self.report.items, &self.report.ticked);
                self.report.view = Some((note, lines, Step::Items));
                self.report.step = Step::View;
            }
            Event::PreviousStep | Event::Back => {
                self.forget_items();
                self.report.step = Step::Kind;
            }
            _ => {}
        }
    }

    fn save_report(&mut self, view: &View) {
        let data = crate::settings::data_dir();
        let game = self.report_game(view).map(|g| g.0);
        let result = report::save(&data, game.as_deref(), &self.report.items, &self.report.ticked);
        match &result {
            Ok(p) => println!("report        saved {}", Redactor::current().apply(&p.display().to_string())),
            Err(e) => self.error(format!("Could not save the report: {e}")),
        }
        self.report.saved = Some(result);
        self.report.show_url = false;
        self.report.step = Step::Saved;
    }

    /// The exact text that goes in (or the check's raw events).
    fn view_screen(&self, view: &View) -> Screen {
        let (note, lines, to) = self.report.view.clone().unwrap_or_else(|| (String::new(), Arc::from([]), Step::Items));
        let title = if to == Step::Check { "Raw events" } else { "In the report" };
        let block = TextBlock { id: "report".into(), title: title.into(), lines };
        let at = if to == Step::Check { 0 } else { 1 };
        let mut screen = steps(view, at, "Exactly this text", &note, vec![vec![StepBlock::Text(block)]]);
        if let Layout::Steps(s) = &mut screen.layout {
            if to == Step::Check {
                (s.heading, s.steps) = ("Controller check".into(), Vec::new());
            }
            s.buttons = vec!["Close".into()];
            s.back = StepBack::PreviousStep;
        }
        screen
    }

    fn view_event(&mut self, event: Event) {
        if matches!(event, Event::Button(0) | Event::PreviousStep | Event::Back) {
            if let Some((_, _, to)) = self.report.view.take() {
                self.report.step = to;
            }
        }
    }

    /// Step 3: saved, and what to do next.
    fn saved_screen(&self, view: &View) -> Screen {
        let redact = Redactor::current();
        let (prompt, lead, ok) = match &self.report.saved {
            Some(Ok(p)) => {
                let size = std::fs::metadata(p).map_or(0, |m| m.len() as usize);
                ("Report saved", format!("{} ({})", redact.apply(&p.display().to_string()), human(size)), true)
            }
            Some(Err(e)) => ("The report was not saved", e.clone(), false),
            None => ("Report saved", String::new(), false),
        };
        let mut rows = vec![Row::action("gh", "Open GitHub issue", "", false)];
        if ok {
            rows.push(Row::action("show", "Show the file", "", false));
        }
        rows.push(Row::action("copy", "Copy summary", "", false));
        let url = if self.report.show_url { "Shown" } else { "" };
        rows.push(Row::action("url", "Web address", url, false));
        let owned = self.report_game(view).map(|g| g.0);
        let game = owned.as_deref();
        let hw = report::facts().hardware();
        let form = [
            format!("Version {}", remodel_version::VERSION),
            format!("Kind: {}", KINDS[self.report.kind].form),
            format!("Game: {}", game.unwrap_or("none")),
            format!("System: {}", report::os_option()),
            format!("Graphics card and driver: {}", if hw.is_empty() { "not known" } else { "filled in" }),
            format!("Started: {}", report::started(&report::facts().clone()).0),
        ];
        let mut lines = Vec::new();
        form.iter().for_each(|l| wrapped(l, &mut lines));
        let block = TextBlock { id: "form".into(), title: "The form starts with".into(), lines: lines.into() };
        let columns = vec![
            vec![StepBlock::Rows(Group::new("", rows.into_iter().map(Entry::Row).collect()))],
            vec![StepBlock::Text(block)],
        ];
        let mut screen = steps(view, 2, prompt, &lead, columns);
        if let Layout::Steps(s) = &mut screen.layout {
            s.buttons = vec!["Done".into()];
            s.note = if self.report.show_url {
                "On a phone or another computer: github.com/asdfgasfhsn/reModel/issues/new, a blank bug report. \
                 Add the file from a computer."
                    .into()
            } else {
                "On GitHub, say what happened and drag the file into Logs. The form holds no log text.".into()
            };
        }
        screen
    }

    fn saved_event(&mut self, ctx: &egui::Context, event: Event, view: &View) {
        let owned = self.report_game(view).map(|g| g.0);
        let game = owned.as_deref();
        match event {
            Event::Activate(id) if id == "gh" => {
                let u = report::issue_url_for(self.report.kind, game);
                match report::open_url(&u) {
                    Ok(()) => self.notify("Opened the bug report in your browser"),
                    Err(e) => {
                        println!("report        no browser: {e}");
                        self.report.show_url = true;
                        self.warn("No browser could be opened here: the web address is shown");
                    }
                }
            }
            Event::Activate(id) if id == "show" => {
                if let Some(Ok(p)) = &self.report.saved {
                    if let Err(e) = report::show_file(p) {
                        self.warn(format!("The folder could not be opened: {e}"));
                    }
                }
            }
            Event::Activate(id) if id == "copy" => {
                ctx.copy_text(self.report.sys_text.clone());
                self.notify("System summary copied");
            }
            Event::Activate(id) if id == "url" => self.report.show_url = !self.report.show_url,
            Event::Button(_) | Event::Back => self.back_to_pause(),
            _ => {}
        }
    }

    /// The controller check: what was pressed, and on what. Only what has
    /// answered has a row (the page takes no focus, so it can't be scrolled
    /// by the buttons under check); the rest are named above.
    fn check_screen(&self, view: &View) -> Screen {
        let (acts, devs, dups) = inputcheck::with(|l| (l.acts.clone(), l.devices.clone(), l.duplicates()));
        let (pressed, waiting): (Vec<&Act>, Vec<&Act>) = acts.iter().partition(|a| a.presses > 0 || a.down.is_some());
        let rows: Vec<Entry> = pressed
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let value = match a.down {
                    Some(_) => "Down".to_string(),
                    None => format!("{}, {} held, {} short", presses(a.presses), a.reached, a.short),
                };
                Entry::Row(Row::new(&format!("act{i}"), &a.name, Control::Info { value }))
            })
            .collect();
        let lead = match () {
            () if acts.is_empty() => "No game is running: only the devices are counted.".to_string(),
            () if waiting.is_empty() => "Every button has answered.".to_string(),
            () => {
                let names: Vec<&str> = waiting.iter().map(|a| a.name.as_str()).collect();
                format!("Not pressed yet: {}.", names.join(", "))
            }
        };
        let mut screen = steps(view, 0, "Press each button a few times", &lead, columns(rows));
        if let Layout::Steps(s) = &mut screen.layout {
            (s.heading, s.steps) = ("Controller check".into(), Vec::new());
            s.pointer_only = true;
            s.buttons = vec!["Clear counters".into(), "Raw events".into()];
            if !self.report.from_controls {
                s.buttons.push("Add to report".into());
            }
            let dev = |d: &Dev| {
                let name: String = d.name.chars().take(24).collect();
                format!("{name}: {}, {} short", presses(d.presses()), d.short())
            };
            let said: Vec<String> = match devs.is_empty() {
                true => vec!["No device has answered yet.".to_string()],
                false => devs.iter().map(dev).collect(),
            };
            let short = "A press shorter than a game frame (17 ms) can be missed.";
            s.note = said.into_iter().chain(dups).chain([short.to_string()]).collect::<Vec<_>>().join(" · ");
        }
        screen
    }

    fn check_event(&mut self, event: Event) {
        match event {
            Event::Button(0) => inputcheck::with(|l| l.clear()),
            Event::Button(1) => {
                let mut lines = Vec::new();
                wrapped(&inputcheck::with(|l| l.summary("")), &mut lines);
                // (The counters keep running behind the text; Close comes back.)
                self.report.view = Some(("Raw device events.".into(), lines.into(), Step::Check));
                self.report.step = Step::View;
            }
            Event::Button(2) => {
                self.report.add_check = true;
                self.leave_check();
            }
            _ => {}
        }
    }
}

fn presses<T: std::fmt::Display + PartialEq + From<u8>>(n: T) -> String {
    let s = if n == T::from(1) { "" } else { "es" };
    format!("{n} press{s}")
}

/// The kinds' rows, in `KINDS`' order.
const KIND_IDS: [&str; 6] = ["kind0", "kind1", "kind2", "kind3", "kind4", "kind5"];
/// The kind that starts with the controller check.
const CHECK_KIND: usize = 4;

/// Rows in groups of six, the kit's most.
fn chunks(mut rows: Vec<Entry>) -> Vec<Vec<Entry>> {
    let mut out = Vec::new();
    while !rows.is_empty() {
        let rest = rows.split_off(rows.len().min(6));
        out.push(std::mem::replace(&mut rows, rest));
    }
    out
}

/// Rows over two columns, the first the longer.
fn columns(mut rows: Vec<Entry>) -> Vec<Vec<StepBlock>> {
    let rest = rows.split_off(rows.len().div_ceil(2));
    [rows, rest].map(|c| chunks(c).into_iter().map(|g| StepBlock::Rows(Group::new("", g))).collect()).into()
}

/// The report's step `at` of three.
fn steps(view: &View, at: usize, prompt: &str, lead: &str, columns: Vec<Vec<StepBlock>>) -> Screen {
    let steps = Steps {
        heading: "Report a problem".into(),
        steps: ["What went wrong", "What goes in it", "Saved"].map(String::from).into(),
        at,
        who: view.playing.unwrap_or("").into(),
        prompt: prompt.into(),
        lead: lead.into(),
        columns,
        ..Steps::default()
    };
    Screen { layout: Layout::Steps(steps), over: None }
}

impl Item {
    /// The item's view is a note, not its text (binary files).
    fn binary_view(&self) -> bool {
        self.id == "dump"
    }
}

fn human(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 10 << 20 {
        format!("{} KB", n.div_ceil(1024))
    } else {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &'static str) -> Item {
        Item {
            id,
            name: String::new(),
            sub: String::new(),
            optional: true,
            present: true,
            on: true,
            files: Vec::new(),
            view: String::new(),
            size: 0,
            changed: 0,
        }
    }

    #[test]
    fn ticks_survive_dropping_the_items() {
        let mut st = State { items: vec![item("log"), item("sys")], ticked: vec![false, true], ..State::default() };
        st.forget_items();
        assert!(st.items.is_empty());
        assert_eq!(st.old_ticks(), [("log", false), ("sys", true)]);
        // Used once.
        assert!(st.old_ticks().is_empty());
    }
}

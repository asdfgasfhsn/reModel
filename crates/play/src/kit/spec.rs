//! Pages as data. A screen is a value of these types: no drawing code and no
//! egui types. The caller builds one each frame from its own state, the kit
//! draws it and reports what the player did as [`super::Event`]s, and the
//! caller applies them. Ids are the caller's own; the kit never reads one.

/// A screen, one of the five layouts, with what may lie over it.
#[derive(Clone, Debug)]
pub struct Screen {
    pub layout: Layout,
    pub over: Option<Over>,
}

/// Who plays which seat: one to four cards.
#[derive(Clone, Debug, Default)]
pub struct SeatsPage {
    /// At the bar's right: whom it is about.
    pub who: String,
    pub lead: String,
    /// In the order of their places: left to right, then down.
    pub seats: Vec<SeatCard>,
    /// The devices in no card (a name, its state), under `strip_title`.
    pub strip_title: String,
    pub strip: Vec<(String, String)>,
    /// The foot's line, where there is no `keep`.
    pub status: String,
    /// The foot's choice: a row with a Switch or a Stepper, its name first
    /// ([`Event::Set`](super::Event::Set)).
    pub keep: Option<Row>,
    /// A second button, left of the first ([`Event::Button`] 1).
    pub second: Option<String>,
    /// The button at the foot's end ([`Event::Button`] 0).
    pub button: String,
    /// The hint bar names the press that joins.
    pub joins: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SeatCard {
    /// "Player 1", and "Left side", "Bottom left".
    pub player: String,
    pub place: String,
    pub colour: egui::Color32,
    /// What holds the seat.
    pub device: Option<SeatDevice>,
    /// What an empty seat says: two lines (the second in a card of three or
    /// four; a taller one has `about` and `info`).
    pub ask: (String, String),
    /// The device's picture.
    pub picture: Option<SeatPicture>,
    /// A dim line about this game (or, of an empty seat, about the press).
    pub about: String,
    /// Lines about devices or ways to join, under `info_heading` if any.
    pub info_heading: String,
    pub info: Vec<SeatInfo>,
    pub rows: Vec<Row>,
    /// The first row is a convenience, left out where the card has no room
    /// for it.
    pub spare: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SeatDevice {
    pub name: String,
    pub detail: String,
    /// It is not connected: the detail says so, with the warning mark.
    pub gone: bool,
    /// It is being pressed, and the words for that and for not ("": none).
    pub lit: bool,
    pub pressed: (String, String),
}

/// A line of a seat's card, with a lamp if it is a device that can be used.
#[derive(Clone, Debug, Default)]
pub struct SeatInfo {
    pub name: String,
    pub value: String,
    pub lit: Option<bool>,
}

/// Which picture a seat's card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatPicture {
    Art(crate::figure::Art),
    /// The mouse and keyboard.
    Desk,
}

/// A button of the game's page.
#[derive(Clone, Debug)]
pub struct GameAction {
    pub id: String,
    pub label: String,
    /// It can't be done now (the page's `reason` says why).
    pub off: bool,
}

/// What the game's page's shelf holds under its chosen tab.
#[derive(Clone, Debug, Default)]
pub struct Shelf {
    /// Saves: a heading where there are none, and what it says then.
    pub heading: String,
    pub lead: String,
    /// Save cards (a row of pictures; `saved` is the card's second line and,
    /// for one that can't be loaded, why), or rows.
    pub entries: Vec<Entry>,
    /// About: the time played, large, and when it was last played.
    pub figure: Option<(String, String)>,
    /// `binds` have a drawing of the pad ([`super::Kit::pad_drawing`]),
    /// shown in their place where the window is wide.
    pub drawn: bool,
    /// (An input, what it does), in two columns.
    pub binds: Vec<(String, String)>,
    pub lines: Vec<String>,
    /// The cards are covers, 2:3, their words beside them: `saved` is the
    /// line under the name and what stands in place of a picture that can't
    /// be shown; None is a tile of words. Y is the tab's "more".
    pub tall: bool,
    /// Covers: a plain line at the right of the tabs, in place of the count.
    pub note: String,
}

/// L6: a game's page.
#[derive(Clone, Debug)]
pub struct GameView {
    /// The place B goes back to: "Games", "Together".
    pub home: &'static str,
    /// The logo and its width over its height, for the header.
    pub logo: Option<(egui::TextureId, f32)>,
    pub title: String,
    /// "Model 2 · 1994 · Racing · Wheel and pedals".
    pub facts: String,
    /// What is being waited for, or what is wrong (empty: nothing).
    pub state: String,
    pub actions: Vec<GameAction>,
    /// Why an action is off.
    pub reason: String,
    /// The version's stepper, where there is more than one.
    pub version: Option<Row>,
    /// Beside it, "1 of 6"; with one version, its name.
    pub version_note: String,
    /// Who plays: a Link under the version, and its value where the whole
    /// one does not fit.
    pub players: Row,
    pub players_short: String,
    /// Where the player stands: the first line is the headline.
    pub played: Vec<String>,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub shelf: Shelf,
    /// The preview, or what stands for it.
    pub hero: super::front::Channel,
    /// Its cabinet's drawing and name, and the game's poster.
    pub cabinet: String,
    pub poster: Option<egui::TextureId>,
    /// Where the picture grows from.
    pub from: Option<egui::Rect>,
    /// Another layer lies over the page: no hint bar of its own.
    pub covered: bool,
}

/// The layouts.
#[derive(Clone, Debug)]
pub enum Layout {
    /// The screens before there are games ([`StartPage`]).
    Start(StartPage),
    /// The caller draws the page itself: the kit only lays its overlay and
    /// hint bar over it.
    Under,
    Side(SidePanel),
    Page(Page),
    Game(Box<GameView>),
    Dock(Dock),
    Steps(Steps),
    Seats(Box<SeatsPage>),
}

/// L1: the Esc menu and its short pages, docked on the right.
#[derive(Clone, Debug, Default)]
pub struct SidePanel {
    pub game: String,
    pub heading: String,
    /// A short text under the heading (empty: none); blank lines part it.
    pub lead: String,
    /// Up to 3 blocks of rows, a rule between them.
    pub blocks: Vec<Vec<Entry>>,
    pub version: String,
    /// What Back does here.
    pub back: BackTo,
}

/// Where Back goes from the side panel: what the hint bar calls it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackTo {
    #[default]
    Back,
    /// Back to the game.
    Resume,
}

/// A tab's label, with the count of things waiting for the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub label: String,
    pub attention: Option<u32>,
}

impl Tab {
    pub fn new(label: &str) -> Tab {
        Tab { label: label.into(), attention: None }
    }
}

/// L2: a settings page.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub heading: String,
    pub sections: Vec<Tab>,
    pub section: usize,
    /// The game's name, or "Every game".
    pub who: String,
    /// On a sub-page: its title, beside where Back goes.
    pub sub_page: Option<String>,
    pub sub_tabs: Vec<Tab>,
    pub sub_tab: usize,
    /// The Controls variant: narrower rows, a wider detail side.
    pub stage: bool,
    pub groups: Vec<Group>,
    /// The detail panel's blocks that belong to the page rather than a row.
    pub preview: Option<Preview>,
    pub meters: Option<Meters>,
    pub devices: Vec<DeviceInfo>,
    /// Room at the detail panel's top for a device figure, design points. The
    /// caller draws it ([`super::Kit::set_figure`]).
    pub figure: Option<f32>,
    /// The meters say nothing of the row with focus: the panel leaves them
    /// out.
    pub meters_folded: bool,
    /// They are left out at 4:3, for a longer list. The same for every row of
    /// a tab: the list must not move as the focus does.
    pub meters_folded_narrow: bool,
    /// The meters are what the player is doing now (trying a device, a wait
    /// for an input): they stay on a short window too.
    pub meters_needed: bool,
    /// What the page itself does besides its rows, each with its press (X or
    /// S, Y or T): listed in the hint bar, reported as
    /// [`Event::PageAction`](super::Event::PageAction).
    pub actions: Vec<(super::Press, String)>,
    /// Set for one game's settings: its poster and title, and the page in a
    /// sheet over what is behind.
    pub sheet: Option<Box<Sheet>>,
    /// Set for one game's settings opened from its page: a page of its own
    /// under that page's header.
    pub from_game: Option<Box<FromGame>>,
}

/// The header of one game's settings, and the box at the right.
#[derive(Clone, Debug, Default)]
pub struct FromGame {
    /// The logo and its width over its height.
    pub logo: Option<(egui::TextureId, f32)>,
    /// The place the game's page goes back to: "Games", "Together".
    pub home: &'static str,
    pub game: String,
    /// The window's width over its height.
    pub window: f32,
    /// The caller draws the box ([`super::Kit::set_figure`]), in the
    /// window's shape.
    pub stage: bool,
    /// Under the box (empty: none).
    pub caption: String,
    /// The box shows the game's screen.
    pub screen: bool,
    /// The crosshairs shown on it.
    pub sights: Option<crate::sight::Sights>,
}

/// Whose settings a page's sheet holds.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub title: String,
    /// The line under the title.
    pub facts: String,
    /// The game's own colour.
    pub accent: egui::Color32,
    pub poster: super::poster::Tile,
    /// Under the poster.
    pub note: String,
    /// Over the rows, set off with the game's colour.
    pub banner: String,
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub title: Option<String>,
    pub entries: Vec<Entry>,
}

impl Group {
    pub fn new(title: &str, entries: Vec<Entry>) -> Group {
        Group { title: (!title.is_empty()).then(|| title.into()), entries }
    }
}

/// What a list of rows holds.
#[derive(Clone, Debug)]
// (A page holds a few dozen: a box for each row would save nothing.)
#[allow(clippy::large_enum_variant)]
pub enum Entry {
    Row(Row),
    Device(Device),
    Slot(Slot),
}

/// Where a row's value is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// Nothing to save (a link, a fact).
    #[default]
    None,
    /// Can be a game's own.
    PerGame,
    /// Player-wide: a game has no value of its own for it.
    EveryGame,
}

/// One row.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub control: Control,
    pub scope: Scope,
    /// A Stepper's choice is a colour: this one, shown beside its name.
    pub swatches: Vec<egui::Color32>,
    /// Changed here: the place being edited ("This game").
    pub changed: Option<String>,
    /// In a game's sheet, beside the name: whether the value is the game's
    /// (marked), and where it comes from.
    pub beside: Option<(bool, String)>,
    /// What X does here, where it is not "Follow Settings".
    pub takes: Option<String>,
    /// Why it can't be changed now; shown in place of the value.
    pub unavailable: Option<String>,
    /// The detail panel's help for this row.
    pub help: String,
    /// The detail panel's grey strip, with its caption.
    pub pattern: Option<String>,
    /// The detail panel's line on where the value comes from.
    pub scope_line: Option<String>,
    /// What the hint bar says A does here, where "Open" says too little.
    pub accept_hint: Option<String>,
    /// A Text row a pad can type into, on the on-screen keyboard: the most
    /// characters it holds (0: a keyboard only).
    pub keyboard: usize,
}

/// What sits at a row's right.
#[derive(Clone, Debug, Default)]
pub enum Control {
    /// 3 to 6 named choices.
    Stepper { choices: Vec<String>, at: usize },
    /// Two choices, each half carrying its name.
    Switch { names: [String; 2], at: usize },
    /// A number over 7 or more steps.
    Slider(Slider),
    /// 7 or more choices, or names found at run time.
    List { choices: Vec<String>, at: usize },
    /// Go to a sub-page or a task (`chevron`), or act now.
    Link {
        value: String,
        chevron: bool,
        /// Destructive: the first press arms it.
        confirm: bool,
        /// Something there is waiting for the player.
        attention: Option<u32>,
    },
    /// One game input and what is set to it.
    Binding {
        input: String,
        /// Its device is not connected.
        gone: bool,
        /// Listening for an input: what to do, and the seconds left.
        listening: Option<Listening>,
        /// What Y or O offers.
        options: Vec<String>,
    },
    /// A typed value. Keyboard only.
    Text { value: String },
    /// A read-only fact.
    Info { value: String },
    /// No value (a row not filled in yet).
    #[default]
    Nothing,
    /// The dock's time strip: the frame shown (`at`, 0 to 1 along what is
    /// kept, `oldest` to live), over the cells' width. Down and up are
    /// a step (`Index` 0 back, 2 on); the mouse sets `Number`.
    Strip { oldest: String, at: f32, value: String },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slider {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub value: f32,
    pub decimals: usize,
    /// After the number, with a space ("dB"), or "%".
    pub unit: String,
    /// The name of the low end ("Auto"): drawn as a tick, the name shown
    /// where the number would be.
    pub named_stop: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Listening {
    /// "Press the pedal fully…"
    pub prompt: String,
    /// What the hint bar names as ending it.
    pub ends_with: Ends,
    /// B may be the button wanted: hold it for a second to cancel.
    pub hold_back: bool,
}

/// What ends a listening wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ends {
    #[default]
    AnyInput,
    PedalOrButton,
    ButtonOrStick,
    AnyKey,
    /// Nothing that is pressed ends it: everything is only shown. Held B (or
    /// Esc) does, and it does not stop by itself.
    Never,
}

impl Ends {
    pub fn words(self) -> &'static str {
        match self {
            Ends::AnyInput => "Any input",
            Ends::PedalOrButton => "Any pedal or button",
            Ends::ButtonOrStick => "Any button or stick",
            Ends::AnyKey => "Any key",
            Ends::Never => "",
        }
    }
}

impl Row {
    pub fn new(id: &str, name: &str, control: Control) -> Row {
        Row { id: id.into(), name: name.into(), control, ..Row::default() }
    }

    pub fn stepper(id: &str, name: &str, choices: &[&str], at: usize) -> Row {
        Row::new(id, name, Control::Stepper { choices: strings(choices), at })
    }

    pub fn switch(id: &str, name: &str, names: [&str; 2], at: usize) -> Row {
        Row::new(id, name, Control::Switch { names: names.map(String::from), at })
    }

    pub fn list(id: &str, name: &str, choices: &[&str], at: usize) -> Row {
        Row::new(id, name, Control::List { choices: strings(choices), at })
    }

    pub fn link(id: &str, name: &str, value: &str) -> Row {
        Row::new(id, name, Control::Link { value: value.into(), chevron: true, confirm: false, attention: None })
    }

    /// A link that acts now; `confirm`: the first press arms it.
    pub fn action(id: &str, name: &str, value: &str, confirm: bool) -> Row {
        Row::new(id, name, Control::Link { value: value.into(), chevron: false, confirm, attention: None })
    }

    pub fn text(id: &str, name: &str, value: &str) -> Row {
        Row::new(id, name, Control::Text { value: value.into() })
    }

    /// A pad's A on this Text row brings up the on-screen keyboard, which
    /// holds `limit` characters.
    pub fn keyboard(mut self, limit: usize) -> Row {
        self.keyboard = limit;
        self
    }

    pub fn info(id: &str, name: &str, value: &str) -> Row {
        Row::new(id, name, Control::Info { value: value.into() })
    }

    pub fn saved_per_game(mut self) -> Row {
        self.scope = Scope::PerGame;
        self
    }

    pub fn every_game(mut self) -> Row {
        self.scope = Scope::EveryGame;
        self
    }

    pub fn changed(mut self, place: &str) -> Row {
        self.scope = Scope::PerGame;
        self.changed = Some(place.into());
        self
    }

    pub fn unavailable(mut self, why: &str) -> Row {
        self.unavailable = Some(why.into());
        self
    }

    pub fn swatches(mut self, colours: Vec<egui::Color32>) -> Row {
        self.swatches = colours;
        self
    }

    pub fn help(mut self, text: &str) -> Row {
        self.help = text.into();
        self
    }

    /// Whether left and right change it.
    pub(super) fn steps(&self) -> bool {
        matches!(self.control, Control::Stepper { .. } | Control::Switch { .. } | Control::Slider(_))
    }
}

pub(super) fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// A Device card in a list: the device and its state.
#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub info: DeviceInfo,
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    /// What it is ("Wheel · 1 axis, 24 buttons"). Never guessed: a device
    /// that doesn't say is "Unknown controller".
    pub kind: String,
    /// What it is used for, or empty.
    pub used_for: String,
    pub state: DeviceState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DeviceState {
    NotSetUp,
    /// Which part is missing ("Brake: not found yet").
    Partly(String),
    /// "Ready" and its range.
    Ready(String),
    NotConnected,
    Ignored,
    /// What it is set up for ("Set up for driving games.").
    OtherGame(String),
    Unknown,
}

impl DeviceState {
    /// The card's last line.
    pub fn line(&self) -> String {
        match self {
            DeviceState::NotSetUp | DeviceState::Unknown => "Not set up".into(),
            DeviceState::Partly(part) => part.clone(),
            DeviceState::Ready(range) => range.clone(),
            DeviceState::NotConnected => "Not connected. Its set-up is kept.".into(),
            DeviceState::Ignored => "Ignored".into(),
            DeviceState::OtherGame(_) => "Not used in this game".into(),
        }
    }

    pub fn buttons(&self) -> &'static [&'static str] {
        match self {
            DeviceState::NotSetUp | DeviceState::Unknown => &["Set up", "Ignore this device"],
            DeviceState::Partly(_) => &["Finish setting up", "Ignore this device"],
            DeviceState::Ignored => &["Stop ignoring"],
            DeviceState::Ready(_) | DeviceState::NotConnected | DeviceState::OtherGame(_) => &[],
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self, DeviceState::NotSetUp | DeviceState::Partly(_) | DeviceState::Unknown)
    }

    pub fn greyed(&self) -> bool {
        matches!(self, DeviceState::NotConnected | DeviceState::Ignored)
    }
}

/// A save slot's card (side panel only).
#[derive(Clone, Debug)]
pub struct Slot {
    pub id: String,
    pub name: String,
    /// When it was saved and by what; None: the slot is empty.
    pub saved: Option<[String; 2]>,
    /// The picture's handle ([`super::Kit::set_picture`]).
    pub picture: Option<u64>,
    /// What A does with it, for the hint bar; None: the kit's own word.
    pub accept: Option<&'static str>,
}

/// The detail panel's picture of the game.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    pub picture: Option<u64>,
    /// Said under it (nothing in a close-up of two halves).
    pub caption: String,
    /// Only the middle of it, large, and what its left and right halves are:
    /// the same picture drawn two ways, a line between them.
    pub close: Option<[String; 2]>,
    /// At 4:3, where there is no panel, it stands beside the help.
    pub foot: bool,
    /// The light guns' crosshairs, a sample over the picture (or over greys
    /// from black to white, with no picture).
    pub sights: Option<crate::sight::Sights>,
}

#[derive(Clone, Debug, Default)]
pub struct Meters {
    pub title: String,
    pub meters: Vec<Meter>,
}

#[derive(Clone, Debug)]
pub struct Meter {
    pub label: String,
    /// 0 to 1, or -1 to 1 with `centred`.
    pub value: f32,
    pub centred: bool,
    pub reading: String,
    /// The input being watched (yellow).
    pub watched: bool,
}

/// L3: the live dock. Its hint bar is written from these and from the focused
/// cell.
#[derive(Clone, Debug, Default)]
pub struct Dock {
    /// The right of the tab line: what a change applies to, and the shorter
    /// words for 4:3.
    pub scope: String,
    pub scope_narrow: String,
    /// In its place: the last change View takes back, by name.
    pub undo: Option<String>,
    pub tabs: Vec<String>,
    pub tab: usize,
    /// Up to 6 cells: rows with a Stepper, Switch, Slider or List; a Link is
    /// a button; a Strip is time.
    pub cells: Vec<Row>,
    /// A test pattern beside the cells, with its caption.
    pub pattern: Option<String>,
    /// What A does wherever the focus is ([`super::Event::DockAccept`]), but
    /// on a button.
    pub accept: Option<String>,
    /// What the hint bar calls LT and RT.
    pub triggers: Option<String>,
    /// LT and RT are the kit's to tell a tap from a hold
    /// ([`super::Event::Compare`]).
    pub sweeps: bool,
    /// Keys that are not the kit's own for these presses (photo mode's),
    /// for the caps.
    pub keys: &'static [(super::Press, &'static str)],
    /// What B does, by name.
    pub back: String,
    /// Hidden: the note at the hint bar's right.
    pub note: String,
    pub hidden: bool,
}

/// L4: a task done in order.
#[derive(Clone, Debug, Default)]
pub struct Steps {
    pub heading: String,
    /// Up to 5 step names.
    pub steps: Vec<String>,
    pub at: usize,
    /// What it applies to.
    pub who: String,
    pub prompt: String,
    pub lead: String,
    /// Up to two columns of blocks.
    pub columns: Vec<Vec<StepBlock>>,
    /// Up to 3.
    pub buttons: Vec<String>,
    /// Those that do nothing just now: drawn dim, and a press is not sent.
    pub greyed: Vec<usize>,
    pub note: String,
    pub back: StepBack,
    /// A press on any gamepad answers the step: none moves the page, B held
    /// is Back, and the hint bar says so.
    pub answers: bool,
    /// The lead says what was wrong: it gets the attention mark.
    pub warn: bool,
    /// What else answers the step, for the hint bar ("Any wheel button", "Go
    /// on").
    pub also: Vec<(&'static str, &'static str)>,
    /// What a button of its own does here, said in the hint bar, as
    /// [`Page::actions`]: [`Event::PageAction`](super::Event::PageAction).
    pub actions: Vec<(super::Press, String)>,
    /// What left and right do where they are not "Button".
    pub arrows: Option<&'static str>,
    /// Said at the hint bar's right.
    pub aside: String,
    /// The buttons are the pointer's alone and none takes focus: the keys
    /// and pad buttons are being counted by the caller.
    pub pointer_only: bool,
    /// The steps are judged on what is behind them: no ground, header or
    /// columns, but a panel along the foot with the step names, the prompt,
    /// the lead, its [`StepBlock::Choice`] and the buttons at the right
    /// (the first furthest right). LB, RB and a click on a name go to that
    /// step ([`Event::Section`](super::Event::Section)). With no prompt there
    /// is no panel, only the picture (under a welcome).
    pub behind: Option<Behind>,
}

/// What stands behind a step's panel.
#[derive(Clone, Debug, Default)]
pub struct Behind {
    /// Drawn over the whole window ([`Kit::set_picture`](super::Kit::set_picture));
    /// None: whatever the caller has drawn shows.
    pub picture: Option<u64>,
    /// In the middle above the panel while the picture is on its way.
    pub busy: Option<String>,
}

/// What Back does on a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepBack {
    /// To the step before: [`Event::PreviousStep`](super::Event::PreviousStep).
    PreviousStep,
    /// Out of the steps: [`Event::Back`](super::Event::Back).
    #[default]
    Leave,
    /// Out of steps nobody has to take: [`Event::Back`](super::Event::Back),
    /// said as "Skip".
    Skip,
}

#[derive(Clone, Debug)]
pub enum StepBlock {
    Meters(Meters),
    /// Info rows, or rows that take focus.
    Rows(Group),
    /// A Switch or a Stepper with its choices side by side: left and right
    /// (or a click) change it, A follows it ([`Event::Activate`](super::Event::Activate)),
    /// as [`Row::accept_hint`] says.
    Choice(Box<Row>),
    Text(TextBlock),
    Busy(String),
}

#[derive(Clone, Debug)]
pub struct TextBlock {
    pub id: String,
    pub title: String,
    /// Shared, so a long report is not copied every frame.
    pub lines: std::sync::Arc<[String]>,
}

/// The start page: the logo, a heading, a line or two, then rows or a
/// scan's progress.
#[derive(Clone, Debug, Default)]
pub struct StartPage {
    /// The handle ([`Kit::set_picture_part`](super::Kit::set_picture_part)) of the logo.
    pub logo: Option<u64>,
    /// What is behind the window shows through, and the words are on a plate.
    pub open: bool,
    pub heading: String,
    /// The text under it, in pieces; a piece marked true is bold (a path).
    pub lead: Vec<(String, bool)>,
    pub rows: Vec<Entry>,
    pub progress: Option<Progress>,
    /// What B does here, as the hint bar says it ("Quit", "Stop").
    pub back: String,
}

/// Work whose end is known: a bar, the count and what is being done.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    /// Of 1.
    pub fraction: f32,
    pub count: String,
    pub note: String,
}

/// What lies over a screen.
#[derive(Clone, Debug)]
pub enum Over {
    List(List),
    Question(Question),
}

/// The Overlay list: a List's choices, a Binding's options, search.
#[derive(Clone, Debug, Default)]
pub struct List {
    pub title: String,
    pub lead: String,
    /// Search's field, typed into with the keyboard.
    pub query: Option<String>,
    pub items: Vec<ListItem>,
    /// One optional line of text under the rows.
    pub note: String,
    /// The item focus starts on, where not the ticked one or the first.
    pub start: Option<usize>,
}

#[derive(Clone, Debug)]
// A list holds a handful of items, built once a frame.
#[allow(clippy::large_enum_variant)]
pub enum ListItem {
    Choice {
        name: String,
        value: String,
        tick: bool,
    },
    /// A row in the list.
    Row(OverRow),
    Rule,
}

impl ListItem {
    pub fn choice(name: &str, value: &str, tick: bool) -> ListItem {
        ListItem::Choice { name: name.into(), value: value.into(), tick }
    }
}

/// A row an Overlay list can hold: one that changes in place (a Switch, a
/// Stepper or a Slider). Nothing that opens or waits.
#[derive(Clone, Debug)]
pub struct OverRow(pub(super) Row);

impl OverRow {
    pub fn switch(id: &str, name: &str, names: [&str; 2], at: usize) -> OverRow {
        OverRow(Row::switch(id, name, names, at))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Question {
    pub title: String,
    pub sentence: String,
    /// A second paragraph: this is a welcome, not a question. The box is
    /// wider, and Back says what the other button does.
    pub close: String,
    pub buttons: [String; 2],
    /// The one focus starts on.
    pub safe: usize,
    /// Back does nothing here, so no hint offers it: it takes a button.
    pub stays: bool,
}

/// Something that happened and needs no answer. It starts with a word that
/// says what kind ("Saved", "Failed:"). A click puts it away.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    /// The caller's name for it: the same id again replaces it, and its
    /// button reports it.
    pub id: String,
    pub word: String,
    pub text: String,
    /// One button ("Undo").
    pub button: Option<String>,
}

impl Toast {
    /// Seconds it shows: longer with a button, or with more to read.
    pub fn life(&self) -> f64 {
        let least = if self.button.is_some() { 6.0 } else { 2.5 };
        (self.text.chars().count() as f64 / 15.0).clamp(least, 8.0)
    }
}

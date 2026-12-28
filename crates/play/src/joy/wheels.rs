//! Known wheels, pedal sets, shifters and handbrakes by their USB ids: the
//! name the player reads, and whether reModel offers setup by itself.
//!
//! **An id is a name and no more.** It never says how strong a wheel is
//! (strong bases can pose as weaker ones), how far it is set to turn, or
//! which axis is the steering. So nothing here allows wheel force
//! (`wheel_force::device` has its own list and does not read this one) and
//! nothing here binds or scales anything: `turns` is the most a source
//! states, to read beside what was measured.
//!
//! Each row names where its id was found ([`Source`]), and each drive type
//! and turning range where that was. What no source gives is left out, or
//! [`Drive::Unknown`]. How to add a row: docs/wheel-recognition.md.
//!
//! The rows marked `Sdl` are taken from the wheel list of SDL's
//! `SDL_joystick.c` and **altered**: other names, other columns, other
//! order. This is not the original software. SDL's licence for them:
//!
//! > Copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>
//! >
//! > This software is provided 'as-is', without any express or implied
//! > warranty.  In no event will the authors be held liable for any damages
//! > arising from the use of this software.
//! >
//! > Permission is granted to anyone to use this software for any purpose,
//! > including commercial applications, and to alter it and redistribute it
//! > freely, subject to the following restrictions:
//! >
//! > 1. The origin of this software must not be misrepresented; you must not
//! >    claim that you wrote the original software. If you use this software
//! >    in a product, an acknowledgment in the product documentation would be
//! >    appreciated but is not required.
//! > 2. Altered source versions must be plainly marked as such, and must not be
//! >    misrepresented as being the original software.
//! > 3. This notice may not be removed or altered from any source distribution.
//!
//! The other sources were read for facts (an id and whose it is); none of
//! their tables or text is here.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wheel,
    Pedals,
    Shifter,
    Handbrake,
}

/// How the motor turns the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    Gear,
    Belt,
    BeltAndGear,
    Direct,
    /// No motor (pedals, shifters, handbrakes).
    None,
    /// No source says.
    Unknown,
}

/// Where a fact was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// SDL's wheel list (zlib; the notice above).
    Sdl,
    /// The Linux kernel's id tables and drivers: `drivers/hid`, and `xpad`
    /// for wheels made for the Xbox.
    Kernel,
    /// Drivers kept outside the kernel: berarma/new-lg4ff,
    /// Kimplul/hid-tmff2, gotzl/hid-fanatecff, JacKeTUs/simagic-ff.
    NewLg4ff,
    Tmff2,
    HidFanatec,
    SimagicFf,
    /// linux-usb.org's `usb.ids`.
    UsbIds,
    /// The dumps of real devices in SDL's `test/testevdev.c` (its own tests'
    /// data, not its wheel list).
    SdlDumps,
    /// gro-ove/actools, tools for a racing game.
    Actools,
    /// JacKeTUs/linux-steering-wheels: a list of wheels its owners tried.
    WheelList,
    /// A kernel log an owner posted (hid-tmff2 issue 181).
    KernelLog,
    /// The maker's own page or manual.
    Maker(&'static str),
    /// Shops or press: the maker's page could not be read.
    Shop(&'static str),
}

impl Source {
    /// A program works with the device by this id, rather than a list or a
    /// person naming it.
    pub fn in_use(self) -> bool {
        use Source::*;
        matches!(self, Sdl | Kernel | NewLg4ff | Tmff2 | HidFanatec | SimagicFf)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub usb: (u16, u16),
    pub kind: Kind,
    pub name: &'static str,
    /// Where the id was found.
    pub id_from: Source,
    pub drive: Drive,
    pub drive_from: Option<Source>,
    /// The most it turns, in degrees. Not what it is set to: that is
    /// measured.
    pub turns: Option<(u16, Source)>,
    /// The id it has only until its driver wakes it, when it goes away and
    /// comes back under another ([`PATIENCE`]).
    pub start_up: bool,
    /// The id is not surely its own (a chip maker's, a hobby or an invented
    /// vendor id, and only a list has it): good for a name, but reModel does
    /// not offer setup by itself.
    pub loose: bool,
}

/// How long a device with a start-up id is left before it is spoken of: its
/// driver may be about to change it.
pub const PATIENCE: Duration = Duration::from_secs(5);

impl Known {
    /// Offer to set it up as soon as it is there.
    pub fn offered(&self) -> bool {
        !self.loose
    }

    /// "Wheel · direct drive", for its card.
    pub fn kind_text(&self) -> &'static str {
        match (self.kind, self.drive) {
            (Kind::Wheel, Drive::Direct) => "Wheel · direct drive",
            (Kind::Wheel, Drive::Gear | Drive::Belt | Drive::BeltAndGear) => "Wheel · gear or belt drive",
            (Kind::Wheel, _) => "Wheel",
            (Kind::Pedals, _) => "Pedals",
            (Kind::Shifter, _) => "Shifter",
            (Kind::Handbrake, _) => "Handbrake",
        }
    }

    const fn drive(mut self, drive: Drive, from: Source) -> Known {
        self.drive = drive;
        self.drive_from = Some(from);
        self
    }
    const fn turns(mut self, degrees: u16, from: Source) -> Known {
        self.turns = Some((degrees, from));
        self
    }
    const fn start_up(mut self) -> Known {
        self.start_up = true;
        self
    }
    const fn loose(mut self) -> Known {
        self.loose = true;
        self
    }
}

const fn row(kind: Kind, drive: Drive, usb: (u16, u16), name: &'static str, id_from: Source) -> Known {
    Known { usb, kind, name, id_from, drive, drive_from: None, turns: None, start_up: false, loose: false }
}
const fn wheel(vendor: u16, product: u16, name: &'static str, from: Source) -> Known {
    row(Kind::Wheel, Drive::Unknown, (vendor, product), name, from)
}
const fn pedals(vendor: u16, product: u16, name: &'static str, from: Source) -> Known {
    row(Kind::Pedals, Drive::None, (vendor, product), name, from)
}
const fn handbrake(vendor: u16, product: u16, name: &'static str, from: Source) -> Known {
    row(Kind::Handbrake, Drive::None, (vendor, product), name, from)
}

/// What is known of a device by its ids.
pub fn known(usb: Option<(u16, u16)>) -> Option<&'static Known> {
    let usb = usb?;
    TABLE.iter().find(|k| k.usb == usb)
}

use Source::*;

// (Read in December 2026.)
const LOGI_G29: &str = "logitechg.com, G29 and G920 product page";
const LOGI_G923: &str = "support.logi.com, G923 specification";
const LOGI_PRO: &str = "logitechg.com, PRO Racing Wheel product page";
const TM_T150: &str = "thrustmaster.com, T150 product page";
const TM_T248: &str = "thrustmaster.com, T248 product page";
const FAN_V2: &str = "fanatec.com, ClubSport Wheel Base V2 manual";
const FAN_V25: &str = "fanatec.com, ClubSport Wheel Base V2.5 manual";
const FAN_DD: &str = "fanatec.com, Podium DD1 and DD2 product pages";
const FAN_CSL: &str = "fanatec.com, CSL DD product page";
const MOZA_GUIDE: &str = "mozaracing.com, DD wheels and wheelbases guide";
const MOZA_R3: &str = "mozaracing.com, R3 bundle page";
const MOZA_R5: &str = "mozaracing.com, R5 bundle page";
const MOZA_R9: &str = "mozaracing.com, R9 product page";
const SIMAGIC_EVO: &str = "simagic.com, Alpha EVO page";
const SIMUCUBE: &str = "simucube.com, Simucube 2 wheel bases page";
const ASETEK: &str = "Asetek SimSports press release, direct drive wheelbases";
const VRS: &str = "virtualracingschool.com, DirectForce Pro page";
const TURTLE: &str = "turtlebeach.com, VelocityOne Race product page";
const CAMMUS_C5: &str = "ocracing.com, Cammus C5";
const CAMMUS_C12: &str = "ocracing.com, Cammus C12";
const PXN_V10: &str = "microcenter.com, PXN V10";
const PXN_DD: &str = "shop listings of the V12, V12 Lite and VD6";
const HORI_SHOPS: &str = "shop listings of the Racing Wheel Overdrive";

#[rustfmt::skip] // One row a line, where it fits or not.
pub static TABLE: &[Known] = &[
    // Logitech.
    wheel(0x046d, 0xc24f, "Logitech G29", Sdl).drive(Drive::Gear, Maker(LOGI_G29)).turns(900, Kernel),
    // The switch at PS4.
    wheel(0x046d, 0xc260, "Logitech G29", Sdl).drive(Drive::Gear, Maker(LOGI_G29)),
    wheel(0x046d, 0xc261, "Logitech G920", Sdl).drive(Drive::Gear, Maker(LOGI_G29)).start_up(),
    wheel(0x046d, 0xc262, "Logitech G920", Sdl).drive(Drive::Gear, Maker(LOGI_G29)).turns(900, Maker(LOGI_G29)),
    wheel(0x046d, 0xc266, "Logitech G923", Sdl).turns(900, Maker(LOGI_G923)),
    // PS4 mode.
    wheel(0x046d, 0xc267, "Logitech G923", Sdl).turns(900, Maker(LOGI_G923)),
    wheel(0x046d, 0xc26d, "Logitech G923", Sdl).start_up(),
    wheel(0x046d, 0xc26e, "Logitech G923", Sdl).turns(900, Maker(LOGI_G923)),
    wheel(0x046d, 0xc268, "Logitech PRO wheel", Sdl).drive(Drive::Direct, Maker(LOGI_PRO)),
    // PS4 and PS5 mode.
    wheel(0x046d, 0xc269, "Logitech PRO wheel", Sdl).drive(Drive::Direct, Maker(LOGI_PRO)),
    wheel(0x046d, 0xc272, "Logitech PRO wheel", Sdl).drive(Drive::Direct, Maker(LOGI_PRO)),
    // Many models until their driver wakes them; for good on the Driving Force.
    wheel(0x046d, 0xc294, "Logitech wheel", Sdl).start_up(),
    wheel(0x046d, 0xc295, "Logitech Momo Force", Sdl).turns(270, Kernel),
    wheel(0x046d, 0xc298, "Logitech Driving Force Pro", Sdl).turns(900, Kernel),
    wheel(0x046d, 0xc299, "Logitech G25", Sdl).turns(900, Kernel),
    wheel(0x046d, 0xc29a, "Logitech Driving Force GT", Sdl).turns(900, Kernel),
    wheel(0x046d, 0xc29b, "Logitech G27", Sdl).turns(900, Kernel),
    wheel(0x046d, 0xc29c, "Logitech Speed Force Wireless", Kernel).turns(270, Kernel),
    wheel(0x046d, 0xca03, "Logitech Momo Racing", Sdl).turns(270, Kernel),
    wheel(0x046d, 0xca04, "Logitech Formula Vibration", Kernel),
    wheel(0x046d, 0xc291, "Logitech WingMan Formula Force", UsbIds),
    wheel(0x046d, 0xc293, "Logitech WingMan Formula Force GP", UsbIds).turns(180, NewLg4ff),
    wheel(0x046d, 0xcaa3, "Logitech DriveFX", Kernel),
    // Thrustmaster.
    // Every newer model until its driver wakes it.
    wheel(0x044f, 0xb65d, "Thrustmaster wheel", Sdl).start_up(),
    wheel(0x044f, 0xb664, "Thrustmaster TX", Sdl).start_up(),
    wheel(0x044f, 0xb691, "Thrustmaster TS-XW", Sdl).start_up(),
    wheel(0x044f, 0xb669, "Thrustmaster TX", Sdl).turns(900, Tmff2),
    wheel(0x044f, 0xb692, "Thrustmaster TS-XW", Sdl).turns(1080, Tmff2),
    wheel(0x044f, 0xb689, "Thrustmaster TS-PC Racer", Tmff2).turns(1080, Tmff2),
    wheel(0x044f, 0xb65e, "Thrustmaster T500 RS", Sdl),
    // The T300 RS and, by SDL's second entry, others.
    wheel(0x044f, 0xb66d, "Thrustmaster wheel in PS4 mode", Sdl),
    wheel(0x044f, 0xb66e, "Thrustmaster T300 RS", Sdl).turns(1080, Tmff2),
    // Advanced mode.
    wheel(0x044f, 0xb66f, "Thrustmaster T300 RS", Sdl).turns(1080, Tmff2),
    wheel(0x044f, 0xb677, "Thrustmaster T150", Sdl).drive(Drive::BeltAndGear, Maker(TM_T150)).turns(1080, Maker(TM_T150)),
    wheel(0x044f, 0xb67f, "Thrustmaster TMX", Sdl),
    wheel(0x044f, 0xb696, "Thrustmaster T248", Sdl).drive(Drive::BeltAndGear, Maker(TM_T248)).turns(900, Tmff2),
    // Its own name in one owner's log; no driver lists it yet.
    wheel(0x044f, 0xb69c, "Thrustmaster T128X", KernelLog),
    wheel(0x044f, 0xb655, "Thrustmaster FGT Rumble 3-in-1", Sdl),
    wheel(0x044f, 0xb651, "Thrustmaster FGT Rumble Force", Kernel),
    wheel(0x044f, 0xb653, "Thrustmaster RGT Clutch", Kernel),
    wheel(0x044f, 0xb654, "Thrustmaster FGT Force Feedback", Kernel),
    wheel(0x044f, 0xb65a, "Thrustmaster F430", Kernel),
    wheel(0x044f, 0xb605, "Thrustmaster NASCAR Pro FF2", Kernel),
    wheel(0x044f, 0xb603, "Thrustmaster force feedback wheel", UsbIds),
    wheel(0x044f, 0xb203, "Thrustmaster 360 Modena Pro", UsbIds),
    wheel(0x24c6, 0x5b00, "Thrustmaster Ferrari 458", Kernel),
    wheel(0x24c6, 0x5b03, "Thrustmaster Ferrari 458", Kernel),
    pedals(0x044f, 0xb371, "Thrustmaster T-LCM pedals", Tmff2),
    // Fanatec.
    wheel(0x0eb7, 0x0001, "Fanatec ClubSport V2", Sdl).drive(Drive::Belt, Maker(FAN_V2)).turns(900, Maker(FAN_V2)),
    wheel(0x0eb7, 0x0004, "Fanatec ClubSport V2.5", Sdl).drive(Drive::Belt, Maker(FAN_V25)).turns(900, Maker(FAN_V25)),
    wheel(0x0eb7, 0x038e, "Fanatec ClubSport V1", Sdl),
    // The PS4 base.
    wheel(0x0eb7, 0x0005, "Fanatec CSL Elite", Sdl).turns(1080, HidFanatec),
    wheel(0x0eb7, 0x0e03, "Fanatec CSL Elite", Sdl).turns(1080, HidFanatec),
    wheel(0x0eb7, 0x0006, "Fanatec Podium DD1", Sdl).drive(Drive::Direct, Maker(FAN_DD)).turns(2520, HidFanatec),
    wheel(0x0eb7, 0x0007, "Fanatec Podium DD2", Sdl).drive(Drive::Direct, Maker(FAN_DD)).turns(2520, HidFanatec),
    // CSL DD, GT DD Pro and ClubSport DD share it.
    wheel(0x0eb7, 0x0020, "Fanatec direct drive base", Sdl).drive(Drive::Direct, Maker(FAN_CSL)).turns(2520, HidFanatec),
    // CSR and CSR Elite.
    wheel(0x0eb7, 0x0011, "Fanatec CSR", Sdl).turns(900, HidFanatec),
    // Turbo, GT3 RS, Turbo S, GT3 V2 and GT2.
    wheel(0x0eb7, 0x0197, "Fanatec Porsche wheel", Sdl).turns(900, HidFanatec),
    pedals(0x0eb7, 0x183b, "Fanatec ClubSport Pedals V3", HidFanatec),
    pedals(0x0eb7, 0x6204, "Fanatec CSL Elite Pedals", HidFanatec),
    pedals(0x0eb7, 0x6205, "Fanatec CSL Pedals", HidFanatec),
    pedals(0x0eb7, 0x6206, "Fanatec CSL Elite Pedals V2", HidFanatec),
    handbrake(0x0eb7, 0x1a93, "Fanatec ClubSport Handbrake", SdlDumps),
    // Moza (each base has two ids).
    wheel(0x346e, 0x0000, "Moza R16 or R21", Sdl).drive(Drive::Direct, Maker(MOZA_GUIDE)),
    wheel(0x346e, 0x0010, "Moza R16 or R21", Kernel).drive(Drive::Direct, Maker(MOZA_GUIDE)),
    wheel(0x346e, 0x0002, "Moza R9", Sdl).drive(Drive::Direct, Maker(MOZA_R9)).turns(2700, Maker(MOZA_R9)),
    wheel(0x346e, 0x0012, "Moza R9", Kernel).drive(Drive::Direct, Maker(MOZA_R9)).turns(2700, Maker(MOZA_R9)),
    wheel(0x346e, 0x0004, "Moza R5", Sdl).drive(Drive::Direct, Maker(MOZA_R5)).turns(2700, Maker(MOZA_R5)),
    wheel(0x346e, 0x0014, "Moza R5", Kernel).drive(Drive::Direct, Maker(MOZA_R5)).turns(2700, Maker(MOZA_R5)),
    wheel(0x346e, 0x0005, "Moza R3", Sdl).drive(Drive::Direct, Maker(MOZA_R3)).turns(2700, Maker(MOZA_R3)),
    wheel(0x346e, 0x0015, "Moza R3", Kernel).drive(Drive::Direct, Maker(MOZA_R3)).turns(2700, Maker(MOZA_R3)),
    wheel(0x346e, 0x0006, "Moza R12", Sdl).drive(Drive::Direct, Maker(MOZA_GUIDE)),
    wheel(0x346e, 0x0016, "Moza R12", Kernel).drive(Drive::Direct, Maker(MOZA_GUIDE)),
    // Simagic.
    // M10, Alpha Mini, Alpha and Alpha U share it; of these the maker's page
    // calls the Alpha Mini direct drive.
    wheel(0x0483, 0x0522, "Simagic Alpha or M10", Sdl),
    wheel(0x3670, 0x0500, "Simagic Alpha EVO Sport", SimagicFf).drive(Drive::Direct, Maker(SIMAGIC_EVO)),
    wheel(0x3670, 0x0501, "Simagic Alpha EVO", SimagicFf).drive(Drive::Direct, Maker(SIMAGIC_EVO)),
    wheel(0x3670, 0x0502, "Simagic Alpha EVO Pro", SimagicFf).drive(Drive::Direct, Maker(SIMAGIC_EVO)),
    // Simucube (Granite Devices).
    wheel(0x16d0, 0x0d5a, "Simucube 1", Sdl),
    wheel(0x16d0, 0x0d5f, "Simucube 2 Ultimate", Sdl).drive(Drive::Direct, Maker(SIMUCUBE)),
    wheel(0x16d0, 0x0d60, "Simucube 2 Pro", Sdl).drive(Drive::Direct, Maker(SIMUCUBE)),
    wheel(0x16d0, 0x0d61, "Simucube 2 Sport", Sdl).drive(Drive::Direct, Maker(SIMUCUBE)),
    // Asetek SimSports.
    wheel(0x2433, 0xf300, "Asetek Invicta", Sdl).drive(Drive::Direct, Maker(ASETEK)),
    wheel(0x2433, 0xf301, "Asetek Forte", Sdl).drive(Drive::Direct, Maker(ASETEK)),
    wheel(0x2433, 0xf303, "Asetek La Prima", Sdl).drive(Drive::Direct, Maker(ASETEK)),
    wheel(0x2433, 0xf306, "Asetek Tony Kanaan", Sdl),
    // Cammus.
    wheel(0x3416, 0x0301, "Cammus C5", Sdl).drive(Drive::Direct, Shop(CAMMUS_C5)).turns(2520, Shop(CAMMUS_C5)),
    wheel(0x3416, 0x0302, "Cammus C12", Sdl).drive(Drive::Direct, Shop(CAMMUS_C12)).turns(2520, Shop(CAMMUS_C12)),
    // VRS.
    wheel(0x0483, 0xa355, "VRS DirectForce Pro", Sdl).drive(Drive::Direct, Maker(VRS)),
    wheel(0x0483, 0xa44c, "VRS R295", Kernel),
    pedals(0x0483, 0xa3be, "VRS DirectForce Pro pedals", SdlDumps),
    // PXN, Lite Star and their other names.
    // Also sold under other names (Superdrive SV-750, Genesis Seaborg 400).
    wheel(0x0079, 0x1864, "PXN V900", Sdl),
    wheel(0x11ff, 0x0511, "PXN V900", Sdl).start_up(),
    wheel(0x11ff, 0x3245, "PXN V10", Kernel).turns(900, Shop(PXN_V10)),
    wheel(0x11ff, 0x1212, "PXN V12", Kernel).drive(Drive::Direct, Shop(PXN_DD)),
    wheel(0x11ff, 0x1112, "PXN V12 Lite", Kernel).drive(Drive::Direct, Shop(PXN_DD)),
    wheel(0x11ff, 0x1211, "PXN V12 Lite", Kernel).drive(Drive::Direct, Shop(PXN_DD)),
    wheel(0x36e6, 0x400f, "PXN VD6", Sdl).drive(Drive::Direct, Shop(PXN_DD)),
    wheel(0x11ff, 0x2141, "Lite Star GT987", Kernel),
    // Hori.
    wheel(0x0f0d, 0x0151, "Hori Racing Wheel Overdrive", Kernel).turns(270, Shop(HORI_SHOPS)),
    wheel(0x0f0d, 0x0152, "Hori Racing Wheel Overdrive", Kernel).turns(270, Shop(HORI_SHOPS)),
    // Turtle Beach.
    wheel(0x10f5, 0x7077, "Turtle Beach VelocityOne Race", Kernel).drive(Drive::Direct, Maker(TURTLE)),
    // Other makers.
    wheel(0x045e, 0x02a2, "Xbox 360 Wireless Racing Wheel", Sdl),
    wheel(0x045e, 0x001a, "SideWinder Precision Racing Wheel", UsbIds),
    wheel(0x045e, 0x0034, "SideWinder Force Feedback Wheel", UsbIds),
    wheel(0x0738, 0x4503, "Mad Catz Racing Wheel", Kernel),
    wheel(0x0738, 0x4730, "Mad Catz MC2", UsbIds),
    wheel(0x06a3, 0x0501, "Saitek R100", UsbIds),
    wheel(0x06a3, 0x0506, "Saitek R220", UsbIds),
    wheel(0x06a3, 0x0805, "Saitek R440", UsbIds),
    wheel(0x06a3, 0xff04, "Saitek R440", UsbIds),
    wheel(0x1038, 0x1410, "SteelSeries SRW-S1", UsbIds),
    wheel(0x1fc9, 0x804c, "SimXperience AccuForce Pro", WheelList),
    wheel(0x0583, 0xa132, "Padix wireless wheelpad", Sdl),
    wheel(0x0583, 0xa133, "Padix wireless wheel", Sdl),
    wheel(0x0583, 0xa202, "Padix force feedback wheel", Sdl),
    wheel(0x0583, 0xb002, "Padix vibration wheel", Sdl),
    wheel(0x0583, 0xb005, "Padix wheel", Sdl),
    wheel(0x0583, 0xb008, "Padix wireless wheel", Sdl),
    wheel(0x0583, 0xb009, "Padix wheel", Sdl),
    wheel(0x0583, 0xb018, "Padix TW6 wheel", Sdl),
    pedals(0x30b7, 0x1003, "Heusinkveld Ultimate pedals", SdlDumps),
    // For Logitech's G25 pedals.
    pedals(0x1dd2, 0x100c, "Leo Bodnar adapter for G25 pedals", SdlDumps),
    // Built by their owners.
    wheel(0x1209, 0xffb0, "OpenFFBoard wheel", Sdl),
    wheel(0x045b, 0x59d7, "FFBeast wheel", Kernel),
    wheel(0xf055, 0x0ffb, "MMOS wheel", Actools).loose(),
];

#[cfg(test)]
mod tests;

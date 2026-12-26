//! The real [`Di`]: DirectInput 8 through the `windows` crate, one axis. Every
//! call here is made by the thread that opened the device. Written from
//! Microsoft's documentation and never run against a wheel.

use super::{Di, DiWheel, Hr, Shape, DI_MAX};
use crate::wheel_force::backend::Effect;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{Interface, BOOL, GUID};
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

/// The player's window, which the wheel is taken for.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn set_window(hwnd: isize) {
    WINDOW.store(hwnd, Ordering::SeqCst);
}

/// The size DirectInput wants of each structure.
fn size<T>() -> u32 {
    std::mem::size_of::<T>() as u32
}

/// A property's name as `SetProperty` takes it: not a GUID's address but its
/// number for an address (`MAKEDIPROP` in `dinput.h`), which the crate keeps
/// in the GUID's value.
fn prop(p: GUID) -> *const GUID {
    p.to_u128() as usize as *const GUID
}

fn header<T>(object: u32, how: u32) -> DIPROPHEADER {
    DIPROPHEADER { dwSize: size::<T>(), dwHeaderSize: size::<DIPROPHEADER>(), dwObj: object, dwHow: how }
}

fn hr(e: windows::core::Error) -> Hr {
    Hr(e.code().0 as u32)
}

/// COM on this thread for as long as the device is open. DirectInput8Create
/// does not ask for it, but it loads a wheel maker's effect driver, which is a
/// COM object; on a thread of our own, which pumps no messages, the
/// multithreaded apartment is the one that needs none. Balanced on drop, after
/// every interface is let go.
struct Com(bool);

impl Com {
    fn new() -> Com {
        // SAFETY: no reserved pointer; paired with CoUninitialize below.
        let r = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if r.is_err() {
            // (Already another kind on this thread: DirectInput is used as is.)
            super::log(&format!("CoInitializeEx failed with {}", Hr(r.0 as u32)));
        }
        Com(r.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: this thread initialised it.
            unsafe { CoUninitialize() };
        }
    }
}

/// The steering axis in our data format.
const AXIS_AT: u32 = 0;

pub struct Win {
    // (Dropped in this order: effects, device, DirectInput, COM.)
    effects: [Option<IDirectInputEffect>; 2],
    device: IDirectInputDevice8W,
    _input: IDirectInput8W,
    feedback: bool,
    /// The axis' range as set, or as the device keeps it.
    range: (i32, i32),
    _com: Com,
}

unsafe extern "system" fn found(device: *mut DIDEVICEINSTANCEW, list: *mut c_void) -> BOOL {
    // SAFETY: DirectInput passes a valid instance; `list` is the Vec below.
    unsafe {
        (*list.cast::<Vec<GUID>>()).push((*device).guidInstance);
    }
    BOOL(DIENUM_CONTINUE as i32)
}

fn vid_pid(device: &IDirectInputDevice8W) -> Option<(u16, u16)> {
    let mut p = DIPROPDWORD { diph: header::<DIPROPDWORD>(0, DIPH_DEVICE), dwData: 0 };
    // SAFETY: the header says what `p` is.
    unsafe { device.GetProperty(prop(DIPROP_VIDPID), (&raw mut p).cast()) }.ok()?;
    Some((p.dwData as u16, (p.dwData >> 16) as u16))
}

/// The one game controller with this vendor and product, set up to be taken
/// later: nothing is taken or written here.
pub fn open(usb: (u16, u16)) -> Result<DiWheel<Win>, String> {
    let window = WINDOW.load(Ordering::SeqCst);
    if window == 0 {
        return Err("reModel has no window to take the wheel for".into());
    }
    let said = |what: &str, e: windows::core::Error| {
        let why = format!("{what} failed with {}", hr(e));
        super::log(&why);
        why
    };
    // (Declared first, so it goes last on every way out.)
    let com = Com::new();
    let mut raw = std::ptr::null_mut();
    // SAFETY: our own module's handle; `raw` receives the interface asked for.
    let input = unsafe {
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        DirectInput8Create(HINSTANCE(module.cast()), 0x0800, &IDirectInput8W::IID, &mut raw, None)
            .map_err(|e| said("DirectInput8Create", e))?;
        IDirectInput8W::from_raw(raw)
    };
    let mut list = Vec::<GUID>::new();
    // SAFETY: the callback only pushes to `list`, during this call.
    unsafe { input.EnumDevices(DI8DEVCLASS_GAMECTRL, Some(found), (&raw mut list).cast(), DIEDFL_ATTACHEDONLY) }
        .map_err(|e| said("EnumDevices", e))?;
    let mut ours = Vec::new();
    for guid in &list {
        let mut device = None;
        // SAFETY: `device` receives the interface.
        match unsafe { input.CreateDevice(guid, &mut device, None) } {
            Ok(()) => ours.extend(device.filter(|d| vid_pid(d) == Some(usb))),
            Err(e) => {
                said("CreateDevice", e);
            }
        }
    }
    let (v, p) = usb;
    super::log(&format!("{} game controllers, {} of them {v:04x}:{p:04x}", list.len(), ours.len()));
    if ours.len() > 1 {
        return Err(crate::wheel_force::TWINS.into());
    }
    let device = ours.pop().ok_or_else(|| format!("DirectInput lists no {v:04x}:{p:04x}"))?;

    let mut caps = DIDEVCAPS { dwSize: size::<DIDEVCAPS>(), ..Default::default() };
    // SAFETY: `caps` says its size.
    unsafe { device.GetCapabilities(&mut caps) }.map_err(|e| said("GetCapabilities", e))?;
    let feedback = caps.dwFlags & DIDC_FORCEFEEDBACK != 0;
    super::log(&format!("force feedback listed: {}", if feedback { "yes" } else { "no" }));

    let mut object =
        DIOBJECTDATAFORMAT { pguid: &GUID_XAxis, dwOfs: AXIS_AT, dwType: DIDFT_AXIS | DIDFT_ANYINSTANCE, dwFlags: 0 };
    let mut format = DIDATAFORMAT {
        dwSize: size::<DIDATAFORMAT>(),
        dwObjSize: size::<DIOBJECTDATAFORMAT>(),
        dwFlags: DIDF_ABSAXIS,
        dwDataSize: size::<i32>(),
        dwNumObjs: 1,
        rgodf: &mut object,
    };
    // SAFETY: the format and its one object outlive the call.
    unsafe { device.SetDataFormat(&mut format) }.map_err(|e| said("SetDataFormat", e))?;
    // SAFETY: a window of this process.
    unsafe { device.SetCooperativeLevel(HWND(window as *mut c_void), DISCL_EXCLUSIVE | DISCL_FOREGROUND) }
        .map_err(|e| said("SetCooperativeLevel", e))?;

    let mut range = DIPROPRANGE { diph: header::<DIPROPRANGE>(AXIS_AT, DIPH_BYOFFSET), lMin: -DI_MAX, lMax: DI_MAX };
    // SAFETY: the header says what `range` is.
    unsafe {
        if let Err(e) = device.SetProperty(prop(DIPROP_RANGE), (&raw mut range).cast()) {
            said("setting the axis range", e);
        }
        // (Some devices keep their own.)
        device
            .GetProperty(prop(DIPROP_RANGE), (&raw mut range).cast())
            .map_err(|e| said("reading the axis range", e))?;
    }
    let range = (range.lMin, range.lMax);
    Ok(DiWheel::new(Win { effects: [None, None], device, _input: input, feedback, range, _com: com }))
}

fn guid(e: Effect) -> &'static GUID {
    match e {
        Effect::Constant => &GUID_ConstantForce,
        Effect::Spring => &GUID_Spring,
    }
}

/// The `DIEFFECT` of one axis, direction 0, full gain, no trigger or envelope.
fn with_effect<R>(shape: Shape, lease_us: u32, f: impl FnOnce(&mut DIEFFECT) -> R) -> R {
    let mut axes = [AXIS_AT];
    let mut direction = [0i32];
    let mut constant = DICONSTANTFORCE::default();
    let mut condition = DICONDITION::default();
    let (params, len): (*mut c_void, u32) = match shape {
        Shape::Constant(magnitude) => {
            constant.lMagnitude = magnitude;
            ((&raw mut constant).cast(), size::<DICONSTANTFORCE>())
        }
        Shape::Spring { coefficient, saturation } => {
            // (Centre and dead band stay 0; both sides the same.)
            condition.lPositiveCoefficient = coefficient;
            condition.lNegativeCoefficient = coefficient;
            condition.dwPositiveSaturation = saturation;
            condition.dwNegativeSaturation = saturation;
            ((&raw mut condition).cast(), size::<DICONDITION>())
        }
    };
    let mut effect = DIEFFECT {
        dwSize: size::<DIEFFECT>(),
        dwFlags: DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS,
        dwDuration: lease_us,
        dwSamplePeriod: 0,
        dwGain: DI_MAX as u32,
        dwTriggerButton: DIEB_NOTRIGGER,
        dwTriggerRepeatInterval: 0,
        cAxes: 1,
        rgdwAxes: axes.as_mut_ptr(),
        rglDirection: direction.as_mut_ptr(),
        lpEnvelope: std::ptr::null_mut(),
        cbTypeSpecificParams: len,
        lpvTypeSpecificParams: params,
        dwStartDelay: 0,
    };
    f(&mut effect)
}

/// An effect asked for that was never made.
const NOT_MADE: Hr = Hr(0x8007_0015);

fn slot(e: Effect) -> usize {
    super::slot(e)
}

impl Win {
    fn effect(&self, e: Effect) -> Result<&IDirectInputEffect, Hr> {
        self.effects[slot(e)].as_ref().ok_or(NOT_MADE)
    }

    fn autocentre_property(&self) -> DIPROPDWORD {
        DIPROPDWORD { diph: header::<DIPROPDWORD>(0, DIPH_DEVICE), dwData: DIPROPAUTOCENTER_OFF }
    }
}

// SAFETY of the calls below: the interfaces are live, and each pointer is to a
// local that says its own size and outlives the call.
impl Di for Win {
    fn offers(&mut self, e: Effect) -> bool {
        let mut info = DIEFFECTINFOW { dwSize: size::<DIEFFECTINFOW>(), ..Default::default() };
        self.feedback && unsafe { self.device.GetEffectInfo(&mut info, guid(e)) }.is_ok()
    }

    fn autocentre(&mut self) -> Result<bool, Hr> {
        let mut p = self.autocentre_property();
        unsafe { self.device.GetProperty(prop(DIPROP_AUTOCENTER), (&raw mut p).cast()) }.map_err(hr)?;
        Ok(p.dwData != DIPROPAUTOCENTER_OFF)
    }

    fn set_autocentre(&mut self, on: bool) -> Result<(), Hr> {
        let mut p = self.autocentre_property();
        p.dwData = if on { DIPROPAUTOCENTER_ON } else { DIPROPAUTOCENTER_OFF };
        unsafe { self.device.SetProperty(prop(DIPROP_AUTOCENTER), (&raw mut p).cast()) }.map_err(hr)
    }

    fn acquire(&mut self) -> Result<(), Hr> {
        unsafe { self.device.Acquire() }.map_err(hr)
    }

    fn unacquire(&mut self) -> Result<(), Hr> {
        unsafe { self.device.Unacquire() }.map_err(hr)
    }

    fn create(&mut self, e: Effect, s: Shape, lease_us: u32) -> Result<(), Hr> {
        let mut made = None;
        with_effect(s, lease_us, |effect| unsafe { self.device.CreateEffect(guid(e), effect, &mut made, None) })
            .map_err(hr)?;
        self.effects[slot(e)] = Some(made.ok_or(NOT_MADE)?);
        Ok(())
    }

    fn set(&mut self, e: Effect, s: Shape) -> Result<(), Hr> {
        let made = self.effect(e)?;
        // (Only the parameters: the length stays as made.)
        with_effect(s, super::LEASE_US, |effect| unsafe { made.SetParameters(effect, DIEP_TYPESPECIFICPARAMS) })
            .map_err(hr)
    }

    fn start(&mut self, e: Effect) -> Result<(), Hr> {
        unsafe { self.effect(e)?.Start(1, 0) }.map_err(hr)
    }

    fn stop(&mut self, e: Effect) -> Result<(), Hr> {
        unsafe { self.effect(e)?.Stop() }.map_err(hr)
    }

    fn unload(&mut self, e: Effect) -> Result<(), Hr> {
        let made = self.effects[slot(e)].take().ok_or(NOT_MADE)?;
        unsafe { made.Unload() }.map_err(hr)
    }

    fn stop_all(&mut self) -> Result<(), Hr> {
        unsafe { self.device.SendForceFeedbackCommand(DISFFC_STOPALL) }.map_err(hr)
    }

    fn state(&mut self) -> Result<u32, Hr> {
        let mut flags = 0u32;
        unsafe { self.device.GetForceFeedbackState(&mut flags) }.map_err(hr)?;
        Ok(flags)
    }

    fn gain(&mut self) -> Result<u32, Hr> {
        let mut p = DIPROPDWORD { diph: header::<DIPROPDWORD>(0, DIPH_DEVICE), dwData: 0 };
        unsafe { self.device.GetProperty(prop(DIPROP_FFGAIN), (&raw mut p).cast()) }.map_err(hr)?;
        Ok(p.dwData)
    }

    fn status(&mut self, e: Effect) -> Result<u32, Hr> {
        let mut flags = 0u32;
        unsafe { self.effect(e)?.GetEffectStatus(&mut flags) }.map_err(hr)?;
        Ok(flags)
    }

    fn position(&mut self) -> Result<f32, Hr> {
        let mut x = 0i32;
        unsafe {
            self.device.Poll().map_err(hr)?;
            self.device.GetDeviceState(size::<i32>(), (&raw mut x).cast()).map_err(hr)?;
        }
        let (min, max) = self.range;
        let span = (i64::from(max) - i64::from(min)).max(1) as f32;
        Ok(((i64::from(x) - i64::from(min)) as f32 / span) * 2.0 - 1.0)
    }
}

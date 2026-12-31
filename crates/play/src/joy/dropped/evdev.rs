//! Reading one device on Linux.

use super::{in_range, Reader, ABS, KEY};
use ::evdev::{Device, EventType};
use std::collections::HashMap;
use std::io;
use std::path::Path;

struct Evdev {
    device: Device,
    ranges: HashMap<u16, (i32, i32)>,
}

pub fn open(path: &Path) -> io::Result<Box<dyn Reader>> {
    let device = Device::open(path)?;
    device.set_nonblocking(true)?;
    let ranges = device.get_absinfo()?.map(|(code, i)| (code.0, (i.minimum(), i.maximum()))).collect();
    Ok(Box::new(Evdev { device, ranges }))
}

impl Reader for Evdev {
    fn read(&mut self) -> io::Result<Vec<(u32, f32)>> {
        let mut out = Vec::new();
        loop {
            let events = match self.device.fetch_events() {
                Ok(events) => events,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(out),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            for e in events {
                let code = u32::from(e.code());
                match e.event_type() {
                    // (2: a key that repeats.)
                    EventType::KEY if e.value() < 2 => out.push((KEY << 16 | code, e.value() as f32)),
                    EventType::ABSOLUTE => {
                        let Some(&(min, max)) = self.ranges.get(&e.code()) else { continue };
                        out.push((ABS << 16 | code, in_range(min, max, e.value())));
                    }
                    _ => {}
                }
            }
        }
    }
}

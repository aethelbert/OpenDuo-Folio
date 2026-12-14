// SPDX-License-Identifier: GPL-3.0-or-later
//! The door PipeWire comes in by: `ladspa_descriptor()` and what it points to (ladspa.h 1.1).

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::ptr::null_mut;

use crate::chain::{Controls, Profile};

const INPUT: c_int = 1;
const OUTPUT: c_int = 2;
const CONTROL: c_int = 4;
const AUDIO: c_int = 8;
const BOUNDED: c_int = 1 | 2;
/// The default is half of the way up (`DEFAULT_MIDDLE`), three quarters of it (`DEFAULT_HIGH`).
const DEFAULT_MIDDLE: c_int = 0xc0;
const DEFAULT_HIGH: c_int = 0x100;
/// It can run in a realtime thread.
const HARD_RT_CAPABLE: c_int = 4;

#[repr(C)]
struct Hint {
    descriptor: c_int,
    lower: f32,
    upper: f32,
}

type Handle = *mut c_void;

#[repr(C)]
pub struct Descriptor {
    unique_id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    port_count: c_ulong,
    port_descriptors: *const c_int,
    port_names: *const *const c_char,
    port_range_hints: *const Hint,
    implementation_data: *mut c_void,
    instantiate: Option<extern "C" fn(*const Descriptor, c_ulong) -> Handle>,
    connect_port: Option<unsafe extern "C" fn(Handle, c_ulong, *mut f32)>,
    activate: Option<unsafe extern "C" fn(Handle)>,
    run: Option<unsafe extern "C" fn(Handle, c_ulong)>,
    run_adding: Option<unsafe extern "C" fn(Handle, c_ulong)>,
    set_run_adding_gain: Option<unsafe extern "C" fn(Handle, f32)>,
    deactivate: Option<unsafe extern "C" fn(Handle)>,
    cleanup: Option<unsafe extern "C" fn(Handle)>,
}

// SAFETY: it and all it points to are constants nobody writes.
unsafe impl Sync for Descriptor {}

#[repr(transparent)]
struct Names([*const c_char; PORTS]);
// SAFETY: likewise.
unsafe impl Sync for Names {}

const PORTS: usize = 6;
static PORT_KINDS: [c_int; PORTS] =
    [INPUT | AUDIO, INPUT | AUDIO, OUTPUT | AUDIO, OUTPUT | AUDIO, INPUT | CONTROL, INPUT | CONTROL];
static PORT_NAMES: Names = Names([
    c"In L".as_ptr(),
    c"In R".as_ptr(),
    c"Out L".as_ptr(),
    c"Out R".as_ptr(),
    c"Drive".as_ptr(),
    c"Bass".as_ptr(),
]);
const NONE: Hint = Hint { descriptor: 0, lower: 0.0, upper: 0.0 };
static PORT_HINTS: [Hint; PORTS] = [
    NONE,
    NONE,
    NONE,
    NONE,
    Hint { descriptor: BOUNDED | DEFAULT_HIGH, lower: 0.0, upper: Controls::MOST.drive as f32 },
    Hint { descriptor: BOUNDED | DEFAULT_MIDDLE, lower: 0.0, upper: Controls::MOST.bass as f32 },
];

const LABEL: &CStr = c"duo2_speakers";

static DESCRIPTOR: Descriptor = Descriptor {
    unique_id: 0x0d02,
    label: LABEL.as_ptr(),
    properties: HARD_RT_CAPABLE,
    name: c"Surface Duo 2 speakers".as_ptr(),
    maker: c"OpenDuo".as_ptr(),
    copyright: c"GPL-3.0-or-later".as_ptr(),
    port_count: PORTS as c_ulong,
    port_descriptors: PORT_KINDS.as_ptr(),
    port_names: PORT_NAMES.0.as_ptr(),
    port_range_hints: PORT_HINTS.as_ptr(),
    implementation_data: null_mut(),
    instantiate: Some(instantiate),
    connect_port: Some(connect_port),
    activate: Some(activate),
    run: Some(run),
    run_adding: None,
    set_run_adding_gain: None,
    deactivate: None,
    cleanup: Some(cleanup),
};

struct Plugin {
    rate: f64,
    profile: Profile,
    ports: [*mut f32; PORTS],
}

extern "C" fn instantiate(_: *const Descriptor, rate: c_ulong) -> Handle {
    let rate = rate as f64;
    Box::into_raw(Box::new(Plugin { rate, profile: Profile::new(rate), ports: [null_mut(); PORTS] })).cast()
}

/// # Safety
/// `handle` is one of [`instantiate`]'s, `data` what the host keeps for that port.
unsafe extern "C" fn connect_port(handle: Handle, port: c_ulong, data: *mut f32) {
    if let Some(p) = unsafe { &mut *handle.cast::<Plugin>() }.ports.get_mut(port as usize) {
        *p = data;
    }
}

/// # Safety
/// `handle` is one of [`instantiate`]'s.
unsafe extern "C" fn activate(handle: Handle) {
    let plugin = unsafe { &mut *handle.cast::<Plugin>() };
    plugin.profile = Profile::new(plugin.rate);
}

/// # Safety
/// `handle` is one of [`instantiate`]'s; the ports connected hold `count` samples (a control's: one).
unsafe extern "C" fn run(handle: Handle, count: c_ulong) {
    let Plugin { profile, ports, .. } = unsafe { &mut *handle.cast::<Plugin>() };
    let [in_l, in_r, out_l, out_r, drive, bass] = *ports;
    let sound = |p: *mut f32, i: usize| if p.is_null() { 0.0 } else { unsafe { *p.add(i) } };
    let set = |p: *mut f32, or: f64| if p.is_null() { or } else { f64::from(unsafe { *p }) };
    let usual = Controls::default();
    let controls = Controls { drive: set(drive, usual.drive), bass: set(bass, usual.bass) };
    profile.play(
        count as usize,
        controls,
        |i| [sound(in_l, i), sound(in_r, i)],
        |i, y| {
            for (p, v) in [(out_l, y[0]), (out_r, y[1])] {
                if !p.is_null() {
                    unsafe { *p.add(i) = v };
                }
            }
        },
    );
}

/// # Safety
/// `handle` is one of [`instantiate`]'s, and not used again.
unsafe extern "C" fn cleanup(handle: Handle) {
    drop(unsafe { Box::from_raw(handle.cast::<Plugin>()) });
}

/// The plugins in this file: one.
#[no_mangle]
pub extern "C" fn ladspa_descriptor(index: c_ulong) -> *const Descriptor {
    if index == 0 {
        &DESCRIPTOR
    } else {
        std::ptr::null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_can_play_through_it_in_place() {
        // what a host does, over the pointers it gets
        let d = unsafe { &*ladspa_descriptor(0) };
        assert!(ladspa_descriptor(1).is_null());
        assert_eq!(unsafe { CStr::from_ptr(d.label) }, LABEL);
        let h = d.instantiate.map(|f| f(d, 48000)).unwrap_or(null_mut());
        let mut left: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
        let (mut right, before) = (left.clone(), left.clone());
        let (mut drive, mut bass) = (3.0f32, 1.0f32);
        unsafe {
            let connect = d.connect_port.unwrap_or_else(|| panic!("no connect_port"));
            for (port, data) in [
                (0, left.as_mut_ptr()),
                (1, right.as_mut_ptr()),
                (2, left.as_mut_ptr()),
                (3, right.as_mut_ptr()),
                (4, &raw mut drive),
                (5, &raw mut bass),
                (99, null_mut()),
            ] {
                connect(h, port, data);
            }
            d.activate.iter().for_each(|f| f(h));
            d.run.iter().for_each(|f| f(h, 4800));
            d.cleanup.iter().for_each(|f| f(h));
        }
        assert_ne!(left, before);
        assert_eq!(left, right);
        assert!(left.iter().all(|v| v.is_finite() && v.abs() < 1.0));
    }

    #[test]
    fn the_defaults_the_host_works_out_are_the_profiles() {
        let usual = Controls::default();
        // DEFAULT_HIGH: 1/4 the lower bound, 3/4 the upper; DEFAULT_MIDDLE: halfway
        assert_eq!(f64::from(PORT_HINTS[4].upper) * 0.75, usual.drive);
        assert_eq!(f64::from(PORT_HINTS[5].upper) * 0.5, usual.bass);
    }

    #[test]
    fn the_phones_settings_are_the_profiles() {
        let Controls { drive, bass } = Controls::default();
        let set = format!("control = {{ \"Drive\" = {drive:.1} \"Bass\" = {bass:.1} }}");
        assert!(include_str!("../dist/50-duo2-speakers.conf").contains(&set), "no {set}");
    }
}

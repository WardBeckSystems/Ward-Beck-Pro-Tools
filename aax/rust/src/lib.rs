// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
//! One Ward-Beck module (chosen by cargo feature) behind the C ABI in `../src/wbs_aax.h`.
//!
//! The parameters are the module plugin's own nih-plug parameters (names, ranges, steps, text), so the AAX build
//! and the VST3 / CLAP build agree. Pro Tools owns the values: each one arrives normalised (0 … 1) through
//! `wbs_aax_set`, is kept in an atomic, and is turned into the module's `Settings` with the plugin's
//! `settings_from()` before every block. The DSP is the module crate's framework-free `dsp`.

use nih_plug::params::internals::ParamPtr;
use nih_plug::prelude::Params;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

/// What a module supplies.
pub trait Module: 'static {
    type P: Params + Default + 'static;
    type D: Send + 'static;
    /// Full name, short name (≤ 4 for small displays), AAX effect id, product id (four characters), category
    /// (1 EQ, 2 dynamics).
    const NAME: &'static str;
    const SHORT: &'static str;
    const EFFECT_ID: &'static str;
    const PRODUCT: [u8; 4];
    const CATEGORY: u32;
    fn dsp(rate: f32) -> Self::D;
    fn run(d: &mut Self::D, v: &dyn Fn(&str) -> f32, chans: &mut [&mut [f32]]);
}

macro_rules! module {
    ($feat:literal, $ty:ident, $krate:ident, $params:ident, $dsp:ident, $name:literal, $short:literal, $prod:literal, $cat:literal) => {
        #[cfg(feature = $feat)]
        pub struct $ty;
        #[cfg(feature = $feat)]
        impl Module for $ty {
            type P = $krate::$params;
            type D = $krate::dsp::$dsp;
            const NAME: &'static str = $name;
            const SHORT: &'static str = $short;
            const EFFECT_ID: &'static str = concat!("ca.ward-beck.aax.", $feat);
            const PRODUCT: [u8; 4] = *$prod;
            const CATEGORY: u32 = $cat;
            fn dsp(rate: f32) -> Self::D {
                $krate::dsp::$dsp::new(rate)
            }
            fn run(d: &mut Self::D, v: &dyn Fn(&str) -> f32, chans: &mut [&mut [f32]]) {
                d.set($krate::$params::settings_from(v));
                d.process(chans);
            }
        }
        #[cfg(feature = $feat)]
        pub type M = $ty;
    };
}

module!("m404", M404, wbs_m404, Params404, M404, "WBS M404 Hi-Lo Pass Equalizer", "M404", b"M404", 1);
module!("m462", M462, wbs_m462, Params462, M462, "WBS M462 Equalizer", "M462", b"M462", 1);
module!("m462a", M462A, wbs_m462a, Params462A, M462A, "WBS M462A Equalizer", "462A", b"462A", 1);
module!("m462b", M462B, wbs_m462b, Params462B, M462B, "WBS M462B Parametric EQ", "462B", b"462B", 1);
module!("m464", M464, wbs_m464, Params464, M464, "WBS M464 Hi Pass Lo Pass Filter", "M464", b"M464", 1);
module!("m466", M466, wbs_m466, M466Params, M466, "WBS M466 Compressor - Limiter", "M466", b"M466", 2);
module!("m467", M467, wbs_m467, M467Params, M467, "WBS M467 Noise Gate", "M467", b"M467", 2);

struct Param {
    id: CString,
    name: CString,
    ptr: ParamPtr,
}

struct Meta {
    _params: &'static <M as Module>::P,
    list: Vec<Param>,
    name: CString,
    short: CString,
    effect_id: CString,
}

// The parameter objects are only read (metadata, text conversion): safe to share.
unsafe impl Sync for Meta {}
unsafe impl Send for Meta {}

fn meta() -> &'static Meta {
    static META: OnceLock<Meta> = OnceLock::new();
    META.get_or_init(|| {
        let params: &'static <M as Module>::P = Box::leak(Box::new(<M as Module>::P::default()));
        let list = params
            .param_map()
            .into_iter()
            .map(|(id, ptr, _)| Param {
                id: CString::new(id).unwrap(),
                name: CString::new(unsafe { ptr.name() }).unwrap(),
                ptr,
            })
            .collect();
        Meta {
            _params: params,
            list,
            name: CString::new(M::NAME).unwrap(),
            short: CString::new(M::SHORT).unwrap(),
            effect_id: CString::new(M::EFFECT_ID).unwrap(),
        }
    })
}

/// One plug-in instance: the DSP and the normalised value of every parameter.
pub struct Instance {
    dsp: <M as Module>::D,
    norm: Vec<AtomicU32>,
}

impl Instance {
    fn new(rate: f32) -> Self {
        let m = meta();
        Instance {
            dsp: M::dsp(rate),
            norm: m.list.iter().map(|p| AtomicU32::new(unsafe { p.ptr.default_normalized_value() }.to_bits())).collect(),
        }
    }

    /// Plain value of parameter `id` (bool 0 / 1, int and enum as their index).
    fn plain(&self, id: &str) -> f32 {
        let m = meta();
        match m.list.iter().position(|p| p.id.as_bytes() == id.as_bytes()) {
            Some(i) => unsafe { m.list[i].ptr.preview_plain(f32::from_bits(self.norm[i].load(Ordering::Relaxed))) },
            None => 0.0,
        }
    }
}

fn param(i: u32) -> Option<&'static Param> {
    meta().list.get(i as usize)
}

#[no_mangle]
pub extern "C" fn wbs_aax_name() -> *const c_char {
    meta().name.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_short_name() -> *const c_char {
    meta().short.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_effect_id() -> *const c_char {
    meta().effect_id.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_product_id() -> u32 {
    u32::from_be_bytes(M::PRODUCT)
}
#[no_mangle]
pub extern "C" fn wbs_aax_category() -> u32 {
    M::CATEGORY
}
#[no_mangle]
pub extern "C" fn wbs_aax_param_count() -> u32 {
    meta().list.len() as u32
}
#[no_mangle]
pub extern "C" fn wbs_aax_param_id(i: u32) -> *const c_char {
    param(i).map_or(std::ptr::null(), |p| p.id.as_ptr())
}
#[no_mangle]
pub extern "C" fn wbs_aax_param_name(i: u32) -> *const c_char {
    param(i).map_or(std::ptr::null(), |p| p.name.as_ptr())
}
/// Number of steps of a stepped parameter (a switch with n positions has n - 1 steps), 0 for a continuous one.
#[no_mangle]
pub extern "C" fn wbs_aax_param_steps(i: u32) -> u32 {
    param(i).and_then(|p| unsafe { p.ptr.step_count() }).unwrap_or(0) as u32
}
#[no_mangle]
pub extern "C" fn wbs_aax_param_default(i: u32) -> f32 {
    param(i).map_or(0.0, |p| unsafe { p.ptr.default_normalized_value() })
}
/// The value's text with its unit into `buf` (NUL-terminated, at most `len` bytes); returns the length written.
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_param_text(i: u32, norm: f32, buf: *mut c_char, len: u32) -> u32 {
    let (Some(p), false) = (param(i), buf.is_null() || len == 0) else { return 0 };
    let s = p.ptr.normalized_value_to_string(norm.clamp(0.0, 1.0), true);
    let b = s.as_bytes();
    let n = b.len().min(len as usize - 1);
    std::ptr::copy_nonoverlapping(b.as_ptr() as *const c_char, buf, n);
    *buf.add(n) = 0;
    n as u32
}
/// Text typed by the user → normalised value; false if it cannot be read.
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_param_parse(i: u32, text: *const c_char, out: *mut f32) -> bool {
    let (Some(p), false) = (param(i), text.is_null() || out.is_null()) else { return false };
    match CStr::from_ptr(text).to_str().ok().and_then(|t| p.ptr.string_to_normalized_value(t)) {
        Some(v) => {
            *out = v;
            true
        }
        None => false,
    }
}
#[no_mangle]
pub extern "C" fn wbs_aax_new(sample_rate: f32) -> *mut c_void {
    Box::into_raw(Box::new(Instance::new(sample_rate))) as *mut c_void
}
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_free(inst: *mut c_void) {
    if !inst.is_null() {
        drop(Box::from_raw(inst as *mut Instance));
    }
}
/// Parameter `i` to normalised value `norm` (any thread).
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_set(inst: *mut c_void, i: u32, norm: f32) {
    if let Some(inst) = (inst as *const Instance).as_ref() {
        if let Some(a) = inst.norm.get(i as usize) {
            a.store(norm.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
}
/// One block: `ins` copied to `outs`, then processed in place. Mono or stereo (`nch` 1 or 2).
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_process(inst: *mut c_void, ins: *const *const f32, outs: *const *mut f32, nch: u32, n: u32) {
    let Some(inst) = (inst as *mut Instance).as_mut() else { return };
    if outs.is_null() || n == 0 || nch == 0 {
        return;
    }
    let n = n as usize;
    for ch in 0..nch.min(2) as usize {
        let (i, o) = (if ins.is_null() { std::ptr::null() } else { *ins.add(ch) }, *outs.add(ch));
        if !i.is_null() && !o.is_null() && i != o as *const f32 {
            std::ptr::copy_nonoverlapping(i, o, n);
        }
    }
    let inst_ref: &Instance = &*(inst as *const Instance);
    let v = |id: &str| inst_ref.plain(id);
    let dsp = &mut (*(inst as *mut Instance)).dsp;
    let o0 = std::slice::from_raw_parts_mut(*outs, n);
    if nch >= 2 {
        let o1 = std::slice::from_raw_parts_mut(*outs.add(1), n);
        M::run(dsp, &v, &mut [o0, o1]);
    } else {
        M::run(dsp, &v, &mut [o0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_text_and_processing() {
        assert!(wbs_aax_param_count() > 0);
        for i in 0..wbs_aax_param_count() {
            let mut buf = [0 as c_char; 64];
            let n = unsafe { wbs_aax_param_text(i, wbs_aax_param_default(i), buf.as_mut_ptr(), 64) };
            assert!(n > 0, "param {i} has text");
        }
        let inst = wbs_aax_new(48000.0);
        let mut l = vec![0.25f32; 256];
        let mut r = vec![-0.25f32; 256];
        let ins = [l.as_ptr(), r.as_ptr()];
        let outs = [l.as_mut_ptr(), r.as_mut_ptr()];
        unsafe { wbs_aax_process(inst, ins.as_ptr(), outs.as_ptr(), 2, 256) };
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
        unsafe { wbs_aax_free(inst) };
    }
}

// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
//! One Ward-Beck module (chosen by cargo feature) behind the C ABI (Application Binary Interface) in
//! `../src/wbs_aax.h`.
//!
//! The parameters are the module plugin's own nih-plug parameters (names, ranges, steps, text), so the AAX (Avid
//! Audio eXtension) build and the VST3 (Virtual Studio Technology 3) / CLAP (CLever Audio Plug-in) build agree. Pro
//! Tools owns the values: each one arrives normalised (0 … 1) through `wbs_aax_set`, is kept in an atomic, and is
//! turned into the module's `Settings` with the plugin's `settings_from()` before every block. The DSP (Digital
//! Signal Processing) is the module crate's framework-free `dsp`.
//!
//! Each instance checks in with the Audio Tap on this computer while it lives, as the VST3 and CLAP plug-ins do
//! (wbs_panel::CheckIn: POST /api/daw every 30 seconds, from a thread of its own), so that the XTM (Ward-Beck XTM
//! console) lists it.

use nih_plug::params::internals::ParamPtr;
use nih_plug::prelude::Params;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

/// What a module supplies.
pub trait Module: 'static {
    type Parameters: Params + Default + 'static;
    type Processor: Send + 'static;
    /// Full name, short name (≤ 4 for small displays), AAX effect id, product id (four characters), category
    /// (1 equaliser, 2 dynamics).
    const NAME: &'static str;
    const SHORT: &'static str;
    const EFFECT_ID: &'static str;
    const PRODUCT: [u8; 4];
    const CATEGORY: u32;
    /// The model number and the name that the check-in gives, the same as the module's VST3 / CLAP plug-in gives.
    const MODEL: &'static str;
    const TITLE: &'static str;
    fn processor(sample_rate: f32) -> Self::Processor;
    fn run(processor: &mut Self::Processor, value: &dyn Fn(&str) -> f32, channels: &mut [&mut [f32]]);
}

macro_rules! module {
    ($feature:literal, $marker:ident, $module_crate:ident, $parameters:ident, $processor:ident, $title:literal, $short:literal, $product:literal, $category:literal) => {
        #[cfg(feature = $feature)]
        pub struct $marker;
        #[cfg(feature = $feature)]
        impl Module for $marker {
            type Parameters = $module_crate::$parameters;
            type Processor = $module_crate::dsp::$processor;
            const NAME: &'static str = concat!("WBS ", stringify!($marker), " ", $title);
            const SHORT: &'static str = $short;
            const EFFECT_ID: &'static str = concat!("ca.ward-beck.aax.", $feature);
            const PRODUCT: [u8; 4] = *$product;
            const CATEGORY: u32 = $category;
            const MODEL: &'static str = stringify!($marker);
            const TITLE: &'static str = $title;
            fn processor(sample_rate: f32) -> Self::Processor {
                $module_crate::dsp::$processor::new(sample_rate)
            }
            fn run(processor: &mut Self::Processor, value: &dyn Fn(&str) -> f32, channels: &mut [&mut [f32]]) {
                processor.set($module_crate::$parameters::settings_from(value));
                processor.process(channels);
            }
        }
        #[cfg(feature = $feature)]
        pub type Selected = $marker;
    };
}

module!("m404", M404, wbs_m404, Params404, M404, "Hi-Lo Pass Equalizer", "M404", b"M404", 1);
module!("m462", M462, wbs_m462, Params462, M462, "Equalizer", "M462", b"M462", 1);
module!("m462a", M462A, wbs_m462a, Params462A, M462A, "Equalizer", "462A", b"462A", 1);
module!("m462b", M462B, wbs_m462b, Params462B, M462B, "Parametric EQ", "462B", b"462B", 1);
module!("m464", M464, wbs_m464, Params464, M464, "Hi Pass Lo Pass Filter", "M464", b"M464", 1);
module!("m466", M466, wbs_m466, M466Params, M466, "Compressor - Limiter", "M466", b"M466", 2);
module!("m467", M467, wbs_m467, M467Params, M467, "Noise Gate", "M467", b"M467", 2);

struct Parameter {
    id: CString,
    name: CString,
    pointer: ParamPtr,
}

struct Description {
    _parameters: &'static <Selected as Module>::Parameters,
    list: Vec<Parameter>,
    name: CString,
    short: CString,
    effect_id: CString,
}

// The parameter objects are only read (metadata, text conversion): safe to share.
unsafe impl Sync for Description {}
unsafe impl Send for Description {}

fn description() -> &'static Description {
    static DESCRIPTION: OnceLock<Description> = OnceLock::new();
    DESCRIPTION.get_or_init(|| {
        let parameters: &'static <Selected as Module>::Parameters = Box::leak(Box::new(<Selected as Module>::Parameters::default()));
        let list = parameters
            .param_map()
            .into_iter()
            .map(|(id, pointer, _)| Parameter {
                id: CString::new(id).unwrap(),
                name: CString::new(unsafe { pointer.name() }).unwrap(),
                pointer,
            })
            .collect();
        Description {
            _parameters: parameters,
            list,
            name: CString::new(Selected::NAME).unwrap(),
            short: CString::new(Selected::SHORT).unwrap(),
            effect_id: CString::new(Selected::EFFECT_ID).unwrap(),
        }
    })
}

/// One plug-in instance: the DSP, the normalised value of every parameter and its check-in with the Audio Tap.
pub struct Instance {
    processor: <Selected as Module>::Processor,
    normalised: Vec<AtomicU32>,
    /// Stops when the instance is freed. None in the tests of the DSP: they must not reach a running Tap.
    check_in: Option<wbs_panel::CheckIn>,
}

impl Instance {
    fn new(sample_rate: f32) -> Self {
        Instance {
            processor: Selected::processor(sample_rate),
            normalised: description().list.iter().map(|parameter| AtomicU32::new(unsafe { parameter.pointer.default_normalized_value() }.to_bits())).collect(),
            check_in: None,
        }
    }

    /// Plain value of parameter `id` (boolean 0 / 1, integer and enumeration as their index).
    fn plain(&self, id: &str) -> f32 {
        let list = &description().list;
        match list.iter().position(|parameter| parameter.id.as_bytes() == id.as_bytes()) {
            Some(index) => unsafe { list[index].pointer.preview_plain(f32::from_bits(self.normalised[index].load(Ordering::Relaxed))) },
            None => 0.0,
        }
    }
}

fn parameter_at(index: u32) -> Option<&'static Parameter> {
    description().list.get(index as usize)
}

#[no_mangle]
pub extern "C" fn wbs_aax_name() -> *const c_char {
    description().name.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_short_name() -> *const c_char {
    description().short.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_effect_id() -> *const c_char {
    description().effect_id.as_ptr()
}
#[no_mangle]
pub extern "C" fn wbs_aax_product_id() -> u32 {
    u32::from_be_bytes(Selected::PRODUCT)
}
#[no_mangle]
pub extern "C" fn wbs_aax_category() -> u32 {
    Selected::CATEGORY
}
#[no_mangle]
pub extern "C" fn wbs_aax_parameter_count() -> u32 {
    description().list.len() as u32
}
#[no_mangle]
pub extern "C" fn wbs_aax_parameter_id(index: u32) -> *const c_char {
    parameter_at(index).map_or(std::ptr::null(), |parameter| parameter.id.as_ptr())
}
#[no_mangle]
pub extern "C" fn wbs_aax_parameter_name(index: u32) -> *const c_char {
    parameter_at(index).map_or(std::ptr::null(), |parameter| parameter.name.as_ptr())
}
/// Number of steps of a stepped parameter (a switch with n positions has n - 1 steps), 0 for a continuous one.
#[no_mangle]
pub extern "C" fn wbs_aax_parameter_steps(index: u32) -> u32 {
    parameter_at(index).and_then(|parameter| unsafe { parameter.pointer.step_count() }).unwrap_or(0) as u32
}
#[no_mangle]
pub extern "C" fn wbs_aax_parameter_default(index: u32) -> f32 {
    parameter_at(index).map_or(0.0, |parameter| unsafe { parameter.pointer.default_normalized_value() })
}
/// The value's text with its unit into `buffer` (NUL-terminated, at most `length` bytes); returns the length written.
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_parameter_text(index: u32, normalised: f32, buffer: *mut c_char, length: u32) -> u32 {
    let (Some(parameter), false) = (parameter_at(index), buffer.is_null() || length == 0) else { return 0 };
    let text = parameter.pointer.normalized_value_to_string(normalised.clamp(0.0, 1.0), true);
    let bytes = text.as_bytes();
    let count = bytes.len().min(length as usize - 1);
    std::ptr::copy_nonoverlapping(bytes.as_ptr() as *const c_char, buffer, count);
    *buffer.add(count) = 0;
    count as u32
}
/// Text typed by the user → normalised value; false if it cannot be read.
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_parameter_parse(index: u32, text: *const c_char, out: *mut f32) -> bool {
    let (Some(parameter), false) = (parameter_at(index), text.is_null() || out.is_null()) else { return false };
    match CStr::from_ptr(text).to_str().ok().and_then(|typed| parameter.pointer.string_to_normalized_value(typed)) {
        Some(value) => {
            *out = value;
            true
        }
        None => false,
    }
}
/// Makes an instance and starts its check-in. Called when the host initialises the effect, never on the audio thread.
#[no_mangle]
pub extern "C" fn wbs_aax_new(sample_rate: f32) -> *mut c_void {
    let mut instance = Instance::new(sample_rate);
    instance.check_in = Some(wbs_panel::CheckIn::start(Selected::MODEL, Selected::TITLE, "AAX", env!("CARGO_PKG_VERSION")));
    Box::into_raw(Box::new(instance)) as *mut c_void
}
/// Frees an instance; its check-in thread stops and is joined first.
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_free(instance: *mut c_void) {
    if !instance.is_null() {
        drop(Box::from_raw(instance as *mut Instance));
    }
}
/// Parameter `index` to the `normalised` value (any thread).
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_set(instance: *mut c_void, index: u32, normalised: f32) {
    if let Some(instance) = (instance as *const Instance).as_ref() {
        if let Some(slot) = instance.normalised.get(index as usize) {
            slot.store(normalised.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
}
/// One block: `inputs` copied to `outputs`, then processed in place. Mono or stereo (`channel_count` 1 or 2).
#[no_mangle]
pub unsafe extern "C" fn wbs_aax_process(instance: *mut c_void, inputs: *const *const f32, outputs: *const *mut f32, channel_count: u32, frames: u32) {
    let Some(state) = (instance as *mut Instance).as_mut() else { return };
    if outputs.is_null() || frames == 0 || channel_count == 0 {
        return;
    }
    let frames = frames as usize;
    for channel in 0..channel_count.min(2) as usize {
        let (input, output) = (if inputs.is_null() { std::ptr::null() } else { *inputs.add(channel) }, *outputs.add(channel));
        if !input.is_null() && !output.is_null() && input != output as *const f32 {
            std::ptr::copy_nonoverlapping(input, output, frames);
        }
    }
    let shared: &Instance = &*(state as *const Instance);
    let value = |id: &str| shared.plain(id);
    let processor = &mut (*(state as *mut Instance)).processor;
    let left = std::slice::from_raw_parts_mut(*outputs, frames);
    if channel_count >= 2 {
        let right = std::slice::from_raw_parts_mut(*outputs.add(1), frames);
        Selected::run(processor, &value, &mut [left, right]);
    } else {
        Selected::run(processor, &value, &mut [left]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn parameters_text_and_processing() {
        assert!(wbs_aax_parameter_count() > 0);
        for index in 0..wbs_aax_parameter_count() {
            let mut buffer = [0 as c_char; 64];
            let written = unsafe { wbs_aax_parameter_text(index, wbs_aax_parameter_default(index), buffer.as_mut_ptr(), 64) };
            assert!(written > 0, "parameter {index} has text");
        }
        // no check-in: see Instance::check_in
        let instance = Box::into_raw(Box::new(Instance::new(48000.0))) as *mut c_void;
        let mut left = vec![0.25f32; 256];
        let mut right = vec![-0.25f32; 256];
        let inputs = [left.as_ptr(), right.as_ptr()];
        let outputs = [left.as_mut_ptr(), right.as_mut_ptr()];
        unsafe { wbs_aax_process(instance, inputs.as_ptr(), outputs.as_ptr(), 2, 256) };
        assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
        unsafe { wbs_aax_free(instance) };
    }

    /// Takes the Tap's own port, so it runs only where no Tap does, and it can never reach one:
    /// `cargo test --features m466 -- --ignored`
    #[test]
    #[ignore = "needs port 8467 free (no Audio Tap on this computer)"]
    fn an_instance_checks_in_as_aax() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", wbs_panel::check_in::TAP_PORT)).expect("port 8467 is taken: stop, do not reach a running Tap");
        let instance = wbs_aax_new(48000.0);
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let mut received = Vec::new();
        let mut chunk = [0u8; 1024];
        while !received.ends_with(b"}") {
            let length = stream.read(&mut chunk).unwrap();
            assert!(length > 0, "the request ended early");
            received.extend_from_slice(&chunk[..length]);
        }
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
        let request = String::from_utf8_lossy(&received);
        assert!(request.starts_with("POST /api/daw HTTP/1.1\r\n"), "{request}");
        for field in [format!("\"model\":\"{}\"", Selected::MODEL), format!("\"name\":\"{}\"", Selected::TITLE.to_uppercase()), "\"format\":\"AAX\"".to_string(), format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"))] {
            assert!(request.contains(&field), "{field} in {request}");
        }
        println!("{request}");
        unsafe { wbs_aax_free(instance) };
    }
}

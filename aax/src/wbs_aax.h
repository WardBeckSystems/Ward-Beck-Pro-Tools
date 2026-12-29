// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
// The C ABI (Application Binary Interface) of one Ward-Beck module (rust/src/lib.rs, built with --features <module>).
#pragma once
#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

const char* wbs_aax_name(void);
const char* wbs_aax_short_name(void);
const char* wbs_aax_effect_id(void);
uint32_t wbs_aax_product_id(void);
/// 1 equaliser, 2 dynamics
uint32_t wbs_aax_category(void);

uint32_t wbs_aax_parameter_count(void);
const char* wbs_aax_parameter_id(uint32_t index);
const char* wbs_aax_parameter_name(uint32_t index);
/// steps of a switch (positions - 1); 0 = continuous
uint32_t wbs_aax_parameter_steps(uint32_t index);
float wbs_aax_parameter_default(uint32_t index);
uint32_t wbs_aax_parameter_text(uint32_t index, float normalised, char* buffer, uint32_t length);
bool wbs_aax_parameter_parse(uint32_t index, const char* text, float* out);

/// One instance; it checks in with the Audio Tap on this computer until it is freed.
void* wbs_aax_new(float sample_rate);
void wbs_aax_free(void* instance);
void wbs_aax_set(void* instance, uint32_t index, float normalised);
void wbs_aax_process(void* instance, const float* const* inputs, float* const* outputs, uint32_t channel_count, uint32_t frames);

#ifdef __cplusplus
}
#endif

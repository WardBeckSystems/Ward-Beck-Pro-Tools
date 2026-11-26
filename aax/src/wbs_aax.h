// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
// The C ABI of one Ward-Beck module (rust/src/lib.rs, built with --features <module>).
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
/// 1 EQ, 2 dynamics
uint32_t wbs_aax_category(void);

uint32_t wbs_aax_param_count(void);
const char* wbs_aax_param_id(uint32_t i);
const char* wbs_aax_param_name(uint32_t i);
/// steps of a switch (positions - 1); 0 = continuous
uint32_t wbs_aax_param_steps(uint32_t i);
float wbs_aax_param_default(uint32_t i);
uint32_t wbs_aax_param_text(uint32_t i, float norm, char* buf, uint32_t len);
bool wbs_aax_param_parse(uint32_t i, const char* text, float* out);

void* wbs_aax_new(float sample_rate);
void wbs_aax_free(void* inst);
void wbs_aax_set(void* inst, uint32_t i, float norm);
void wbs_aax_process(void* inst, const float* const* ins, float* const* outs, uint32_t nch, uint32_t n);

#ifdef __cplusplus
}
#endif

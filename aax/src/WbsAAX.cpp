// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
//
// One AAX (Avid Audio eXtension) Native plug-in for any Ward-Beck module. Everything module-specific (name, ids, parameters, the
// text of their values, the DSP (Digital Signal Processing)) comes from the module's Rust library through wbs_aax.h; this file is the same
// for every module. AAX_CMonolithicParameters: the parameters object owns the DSP and renders the audio.
//
// Parameters are published as normalised floats (0 … 1, linear taper): stepped ones as discrete with the
// switch's number of positions. Their text is the module plugin's own (the same as in the VST3 (Virtual Studio Technology 3) / CLAP (CLever Audio Plug-in)).

#include "wbs_aax.h"

#include "AAX_CMonolithicParameters.h"
#include "AAX_CLinearTaperDelegate.h"
#include "AAX_CBinaryTaperDelegate.h"
#include "AAX_CBinaryDisplayDelegate.h"
#include "AAX_IDisplayDelegate.h"
#include "AAX_ICollection.h"
#include "AAX_IEffectDescriptor.h"
#include "AAX_IPropertyMap.h"
#include "AAX_IController.h"
#include "AAX_CString.h"
#include "AAX_Errors.h"
#include "AAX_Exception.h"

#include <atomic>
#include <cstring>
#include <vector>

namespace {

// AAX ids. The manufacturer id is Ward-Beck's; each module library supplies its product id.
constexpr AAX_CTypeID manufacturerId = 'WBSy';
constexpr AAX_CTypeID nativeMonoId = 'WNmo';
constexpr AAX_CTypeID nativeStereoId = 'WNst';

/// Text of a value from the module (and back), for one parameter.
class WbsDisplay final : public AAX_IDisplayDelegate<float> {
public:
    explicit WbsDisplay(uint32_t index) : parameterIndex_(index) {}
    AAX_IDisplayDelegate<float>* Clone() const AAX_OVERRIDE { return new WbsDisplay(*this); }
    bool ValueToString(float value, AAX_CString* out) const AAX_OVERRIDE { return ValueToString(value, 63, out); }
    bool ValueToString(float value, int32_t maximumCharacters, AAX_CString* out) const AAX_OVERRIDE
    {
        char buffer[64] = {0};
        const uint32_t length = static_cast<uint32_t>(maximumCharacters > 0 && maximumCharacters < 63 ? maximumCharacters + 1 : 64);
        wbs_aax_parameter_text(parameterIndex_, value, buffer, length);
        out->Set(buffer);
        return true;
    }
    bool StringToValue(const AAX_CString& text, float* value) const AAX_OVERRIDE
    {
        return wbs_aax_parameter_parse(parameterIndex_, text.Get(), value);
    }

private:
    uint32_t parameterIndex_;
};

class WbsParameters final : public AAX_CMonolithicParameters {
public:
    static AAX_CEffectParameters* AAX_CALLBACK Create() { return new WbsParameters(); }

    ~WbsParameters() AAX_OVERRIDE
    {
        if (instance_) wbs_aax_free(instance_);
    }

    AAX_Result EffectInit() AAX_OVERRIDE
    {
        // Master bypass (the host's bypass button)
        {
            AAX_IParameter* parameter = new AAX_CParameter<bool>(cDefaultMasterBypassID, AAX_CString("Master Bypass"), false,
                                                         AAX_CBinaryTaperDelegate<bool>(),
                                                         AAX_CBinaryDisplayDelegate<bool>("bypass", "on"), true);
            parameter->SetNumberOfSteps(2);
            parameter->SetType(AAX_eParameterType_Discrete);
            mParameterManager.AddParameter(parameter);
        }
        const uint32_t count = wbs_aax_parameter_count();
        parameterIds_.clear();
        for (uint32_t index = 0; index < count; ++index) {
            const char* id = wbs_aax_parameter_id(index);
            parameterIds_.push_back(id);
            const uint32_t steps = wbs_aax_parameter_steps(index);
            AAX_IParameter* parameter = new AAX_CParameter<float>(id, AAX_CString(wbs_aax_parameter_name(index)), wbs_aax_parameter_default(index),
                                                          AAX_CLinearTaperDelegate<float>(0.f, 1.f), WbsDisplay(index), true);
            if (steps > 0) {
                parameter->SetNumberOfSteps(steps + 1);
                parameter->SetType(AAX_eParameterType_Discrete);
            } else {
                parameter->SetNumberOfSteps(128);
                parameter->SetType(AAX_eParameterType_Continuous);
            }
            mParameterManager.AddParameter(parameter);
        }
        AAX_CSampleRate rate = 48000.f;
        if (Controller()) Controller()->GetSampleRate(&rate);
        instance_ = wbs_aax_new(static_cast<float>(rate));
        for (uint32_t index = 0; index < count; ++index) wbs_aax_set(instance_, index, wbs_aax_parameter_default(index));
        return AAX_SUCCESS;
    }

    AAX_Result UpdateParameterNormalizedValue(AAX_CParamID id, double value, AAX_EUpdateSource source) AAX_OVERRIDE
    {
        const AAX_Result result = AAX_CMonolithicParameters::UpdateParameterNormalizedValue(id, value, source);
        if (result != AAX_SUCCESS) return result;
        if (std::strcmp(id, cDefaultMasterBypassID) == 0) {
            bypass_.store(value >= 0.5, std::memory_order_relaxed);
        } else if (instance_) {
            for (uint32_t index = 0; index < parameterIds_.size(); ++index) {
                if (std::strcmp(id, parameterIds_[index]) == 0) {
                    wbs_aax_set(instance_, index, static_cast<float>(value));
                    break;
                }
            }
        }
        return result;
    }

    void RenderAudio(AAX_SInstrumentRenderInfo* io, const TParamValPair* /*synced*/[], int32_t /*nSynced*/) AAX_OVERRIDE
    {
        const int32_t frames = *io->mNumSamples;
        AAX_EStemFormat stem = AAX_eStemFormat_None;
        Controller()->GetOutputStemFormat(&stem);
        const int32_t channelCount = AAX_STEM_FORMAT_CHANNEL_COUNT(stem);
        if (bypass_.load(std::memory_order_relaxed) || !instance_) {
            for (int32_t channel = 0; channel < channelCount; ++channel)
                if (io->mAudioInputs[channel] != io->mAudioOutputs[channel])
                    std::memcpy(io->mAudioOutputs[channel], io->mAudioInputs[channel], sizeof(float) * frames);
            return;
        }
        wbs_aax_process(instance_, io->mAudioInputs, io->mAudioOutputs, static_cast<uint32_t>(channelCount), static_cast<uint32_t>(frames));
    }

private:
    void* instance_ = nullptr;
    std::vector<const char*> parameterIds_;
    std::atomic<bool> bypass_{false};
};

} // namespace

AAX_Result GetEffectDescriptions(AAX_ICollection* collection)
{
    AAX_CheckedResult checked;
    AAX_IEffectDescriptor* const descriptor = collection->NewDescriptor();
    if (!descriptor) return AAX_ERROR_NULL_OBJECT;

    checked = descriptor->AddName(wbs_aax_name());
    checked = descriptor->AddName(wbs_aax_short_name());
    checked = descriptor->AddCategory(wbs_aax_category() == 2 ? AAX_ePlugInCategory_Dynamics : AAX_ePlugInCategory_EQ);

    AAX_SInstrumentSetupInfo setup;
    setup.mManufacturerID = manufacturerId;
    setup.mProductID = wbs_aax_product_id();
    setup.mCanBypass = true;
    setup.mNeedsInputMIDI = false;
    setup.mMultiMonoSupport = false;
    setup.mInputStemFormat = AAX_eStemFormat_Mono;
    setup.mOutputStemFormat = AAX_eStemFormat_Mono;
    setup.mPluginID = nativeMonoId;
    checked = AAX_CMonolithicParameters::StaticDescribe(descriptor, setup);
    setup.mInputStemFormat = AAX_eStemFormat_Stereo;
    setup.mOutputStemFormat = AAX_eStemFormat_Stereo;
    setup.mPluginID = nativeStereoId;
    checked = AAX_CMonolithicParameters::StaticDescribe(descriptor, setup);

    checked = descriptor->AddProcPtr(reinterpret_cast<void*>(WbsParameters::Create), kAAX_ProcPtrID_Create_EffectParameters);
    checked = collection->AddEffect(wbs_aax_effect_id(), descriptor);
    checked = collection->SetManufacturerName("Ward-Beck Systems");
    checked = collection->AddPackageName(wbs_aax_name());
    checked = collection->AddPackageName(wbs_aax_short_name());
    checked = collection->SetPackageVersion(1);
    return checked;
}

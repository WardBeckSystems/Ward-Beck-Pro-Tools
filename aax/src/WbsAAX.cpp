// Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
//
// One AAX Native plug-in for any Ward-Beck module. Everything module-specific (name, ids, parameters, the
// text of their values, the DSP) comes from the module's Rust library through wbs_aax.h; this file is the same
// for every module. AAX_CMonolithicParameters: the parameters object owns the DSP and renders the audio.
//
// Parameters are published as normalised floats (0 … 1, linear taper): stepped ones as discrete with the
// switch's number of positions. Their text is the module plugin's own (the same as in the VST3 / CLAP).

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
constexpr AAX_CTypeID kManufacturer = 'WBSy';
constexpr AAX_CTypeID kNativeMono = 'WNmo';
constexpr AAX_CTypeID kNativeStereo = 'WNst';

/// Text of a value from the module (and back), for one parameter.
class WbsDisplay final : public AAX_IDisplayDelegate<float> {
public:
    explicit WbsDisplay(uint32_t index) : mIndex(index) {}
    AAX_IDisplayDelegate<float>* Clone() const AAX_OVERRIDE { return new WbsDisplay(*this); }
    bool ValueToString(float value, AAX_CString* out) const AAX_OVERRIDE { return ValueToString(value, 63, out); }
    bool ValueToString(float value, int32_t maxChars, AAX_CString* out) const AAX_OVERRIDE
    {
        char buf[64] = {0};
        const uint32_t len = static_cast<uint32_t>(maxChars > 0 && maxChars < 63 ? maxChars + 1 : 64);
        wbs_aax_param_text(mIndex, value, buf, len);
        out->Set(buf);
        return true;
    }
    bool StringToValue(const AAX_CString& text, float* value) const AAX_OVERRIDE
    {
        return wbs_aax_param_parse(mIndex, text.Get(), value);
    }

private:
    uint32_t mIndex;
};

class WbsParameters final : public AAX_CMonolithicParameters {
public:
    static AAX_CEffectParameters* AAX_CALLBACK Create() { return new WbsParameters(); }

    ~WbsParameters() AAX_OVERRIDE
    {
        if (mInstance) wbs_aax_free(mInstance);
    }

    AAX_Result EffectInit() AAX_OVERRIDE
    {
        // Master bypass (the host's bypass button)
        {
            AAX_IParameter* p = new AAX_CParameter<bool>(cDefaultMasterBypassID, AAX_CString("Master Bypass"), false,
                                                         AAX_CBinaryTaperDelegate<bool>(),
                                                         AAX_CBinaryDisplayDelegate<bool>("bypass", "on"), true);
            p->SetNumberOfSteps(2);
            p->SetType(AAX_eParameterType_Discrete);
            mParameterManager.AddParameter(p);
        }
        const uint32_t count = wbs_aax_param_count();
        mIds.clear();
        for (uint32_t i = 0; i < count; ++i) {
            const char* id = wbs_aax_param_id(i);
            mIds.push_back(id);
            const uint32_t steps = wbs_aax_param_steps(i);
            AAX_IParameter* p = new AAX_CParameter<float>(id, AAX_CString(wbs_aax_param_name(i)), wbs_aax_param_default(i),
                                                          AAX_CLinearTaperDelegate<float>(0.f, 1.f), WbsDisplay(i), true);
            if (steps > 0) {
                p->SetNumberOfSteps(steps + 1);
                p->SetType(AAX_eParameterType_Discrete);
            } else {
                p->SetNumberOfSteps(128);
                p->SetType(AAX_eParameterType_Continuous);
            }
            mParameterManager.AddParameter(p);
        }
        AAX_CSampleRate rate = 48000.f;
        if (Controller()) Controller()->GetSampleRate(&rate);
        mInstance = wbs_aax_new(static_cast<float>(rate));
        for (uint32_t i = 0; i < count; ++i) wbs_aax_set(mInstance, i, wbs_aax_param_default(i));
        return AAX_SUCCESS;
    }

    AAX_Result UpdateParameterNormalizedValue(AAX_CParamID id, double value, AAX_EUpdateSource source) AAX_OVERRIDE
    {
        const AAX_Result r = AAX_CMonolithicParameters::UpdateParameterNormalizedValue(id, value, source);
        if (r != AAX_SUCCESS) return r;
        if (std::strcmp(id, cDefaultMasterBypassID) == 0) {
            mBypass.store(value >= 0.5, std::memory_order_relaxed);
        } else if (mInstance) {
            for (uint32_t i = 0; i < mIds.size(); ++i) {
                if (std::strcmp(id, mIds[i]) == 0) {
                    wbs_aax_set(mInstance, i, static_cast<float>(value));
                    break;
                }
            }
        }
        return r;
    }

    void RenderAudio(AAX_SInstrumentRenderInfo* io, const TParamValPair* /*synced*/[], int32_t /*nSynced*/) AAX_OVERRIDE
    {
        const int32_t n = *io->mNumSamples;
        AAX_EStemFormat stem = AAX_eStemFormat_None;
        Controller()->GetOutputStemFormat(&stem);
        const int32_t nch = AAX_STEM_FORMAT_CHANNEL_COUNT(stem);
        if (mBypass.load(std::memory_order_relaxed) || !mInstance) {
            for (int32_t ch = 0; ch < nch; ++ch)
                if (io->mAudioInputs[ch] != io->mAudioOutputs[ch])
                    std::memcpy(io->mAudioOutputs[ch], io->mAudioInputs[ch], sizeof(float) * n);
            return;
        }
        wbs_aax_process(mInstance, io->mAudioInputs, io->mAudioOutputs, static_cast<uint32_t>(nch), static_cast<uint32_t>(n));
    }

private:
    void* mInstance = nullptr;
    std::vector<const char*> mIds;
    std::atomic<bool> mBypass{false};
};

} // namespace

AAX_Result GetEffectDescriptions(AAX_ICollection* collection)
{
    AAX_CheckedResult err;
    AAX_IEffectDescriptor* const d = collection->NewDescriptor();
    if (!d) return AAX_ERROR_NULL_OBJECT;

    err = d->AddName(wbs_aax_name());
    err = d->AddName(wbs_aax_short_name());
    err = d->AddCategory(wbs_aax_category() == 2 ? AAX_ePlugInCategory_Dynamics : AAX_ePlugInCategory_EQ);

    AAX_SInstrumentSetupInfo setup;
    setup.mManufacturerID = kManufacturer;
    setup.mProductID = wbs_aax_product_id();
    setup.mCanBypass = true;
    setup.mNeedsInputMIDI = false;
    setup.mMultiMonoSupport = false;
    setup.mInputStemFormat = AAX_eStemFormat_Mono;
    setup.mOutputStemFormat = AAX_eStemFormat_Mono;
    setup.mPluginID = kNativeMono;
    err = AAX_CMonolithicParameters::StaticDescribe(d, setup);
    setup.mInputStemFormat = AAX_eStemFormat_Stereo;
    setup.mOutputStemFormat = AAX_eStemFormat_Stereo;
    setup.mPluginID = kNativeStereo;
    err = AAX_CMonolithicParameters::StaticDescribe(d, setup);

    err = d->AddProcPtr(reinterpret_cast<void*>(WbsParameters::Create), kAAX_ProcPtrID_Create_EffectParameters);
    err = collection->AddEffect(wbs_aax_effect_id(), d);
    err = collection->SetManufacturerName("Ward-Beck Systems");
    err = collection->AddPackageName(wbs_aax_name());
    err = collection->AddPackageName(wbs_aax_short_name());
    err = collection->SetPackageVersion(1);
    return err;
}

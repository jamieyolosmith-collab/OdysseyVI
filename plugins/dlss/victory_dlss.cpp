// OdysseyVI 1.1: the DLSS Super Resolution plugin the engine loads by `VICTORY_DLSS_PLUGIN`
// (crates/victory-gpu/src/dlss.rs, interface 1). It is the only code that calls NVIDIA's NGX SDK;
// the engine passes the title's FidelityFX upscale dispatch through these five functions. Built
// against NVIDIA's public DLSS SDK (github.com/NVIDIA/DLSS, its licence beside the DLLs) by
// scripts/build-dlss.cmd; nvngx_dlss.dll is NVIDIA's own signed feature DLL, loaded by NGX from the
// folders the engine names (this plugin's own first).
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d12.h>
#include <stdint.h>
#include <mutex>

#include "nvsdk_ngx.h"
#include "nvsdk_ngx_helpers.h"
#include "nvsdk_ngx_helpers_d3d.h"

// The engine's structures (dlss.rs: Init, Create, Evaluate), field for field.
struct Init {
    ID3D12Device* device;
    const wchar_t* data_path;
    const wchar_t* const* folders;
    uint32_t folder_count;
    void (*log)(const char*);
};

struct Create {
    uint32_t width;
    uint32_t height;
    uint32_t out_width;
    uint32_t out_height;
    int32_t quality;
    int32_t flags;
    uint32_t preset;
};

struct Evaluate {
    ID3D12Resource* colour;
    ID3D12Resource* depth;
    ID3D12Resource* motion;
    ID3D12Resource* exposure;
    ID3D12Resource* output;
    uint32_t width;
    uint32_t height;
    float jitter[2];
    float motion_scale[2];
    float pre_exposure;
    uint32_t reset;
};

static void (*g_log)(const char*) = nullptr;
static NVSDK_NGX_Parameter* g_params = nullptr;
// NGX's parameter block is shared by every feature: one call at a time.
static std::mutex g_lock;

static void say(const char* text) {
    if (g_log) g_log(text);
}

static void NVSDK_CONV ngx_log(const char* message, NVSDK_NGX_Logging_Level, NVSDK_NGX_Feature) {
    say(message);
}

extern "C" __declspec(dllexport) uint32_t victory_dlss_version() { return 1; }

extern "C" __declspec(dllexport) uint32_t victory_dlss_init(const Init* init) {
    if (!init || !init->device) return NVSDK_NGX_Result_FAIL_InvalidParameter;
    g_log = init->log;
    NVSDK_NGX_FeatureCommonInfo info = {};
    info.PathListInfo.Path = init->folders;
    info.PathListInfo.Length = init->folder_count;
    info.LoggingInfo.LoggingCallback = g_log ? ngx_log : nullptr;
    info.LoggingInfo.MinimumLoggingLevel = NVSDK_NGX_LOGGING_LEVEL_ON;
    info.LoggingInfo.DisableOtherLoggingSinks = g_log != nullptr;
    // A project id of our own (any GUID) with the custom engine type, as the SDK asks of
    // applications NVIDIA has not given an id.
    NVSDK_NGX_Result r = NVSDK_NGX_D3D12_Init_with_ProjectID(
        "6f1d6c3e-4b0a-4a5e-9a3c-0d5e9d7b1c2a", NVSDK_NGX_ENGINE_TYPE_CUSTOM, "1.1",
        init->data_path, init->device, &info);
    if (NVSDK_NGX_FAILED(r)) {
        say("NGX did not start on this device");
        return r;
    }
    r = NVSDK_NGX_D3D12_GetCapabilityParameters(&g_params);
    if (NVSDK_NGX_FAILED(r) || !g_params) {
        say("NGX gave no capability parameters");
        return NVSDK_NGX_FAILED(r) ? r : NVSDK_NGX_Result_Fail;
    }
    int available = 0;
    NVSDK_NGX_Parameter_GetI(g_params, NVSDK_NGX_Parameter_SuperSampling_Available, &available);
    if (!available) {
        int driver = 0;
        NVSDK_NGX_Parameter_GetI(g_params, NVSDK_NGX_Parameter_SuperSampling_NeedsUpdatedDriver, &driver);
        say(driver ? "DLSS needs a newer NVIDIA driver" : "DLSS is not available on this card");
        return NVSDK_NGX_Result_FAIL_FeatureNotSupported;
    }
    say("DLSS Super Resolution is available");
    return NVSDK_NGX_Result_Success;
}

extern "C" __declspec(dllexport) uint32_t victory_dlss_create(void* list, const Create* c, void** out) {
    if (!g_params || !list || !c || !out) return NVSDK_NGX_Result_FAIL_InvalidParameter;
    std::lock_guard<std::mutex> hold(g_lock);
    if (c->preset != 0) {
        const char* names[] = {
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_DLAA,
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_Quality,
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_Balanced,
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_Performance,
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_UltraPerformance,
            NVSDK_NGX_Parameter_DLSS_Hint_Render_Preset_UltraQuality,
        };
        for (const char* name : names) NVSDK_NGX_Parameter_SetUI(g_params, name, c->preset);
    }
    NVSDK_NGX_DLSS_Create_Params p = {};
    p.Feature.InWidth = c->width;
    p.Feature.InHeight = c->height;
    p.Feature.InTargetWidth = c->out_width;
    p.Feature.InTargetHeight = c->out_height;
    p.Feature.InPerfQualityValue = (NVSDK_NGX_PerfQuality_Value)c->quality;
    p.InFeatureCreateFlags = c->flags;
    p.InEnableOutputSubrects = false;
    NVSDK_NGX_Handle* handle = nullptr;
    NVSDK_NGX_Result r = NGX_D3D12_CREATE_DLSS_EXT((ID3D12GraphicsCommandList*)list, 1, 1, &handle, g_params, &p);
    *out = handle;
    return r;
}

extern "C" __declspec(dllexport) uint32_t victory_dlss_evaluate(void* list, void* handle, const Evaluate* e) {
    if (!g_params || !list || !handle || !e) return NVSDK_NGX_Result_FAIL_InvalidParameter;
    std::lock_guard<std::mutex> hold(g_lock);
    NVSDK_NGX_D3D12_DLSS_Eval_Params p = {};
    p.Feature.pInColor = e->colour;
    p.Feature.pInOutput = e->output;
    p.pInDepth = e->depth;
    p.pInMotionVectors = e->motion;
    p.pInExposureTexture = e->exposure;
    p.InJitterOffsetX = e->jitter[0];
    p.InJitterOffsetY = e->jitter[1];
    p.InRenderSubrectDimensions.Width = e->width;
    p.InRenderSubrectDimensions.Height = e->height;
    p.InReset = e->reset ? 1 : 0;
    p.InMVScaleX = e->motion_scale[0];
    p.InMVScaleY = e->motion_scale[1];
    p.InPreExposure = e->pre_exposure;
    p.InExposureScale = 1.0f;
    return NGX_D3D12_EVALUATE_DLSS_EXT((ID3D12GraphicsCommandList*)list, (NVSDK_NGX_Handle*)handle, g_params, &p);
}

extern "C" __declspec(dllexport) uint32_t victory_dlss_release(void* handle) {
    if (!handle) return NVSDK_NGX_Result_Success;
    std::lock_guard<std::mutex> hold(g_lock);
    return NVSDK_NGX_D3D12_ReleaseFeature((NVSDK_NGX_Handle*)handle);
}

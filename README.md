# Ward-Beck Pro Tools

The Ward-Beck module plugins for Pro Tools: free, nothing locked (no licence key, no iLok, no activation; PACE signs
only). This repository is the Ward-Beck code. The Avid SDKs it builds against are **not here**: they are Avid's (AAX SDK
licence, Pro Tools 9 plug-in SDK licence) and are not redistributed. They live in the private
WardBeckSystems/Ward-Beck-Pro-Tools-SDK, which CI checks out with a read-only deploy key (secret `PRO_TOOLS_SDK_KEY`).
To build locally, get the SDKs from developer.avid.com (your Avid account → My Toolkits and Downloads) and put them
beside `aax/` (both folders are ignored here):

| Folder (not in git) | What | Pro Tools |
|---|---|---|
| `aax-sdk-2-8-0/` | AAX SDK 2.8.0: AAX Native, AAX DSP (HDX, TI C6727) | 11 and later |
| `PT_90_PlugInSDK/` | Pro Tools 9 plug-in SDK: TDM (HD / HD Accel, Motorola 56k DSP) and RTAS | 9 and 10 (legacy users) |

Checked out at `Ward-Beck-Plugin-Core/Pro Tools/` (ignored by Plugin-Core). Downloads: every plug-in for macOS and
Windows, AAX included, in one zip per OS:
https://github.com/WardBeckSystems/Ward-Beck-Plugin-Core/releases/tag/plugins

Formats to build for each module plugin (the DSP is the module crate's `dsp`, the same as the VST3 / CLAP):
AAX Native, AAX DSP, TDM and RTAS. Pro Tools runs on macOS and Windows only, so these build on those hosts.

## AAX (`aax/`)

Every module as an AAX Native plug-in, from one wrapper:

| | |
|---|---|
| `aax/rust/` | the module's DSP and parameters behind a C ABI (`--features m464` …): the module plugin crate's own `dsp`, nih-plug parameters (names, steps, value text) and `settings_from()` |
| `aax/src/WbsAAX.cpp` | the AAX side, the same for every module: `AAX_CMonolithicParameters`, mono and stereo, master bypass, every parameter published normalised with the module's own text |
| `aax/CMakeLists.txt` | builds the `.aaxplugin` bundle (macOS universal, Windows x64) with the SDK's AAX library |
| `.github/workflows/aax.yml` | builds all modules on macOS and Windows; tag `aax-v<version>` → release. Run by hand with `modules: ["m464"]` to build one. |

**Free, nothing locked.** The plug-ins are free (`LICENSE-PLUGINS.txt` in Plugin-Core) and carry no copy protection.
Pro Tools only loads AAX plug-ins that are digitally signed, so the release build signs them with PACE wraptool using
a **sign-only** wrap configuration: a signature, no licence, nothing for users to activate and no iLok needed by them.
To switch signing on, add these repository secrets (the workflow signs as soon as `PACE_ACCOUNT` exists):

| Secret | What |
|---|---|
| `PACE_ACCOUNT`, `PACE_PASSWORD` | the Ward-Beck PACE developer account (free for AAX developers, through Avid: devauth@avid.com) |
| `PACE_WCGUID` | the sign-only wrap configuration GUID, made in PACE Central |
| `PACE_SIGNID` | the code-signing identity: an Apple Developer ID on macOS, a code-signing certificate on Windows |

and wraptool from PACE's Eden tools (in `pace/`, or installed on the runner). Until then the builds are unsigned and
load only in Pro Tools Developer builds. Avid also assigns the manufacturer id (now `WBSy`).

## TDM / RTAS

Not built: TDM needs Pro Tools 9 / 10 era tools (Visual Studio 2005 on Windows 7 or Xcode 3 on Mac OS X 10.6), the
56k DSP tools in `PT_90_PlugInSDK/DSPTools`, and a Pro Tools HD / HD Accel system to test on.

Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.

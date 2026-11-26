# Ward-Beck Pro Tools (private)

The Ward-Beck module plugins for Pro Tools, and the Avid SDKs they build against. **Private**: the SDKs are
Avid's (AAX SDK licence, Pro Tools 9 plug-in SDK licence) and are not redistributed. Never add this repository
as a submodule of a public repository.

Checked out at `Ward-Beck-Plugin-Core/Pro Tools/` (ignored by Plugin-Core).

| Folder | What | Pro Tools |
|---|---|---|
| `aax-sdk-2-8-0/` | AAX SDK 2.8.0: AAX Native, AAX DSP (HDX, TI C6727) | 11 and later |
| `PT_90_PlugInSDK/` | Pro Tools 9 plug-in SDK: TDM (HD / HD Accel, Motorola 56k DSP) and RTAS | 9 and 10 (legacy users) |

Formats to build for each module plugin (the DSP is the module crate's `dsp`, the same as the VST3 / CLAP):
AAX Native, AAX DSP, TDM and RTAS. Pro Tools runs on macOS and Windows only, so these build on those hosts.

## AAX (`aax/`)

Every module as an AAX Native plug-in, from one wrapper:

| | |
|---|---|
| `aax/rust/` | the module's DSP and parameters behind a C ABI (`--features m464` …): the module plugin crate's own `dsp`, nih-plug parameters (names, steps, value text) and `settings_from()` |
| `aax/src/WbsAAX.cpp` | the AAX side, the same for every module: `AAX_CMonolithicParameters`, mono and stereo, master bypass, every parameter published normalised with the module's own text |
| `aax/CMakeLists.txt` | builds the `.aaxplugin` bundle (macOS universal, Windows x64) with the SDK's AAX library |
| `.github/workflows/aax.yml` | builds all modules on macOS and Windows; tag `aax-v<version>` → private release. Run by hand with `modules: ["m464"]` to build one. |

Not signed yet: unsigned AAX plug-ins load only in Pro Tools Developer builds. Shipping needs PACE signing (wraptool and
an iLok account from Avid's developer programme) and Avid-registered manufacturer / product ids (now `WBSy` and the module).

## TDM / RTAS

Not built: TDM needs Pro Tools 9 / 10 era tools (Visual Studio 2005 on Windows 7 or Xcode 3 on Mac OS X 10.6), the
56k DSP tools in `PT_90_PlugInSDK/DSPTools`, and a Pro Tools HD / HD Accel system to test on.

Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.

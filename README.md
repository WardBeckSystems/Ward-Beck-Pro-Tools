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

Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.

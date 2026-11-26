# Copyright (c) 2026 Ward-Beck Systems (Ward-Beck.com - Ward-Beck.ca). All rights reserved.
# One Ward-Beck module as an AAX Native plug-in (macOS universal bundle or Windows x64 bundle).
#   cmake -S aax -B build -DWBS_NAME="WBS M464" -DRUST_LIB=<libwbs_aax.a|wbs_aax.lib> -DRUST_NATIVE_LIBS="<...>"
#   cmake --build build --config Release        → build/<WBS_NAME>.aaxplugin
cmake_minimum_required(VERSION 3.21)
set(CMAKE_OSX_ARCHITECTURES "x86_64;arm64" CACHE STRING "")
set(CMAKE_OSX_DEPLOYMENT_TARGET "10.13" CACHE STRING "")
project(WbsAAX LANGUAGES C CXX)
if(APPLE)
  enable_language(OBJCXX)
endif()

set(WBS_NAME "WBS Module" CACHE STRING "plug-in (bundle) name")
set(WBS_BUNDLE_ID "ca.ward-beck.aax.module" CACHE STRING "bundle identifier")
set(WBS_VERSION "0.1.0" CACHE STRING "version")
set(RUST_LIB "" CACHE FILEPATH "the module's Rust static library")
set(RUST_NATIVE_LIBS "" CACHE STRING "system libraries the Rust library needs (cargo --print native-static-libs)")
set(AAX_SDK "${CMAKE_CURRENT_SOURCE_DIR}/../aax-sdk-2-8-0" CACHE PATH "AAX SDK")

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

file(GLOB AAX_LIB_SRC "${AAX_SDK}/Libs/AAXLibrary/source/*.cpp")
list(FILTER AAX_LIB_SRC EXCLUDE REGEX "AutoreleasePool")
if(APPLE)
  list(APPEND AAX_LIB_SRC "${AAX_SDK}/Libs/AAXLibrary/source/AAX_CAutoreleasePool.OSX.mm")
else()
  list(APPEND AAX_LIB_SRC "${AAX_SDK}/Libs/AAXLibrary/source/AAX_CAutoreleasePool.Win.cpp")
endif()

add_library(wbs_aax_plugin MODULE
  src/WbsAAX.cpp
  ${AAX_LIB_SRC}
  "${AAX_SDK}/Interfaces/ACF/CACFClassFactory.cpp"
  "${AAX_SDK}/Interfaces/AAX_Exports.cpp"
  "${AAX_SDK}/Extensions/Topology/AAX_CMonolithicParameters.cpp")
target_include_directories(wbs_aax_plugin PRIVATE src
  "${AAX_SDK}/Interfaces" "${AAX_SDK}/Interfaces/ACF" "${AAX_SDK}/Libs/AAXLibrary/include" "${AAX_SDK}/Extensions/Topology")
target_link_libraries(wbs_aax_plugin PRIVATE "${RUST_LIB}")
separate_arguments(_native NATIVE_COMMAND "${RUST_NATIVE_LIBS}")
target_link_options(wbs_aax_plugin PRIVATE ${_native})

if(APPLE)
  set_target_properties(wbs_aax_plugin PROPERTIES
    BUNDLE TRUE BUNDLE_EXTENSION aaxplugin OUTPUT_NAME "${WBS_NAME}"
    MACOSX_BUNDLE_INFO_PLIST "${CMAKE_CURRENT_SOURCE_DIR}/Info.plist.in"
    MACOSX_BUNDLE_BUNDLE_NAME "${WBS_NAME}" MACOSX_BUNDLE_GUI_IDENTIFIER "${WBS_BUNDLE_ID}"
    MACOSX_BUNDLE_BUNDLE_VERSION "${WBS_VERSION}" MACOSX_BUNDLE_SHORT_VERSION_STRING "${WBS_VERSION}"
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}")
  target_link_libraries(wbs_aax_plugin PRIVATE "-framework CoreFoundation" "-framework Foundation" "-framework AppKit"
    "-framework CoreGraphics" "-framework QuartzCore" "-framework OpenGL" "-framework Security" "-framework IOKit" objc)
  file(WRITE "${CMAKE_BINARY_DIR}/PkgInfo" "TDMwPTul")
  add_custom_command(TARGET wbs_aax_plugin POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy "${CMAKE_BINARY_DIR}/PkgInfo" "$<TARGET_BUNDLE_CONTENT_DIR:wbs_aax_plugin>/PkgInfo"
    VERBATIM)
else()
  # Windows: <name>.aaxplugin/Contents/x64/<name>.aaxplugin (the DLL)
  target_compile_definitions(wbs_aax_plugin PRIVATE WIN32 _WINDOWS _CRT_SECURE_NO_DEPRECATE _SCL_SECURE_NO_DEPRECATE AAX_PLUGIN_BUILD)
  set_target_properties(wbs_aax_plugin PROPERTIES
    OUTPUT_NAME "${WBS_NAME}" SUFFIX ".aaxplugin" PREFIX ""
    LIBRARY_OUTPUT_DIRECTORY_RELEASE "${CMAKE_BINARY_DIR}/${WBS_NAME}.aaxplugin/Contents/x64"
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/${WBS_NAME}.aaxplugin/Contents/x64"
    MSVC_RUNTIME_LIBRARY "MultiThreadedDLL")
  target_link_libraries(wbs_aax_plugin PRIVATE ws2_32 userenv bcrypt ntdll advapi32 user32 gdi32 opengl32 ole32 shell32 uuid comctl32 dwmapi synchronization)
endif()

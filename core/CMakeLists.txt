cmake_minimum_required(VERSION 3.20)
project(drop_core LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_executable(drop_core WIN32
    src/main.cpp
    src/desktop_host.h
    src/desktop_host.cpp
    src/video_engine.h
    src/video_engine.cpp
    src/pause_monitor.h
    src/pause_monitor.cpp
    src/tray_icon.h
    src/tray_icon.cpp
)

target_compile_definitions(drop_core PRIVATE
    UNICODE
    _UNICODE
    NOMINMAX
    WIN32_LEAN_AND_MEAN
    _WIN32_WINNT=0x0A00
    WINVER=0x0A00
)

if(MSVC)
    target_compile_options(drop_core PRIVATE
        /W4
        /permissive-
        /utf-8
        /EHsc
    )
    set_property(TARGET drop_core PROPERTY
        MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>"
    )
endif()

target_link_libraries(drop_core PRIVATE
    user32
    gdi32
    shell32
    wtsapi32
    psapi
    dwmapi
    d3d11
    dxgi
    dcomp
    mfplat
    mfreadwrite
    mfuuid
    ole32
)

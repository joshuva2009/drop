cmake_minimum_required(VERSION 3.24)
project(drop_tb_tap LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_library(drop_tb_tap SHARED
    drop_tb_tap.cpp
    drop_tb_tap.def
)

target_compile_definitions(drop_tb_tap PRIVATE
    UNICODE
    _UNICODE
    _WIN32_WINNT=0x0A00
    WINVER=0x0A00
    NOMINMAX
    WIN32_LEAN_AND_MEAN
)

target_compile_options(drop_tb_tap PRIVATE
    /W4
    /permissive-
    /EHsc
    /bigobj
    /utf-8
)

target_link_libraries(drop_tb_tap PRIVATE
    ole32
    oleaut32
    user32
    advapi32
    windowsapp
)

set_target_properties(drop_tb_tap PROPERTIES
    OUTPUT_NAME "drop_tb_tap"
    RUNTIME_OUTPUT_DIRECTORY_RELEASE "${CMAKE_CURRENT_BINARY_DIR}/Release"
    RUNTIME_OUTPUT_DIRECTORY_DEBUG "${CMAKE_CURRENT_BINARY_DIR}/Debug"
)

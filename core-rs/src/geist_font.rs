use crate::logging::{log_info, log_warn};
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFactory5, IDWriteFontCollection, IDWriteFontCollection1,
    IDWriteInMemoryFontFileLoader, IDWriteTextFormat, DWRITE_CONTAINER_TYPE_WOFF2,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE, DWRITE_FONT_WEIGHT,
};

const GEIST_SANS_400: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-sans/files/geist-sans-latin-400-normal.woff2"
);
const GEIST_SANS_500: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-sans/files/geist-sans-latin-500-normal.woff2"
);
const GEIST_SANS_600: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-sans/files/geist-sans-latin-600-normal.woff2"
);
const GEIST_SANS_700: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-sans/files/geist-sans-latin-700-normal.woff2"
);
const GEIST_MONO_400: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-mono/files/geist-mono-latin-400-normal.woff2"
);
const GEIST_MONO_500: &[u8] = include_bytes!(
    "../../studio/node_modules/@fontsource/geist-mono/files/geist-mono-latin-500-normal.woff2"
);

struct GeistState {
    collection: Option<IDWriteFontCollection>,
    _unpacked_buffers: Vec<Vec<u8>>,
    ui_font: String,
    mono_font: String,
    using_geist: bool,
}

thread_local! {
    static GEIST_STATE: RefCell<Option<GeistState>> = const { RefCell::new(None) };
}

pub fn pick_installed_system_font(
    dwrite: &IDWriteFactory,
    candidates: &[&str],
    fallback: &str,
) -> String {
    let mut sys_coll = None;
    if unsafe { dwrite.GetSystemFontCollection(&mut sys_coll, false) }.is_ok() {
        if let Some(coll) = sys_coll {
            for &name in candidates {
                let wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
                let mut idx = 0u32;
                let mut exists = BOOL(0);
                if unsafe { coll.FindFamilyName(PCWSTR(wname.as_ptr()), &mut idx, &mut exists) }
                    .is_ok()
                    && exists.as_bool()
                {
                    return name.to_string();
                }
            }
        }
    }
    fallback.to_string()
}

fn collection_has_family(coll: &IDWriteFontCollection, name: &str) -> bool {
    let wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut idx = 0u32;
    let mut exists = BOOL(0);
    unsafe {
        coll.FindFamilyName(PCWSTR(wname.as_ptr()), &mut idx, &mut exists)
            .is_ok()
            && exists.as_bool()
    }
}

fn load_geist_collection_internal(
    dwrite: &IDWriteFactory,
) -> Result<(IDWriteFontCollection, Vec<Vec<u8>>, usize), String> {
    unsafe {
        let factory5: IDWriteFactory5 = dwrite
            .cast()
            .map_err(|e| format!("IDWriteFactory5 unavailable: {e}"))?;

        let loader: IDWriteInMemoryFontFileLoader = factory5
            .CreateInMemoryFontFileLoader()
            .map_err(|e| format!("CreateInMemoryFontFileLoader failed: {e}"))?;

        factory5
            .RegisterFontFileLoader(&loader)
            .map_err(|e| format!("RegisterFontFileLoader failed: {e}"))?;

        let builder = factory5
            .CreateFontSetBuilder()
            .map_err(|e| format!("CreateFontSetBuilder failed: {e}"))?;

        let embedded = [
            GEIST_SANS_400,
            GEIST_SANS_500,
            GEIST_SANS_600,
            GEIST_SANS_700,
            GEIST_MONO_400,
            GEIST_MONO_500,
        ];

        let mut buffers = Vec::with_capacity(embedded.len());
        let mut loaded_faces = 0usize;

        for woff2_bytes in embedded {
            let stream = factory5
                .UnpackFontFile(
                    DWRITE_CONTAINER_TYPE_WOFF2,
                    woff2_bytes.as_ptr() as *const c_void,
                    woff2_bytes.len() as u32,
                )
                .map_err(|e| format!("UnpackFontFile(WOFF2) failed: {e}"))?;

            let size = stream
                .GetFileSize()
                .map_err(|e| format!("IDWriteFontFileStream::GetFileSize failed: {e}"))?;
            if size == 0 || size > 8 * 1024 * 1024 {
                continue;
            }

            let mut frag_ptr: *mut c_void = std::ptr::null_mut();
            let mut frag_ctx: *mut c_void = std::ptr::null_mut();
            stream
                .ReadFileFragment(&mut frag_ptr, 0, size, &mut frag_ctx)
                .map_err(|e| format!("ReadFileFragment failed: {e}"))?;

            let owned = if !frag_ptr.is_null() {
                std::slice::from_raw_parts(frag_ptr as *const u8, size as usize).to_vec()
            } else {
                Vec::new()
            };
            stream.ReleaseFileFragment(frag_ctx);

            if owned.is_empty() {
                continue;
            }

            let font_file = loader
                .CreateInMemoryFontFileReference(
                    &factory5,
                    owned.as_ptr() as *const c_void,
                    owned.len() as u32,
                    None,
                )
                .map_err(|e| format!("CreateInMemoryFontFileReference failed: {e}"))?;

            builder
                .AddFontFile(&font_file)
                .map_err(|e| format!("IDWriteFontSetBuilder1::AddFontFile failed: {e}"))?;

            buffers.push(owned);
            loaded_faces += 1;
        }

        let font_set = builder
            .CreateFontSet()
            .map_err(|e| format!("CreateFontSet failed: {e}"))?;
        let coll1: IDWriteFontCollection1 = factory5
            .CreateFontCollectionFromFontSet(&font_set)
            .map_err(|e| format!("CreateFontCollectionFromFontSet failed: {e}"))?;
        let coll: IDWriteFontCollection = coll1
            .cast()
            .map_err(|e| format!("Cast IDWriteFontCollection failed: {e}"))?;

        Ok((coll, buffers, loaded_faces))
    }
}

pub fn ensure_loaded(dwrite: &IDWriteFactory) -> (String, String, bool) {
    GEIST_STATE.with(|slot| {
        if let Some(ref st) = *slot.borrow() {
            return (st.ui_font.clone(), st.mono_font.clone(), st.using_geist);
        }

        let fallback_ui = pick_installed_system_font(
            dwrite,
            &["Segoe UI Variable Display", "Segoe UI Variable Text", "Inter", "Segoe UI"],
            "Segoe UI",
        );
        let fallback_mono = pick_installed_system_font(
            dwrite,
            &["JetBrains Mono", "Cascadia Mono", "Consolas"],
            "Consolas",
        );

        let state = match load_geist_collection_internal(dwrite) {
            Ok((coll, buffers, count)) => {
                let ui_name = if collection_has_family(&coll, "Geist Sans") {
                    "Geist Sans".to_string()
                } else if collection_has_family(&coll, "Geist") {
                    "Geist".to_string()
                } else {
                    fallback_ui.clone()
                };
                let mono_name = if collection_has_family(&coll, "Geist Mono") {
                    "Geist Mono".to_string()
                } else {
                    fallback_mono.clone()
                };
                let using_geist = ui_name.starts_with("Geist");
                log_info(&format!(
                    "DropIsland typography initialized: active_font='{}' mono_font='{}' faces={} source=embedded_woff2",
                    ui_name, mono_name, count
                ));
                GeistState {
                    collection: Some(coll),
                    _unpacked_buffers: buffers,
                    ui_font: ui_name,
                    mono_font: mono_name,
                    using_geist,
                }
            }
            Err(err) => {
                log_warn(&format!(
                    "Embedded Geist WOFF2 load failed ({err}); falling back to '{}'",
                    fallback_ui
                ));
                GeistState {
                    collection: None,
                    _unpacked_buffers: Vec::new(),
                    ui_font: fallback_ui,
                    mono_font: fallback_mono,
                    using_geist: false,
                }
            }
        };

        let out = (
            state.ui_font.clone(),
            state.mono_font.clone(),
            state.using_geist,
        );
        *slot.borrow_mut() = Some(state);
        out
    })
}

pub unsafe fn create_text_format(
    dwrite: &IDWriteFactory,
    requested_family: &str,
    weight: DWRITE_FONT_WEIGHT,
    style: DWRITE_FONT_STYLE,
    size: f32,
) -> windows::core::Result<IDWriteTextFormat> {
    let resolved = GEIST_STATE.with(|slot| -> (String, Option<IDWriteFontCollection>) {
        if let Some(ref st) = *slot.borrow() {
            if let Some(ref coll) = st.collection {
                if requested_family.eq_ignore_ascii_case("Geist Sans")
                    || requested_family.eq_ignore_ascii_case("Geist")
                {
                    if collection_has_family(coll, &st.ui_font) {
                        return (st.ui_font.clone(), Some(coll.clone()));
                    }
                } else if requested_family.eq_ignore_ascii_case("Geist Mono") {
                    if collection_has_family(coll, &st.mono_font) {
                        return (st.mono_font.clone(), Some(coll.clone()));
                    }
                } else if st.using_geist
                    && (requested_family.eq_ignore_ascii_case("Inter")
                        || requested_family.eq_ignore_ascii_case("Segoe UI"))
                {
                    return (st.ui_font.clone(), Some(coll.clone()));
                } else if requested_family.eq_ignore_ascii_case("JetBrains Mono")
                    && collection_has_family(coll, &st.mono_font)
                {
                    return (st.mono_font.clone(), Some(coll.clone()));
                }
            }
        }
        (requested_family.to_string(), None)
    });

    let fam_w: Vec<u16> = resolved
        .0
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    dwrite.CreateTextFormat(
        PCWSTR(fam_w.as_ptr()),
        resolved.1.as_ref(),
        weight,
        style,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        w!("en-US"),
    )
}

pub fn clear_cache() {
    GEIST_STATE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

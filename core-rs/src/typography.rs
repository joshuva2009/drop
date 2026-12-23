use crate::logging::{drop_data_root, log_info, log_warn};
use std::cell::RefCell;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFactory5, IDWriteFontCollection, IDWriteFontCollection1,
    IDWriteFontFile, IDWriteFontSet, IDWriteFontSetBuilder1, IDWriteInMemoryFontFileLoader,
    IDWriteTextFormat, IDWriteTextLayout1, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE, DWRITE_FONT_WEIGHT, DWRITE_TEXT_RANGE,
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

#[derive(Clone, Debug)]
pub struct FontProbeSummary {
    pub ui_font: String,
    pub mono_font: String,
    pub active_label: String,
    pub sf_pro_installed: bool,
    #[allow(dead_code)]
    pub using_geist: bool,
    #[allow(dead_code)]
    pub source: &'static str,
}

#[derive(Clone)]
struct FontSystemState {
    preference: String,
    geist_collection: Option<IDWriteFontCollection>,
    user_collection: Option<IDWriteFontCollection>,
    system_collection: Option<IDWriteFontCollection>,
    ui_font: String,
    mono_font: String,
    active_label: String,
    sf_pro_installed: bool,
    sf_display_name: Option<String>,
    sf_text_name: Option<String>,
    sf_mono_name: Option<String>,
    using_geist: bool,
    source: &'static str,
}

thread_local! {
    static FONT_STATE: RefCell<Option<FontSystemState>> = const { RefCell::new(None) };
    static FONT_PREF: RefCell<String> = RefCell::new("apple_auto".to_string());
}

pub fn fonts_dir() -> PathBuf {
    let dir = drop_data_root().join("fonts");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn normalize_font_preference(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sf_pro" | "sfpro" => "sf_pro".to_string(),
        "geist" => "geist".to_string(),
        "segoe_variable" | "segoe" | "segoe_ui_variable" => "segoe_variable".to_string(),
        _ => "apple_auto".to_string(),
    }
}

pub fn set_font_preference(pref: &str) {
    let norm = normalize_font_preference(pref);
    FONT_PREF.with(|p| {
        *p.borrow_mut() = norm.clone();
    });
    FONT_STATE.with(|cell| {
        if let Some(ref mut st) = *cell.borrow_mut() {
            st.preference = norm;
            recompute_active_labels(st);
        }
    });
}

pub fn get_font_preference() -> String {
    FONT_PREF.with(|p| p.borrow().clone())
}

fn collection_has_family(coll: &IDWriteFontCollection, family_name: &str) -> bool {
    let w: Vec<u16> = family_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut idx = 0u32;
    let mut exists = false.into();
    unsafe { coll.FindFamilyName(PCWSTR(w.as_ptr()), &mut idx, &mut exists).is_ok() && exists.as_bool() }
}

fn find_family_source(
    user_coll: Option<&IDWriteFontCollection>,
    sys_coll: Option<&IDWriteFontCollection>,
    candidates: &[&str],
) -> Option<(String, bool)> {
    for &cand in candidates {
        if let Some(uc) = user_coll {
            if collection_has_family(uc, cand) {
                return Some((cand.to_string(), true));
            }
        }
        if let Some(sc) = sys_coll {
            if collection_has_family(sc, cand) {
                return Some((cand.to_string(), false));
            }
        }
    }
    None
}

pub fn pick_installed_system_font(
    dwrite: &IDWriteFactory,
    candidates: &[&str],
    default_fallback: &str,
) -> String {
    unsafe {
        let mut sys_coll: Option<IDWriteFontCollection> = None;
        if dwrite.GetSystemFontCollection(&mut sys_coll, false).is_err() {
            return default_fallback.to_string();
        }
        let Some(coll) = sys_coll else {
            return default_fallback.to_string();
        };
        for &cand in candidates {
            if collection_has_family(&coll, cand) {
                return cand.to_string();
            }
        }
    }
    default_fallback.to_string()
}

fn load_embedded_geist(dwrite5: &IDWriteFactory5) -> Option<(IDWriteFontCollection, String, String)> {
    unsafe {
        let loader: IDWriteInMemoryFontFileLoader = dwrite5.CreateInMemoryFontFileLoader().ok()?;
        let _ = dwrite5.RegisterFontFileLoader(&loader);

        let builder: IDWriteFontSetBuilder1 = match dwrite5.CreateFontSetBuilder() {
            Ok(b) => b,
            Err(_) => {
                let _ = dwrite5.UnregisterFontFileLoader(&loader);
                return None;
            }
        };

        let woff2_faces: [&[u8]; 6] = [
            GEIST_SANS_400,
            GEIST_SANS_500,
            GEIST_SANS_600,
            GEIST_SANS_700,
            GEIST_MONO_400,
            GEIST_MONO_500,
        ];

        let mut loaded_faces = 0usize;
        for woff2_bytes in woff2_faces {
            let container_type = dwrite5.AnalyzeContainerType(
                woff2_bytes.as_ptr() as *const c_void,
                woff2_bytes.len() as u32,
            );
            let stream = match dwrite5.UnpackFontFile(
                container_type,
                woff2_bytes.as_ptr() as *const c_void,
                woff2_bytes.len() as u32,
            ) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let size = stream.GetFileSize().unwrap_or(0);
            if size == 0 || size > 16 * 1024 * 1024 {
                continue;
            }

            let mut frag_ptr: *mut c_void = std::ptr::null_mut();
            let mut frag_ctx: *mut c_void = std::ptr::null_mut();
            if stream.ReadFileFragment(&mut frag_ptr, 0, size, &mut frag_ctx).is_err()
                || frag_ptr.is_null()
            {
                continue;
            }

            let owned: Vec<u8> =
                std::slice::from_raw_parts(frag_ptr as *const u8, size as usize).to_vec();
            stream.ReleaseFileFragment(frag_ctx);

            let mem_font: IDWriteFontFile = match loader.CreateInMemoryFontFileReference(
                dwrite5,
                owned.as_ptr() as *const c_void,
                owned.len() as u32,
                None,
            ) {
                Ok(f) => f,
                Err(_) => continue,
            };

            let leaked = Box::leak(owned.into_boxed_slice());
            let _ = leaked;

            if builder.AddFontFile(&mem_font).is_ok() {
                loaded_faces += 1;
            }
        }

        if loaded_faces == 0 {
            let _ = dwrite5.UnregisterFontFileLoader(&loader);
            return None;
        }

        let font_set: IDWriteFontSet = match builder.CreateFontSet() {
            Ok(s) => s,
            Err(_) => {
                let _ = dwrite5.UnregisterFontFileLoader(&loader);
                return None;
            }
        };

        let coll1: IDWriteFontCollection1 = match dwrite5.CreateFontCollectionFromFontSet(&font_set) {
            Ok(c) => c,
            Err(_) => {
                let _ = dwrite5.UnregisterFontFileLoader(&loader);
                return None;
            }
        };
        let coll: IDWriteFontCollection = match coll1.cast() {
            Ok(c) => c,
            Err(_) => {
                let _ = dwrite5.UnregisterFontFileLoader(&loader);
                return None;
            }
        };

        // Keep loader registered: DWrite needs it for the life of the collection.
        std::mem::forget(loader);

        let ui = if collection_has_family(&coll, "Geist Sans") {
            "Geist Sans"
        } else if collection_has_family(&coll, "Geist") {
            "Geist"
        } else {
            return None;
        };
        let mono = if collection_has_family(&coll, "Geist Mono") {
            "Geist Mono"
        } else {
            ui
        };
        Some((coll, ui.to_string(), mono.to_string()))
    }
}

fn collect_font_files_recursive(root: &std::path::Path, out: &mut Vec<PathBuf>) {
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                out.push(path);
            }
        }
    }
}

fn load_user_fonts_folder(dwrite5: &IDWriteFactory5) -> Option<IDWriteFontCollection> {
    let dir = fonts_dir();
    let mut files: Vec<PathBuf> = Vec::new();
    collect_font_files_recursive(&dir, &mut files);
    unsafe {
        let builder: IDWriteFontSetBuilder1 = dwrite5.CreateFontSetBuilder().ok()?;
        let mut added = 0usize;
        for path in files {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                continue;
            }
            let path_w: Vec<u16> = path
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(font_file) = dwrite5.CreateFontFileReference(PCWSTR(path_w.as_ptr()), None) {
                if builder.AddFontFile(&font_file).is_ok() {
                    added += 1;
                }
            }
        }
        if added == 0 {
            return None;
        }
        let set = builder.CreateFontSet().ok()?;
        let coll1 = dwrite5.CreateFontCollectionFromFontSet(&set).ok()?;
        coll1.cast().ok()
    }
}

fn recompute_active_labels(st: &mut FontSystemState) {
    let u = st.user_collection.as_ref();
    let s = st.system_collection.as_ref();
    let has_sf = st.sf_pro_installed;

    let (active_label, source) = match st.preference.as_str() {
        "sf_pro" => {
            if has_sf {
                ("SF Pro".to_string(), "sf_pro_local")
            } else if st.using_geist {
                ("Geist".to_string(), "embedded_woff2")
            } else {
                ("Segoe UI Variable".to_string(), "system_fallback")
            }
        }
        "geist" => {
            if st.using_geist {
                ("Geist".to_string(), "embedded_woff2")
            } else {
                ("Segoe UI Variable".to_string(), "system_fallback")
            }
        }
        "segoe_variable" => {
            let has_var = find_family_source(u, s, &["Segoe UI Variable Text", "Segoe UI Variable"])
                .is_some();
            if has_var {
                ("Segoe UI Variable".to_string(), "windows_system")
            } else {
                ("Segoe UI".to_string(), "windows_system")
            }
        }
        _ => {
            // apple_auto
            if has_sf {
                ("SF Pro".to_string(), "sf_pro_auto")
            } else if st.using_geist {
                ("Geist".to_string(), "embedded_woff2")
            } else {
                ("Segoe UI Variable".to_string(), "system_fallback")
            }
        }
    };
    st.active_label = active_label;
    st.source = source;
}

fn build_state(dwrite: &IDWriteFactory) -> FontSystemState {
    let pref = get_font_preference();
    let sys_coll = unsafe {
        let mut sc: Option<IDWriteFontCollection> = None;
        let _ = dwrite.GetSystemFontCollection(&mut sc, false);
        sc
    };
    let dwrite5: Option<IDWriteFactory5> = dwrite.cast().ok();
    let user_coll = dwrite5.as_ref().and_then(load_user_fonts_folder);
    let geist_loaded = dwrite5.as_ref().and_then(load_embedded_geist);

    let (geist_collection, ui_font, mono_font, using_geist) = match geist_loaded {
        Some((coll, ui, mono)) => (Some(coll), ui, mono, true),
        None => {
            let fallback_ui = pick_installed_system_font(
                dwrite,
                &["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"],
                "Segoe UI",
            );
            let fallback_mono = pick_installed_system_font(
                dwrite,
                &["Cascadia Mono", "Consolas"],
                "Consolas",
            );
            (None, fallback_ui, fallback_mono, false)
        }
    };

    let sf_display_name = find_family_source(
        user_coll.as_ref(),
        sys_coll.as_ref(),
        &["SF Pro Display", "SF Pro", "SF Pro Rounded"],
    )
    .map(|(n, _)| n);
    let sf_text_name = find_family_source(
        user_coll.as_ref(),
        sys_coll.as_ref(),
        &["SF Pro Text", "SF Pro", "SF Pro Display"],
    )
    .map(|(n, _)| n);
    let sf_mono_name = find_family_source(
        user_coll.as_ref(),
        sys_coll.as_ref(),
        &["SF Mono", "SF Pro Text"],
    )
    .map(|(n, _)| n);

    let sf_pro_installed = sf_display_name.is_some() || sf_text_name.is_some();

    let mut st = FontSystemState {
        preference: pref,
        geist_collection,
        user_collection: user_coll,
        system_collection: sys_coll,
        ui_font,
        mono_font,
        active_label: String::new(),
        sf_pro_installed,
        sf_display_name,
        sf_text_name,
        sf_mono_name,
        using_geist,
        source: "embedded_woff2",
    };
    recompute_active_labels(&mut st);

    log_info(&format!(
        "Typography ready: pref={} active_font='{}' sf_pro={} display='{}' text='{}' mono='{}' ui='{}' source={}",
        st.preference,
        st.active_label,
        st.sf_pro_installed,
        st.sf_display_name.as_deref().unwrap_or("none"),
        st.sf_text_name.as_deref().unwrap_or("none"),
        st.sf_mono_name.as_deref().unwrap_or("none"),
        st.ui_font,
        st.source
    ));
    log_info(&format!(
        "Typography fonts: sf_pro={} display='{}' text='{}' mono='{}'",
        st.sf_pro_installed,
        st.sf_display_name.as_deref().unwrap_or("none"),
        st.sf_text_name.as_deref().unwrap_or("none"),
        st.sf_mono_name.as_deref().unwrap_or("none")
    ));
    if !st.using_geist && !st.sf_pro_installed {
        log_warn("Embedded Geist font failed to unpack; falling back to system font");
    }
    st
}

pub fn ensure_loaded(dwrite: &IDWriteFactory) -> FontProbeSummary {
    FONT_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if guard.is_none() {
            *guard = Some(build_state(dwrite));
        }
        let st = guard.as_ref().unwrap();
        FontProbeSummary {
            ui_font: st.ui_font.clone(),
            mono_font: st.mono_font.clone(),
            active_label: st.active_label.clone(),
            sf_pro_installed: st.sf_pro_installed,
            using_geist: st.using_geist,
            source: st.source,
        }
    })
}

pub fn refresh_fonts(dwrite: &IDWriteFactory) -> FontProbeSummary {
    clear_cache();
    ensure_loaded(dwrite)
}

fn collection_for_family(st: &FontSystemState, fam: &str) -> Option<IDWriteFontCollection> {
    if let Some(ref uc) = st.user_collection {
        if collection_has_family(uc, fam) {
            return Some(uc.clone());
        }
    }
    if let Some(ref sc) = st.system_collection {
        if collection_has_family(sc, fam) {
            return Some(sc.clone());
        }
    }
    if let Some(ref gc) = st.geist_collection {
        if collection_has_family(gc, fam) {
            return Some(gc.clone());
        }
    }
    None
}

pub fn create_text_format(
    dwrite: &IDWriteFactory,
    requested_family: &str,
    weight: DWRITE_FONT_WEIGHT,
    style: DWRITE_FONT_STYLE,
    size: f32,
) -> windows::core::Result<IDWriteTextFormat> {
    let _ = ensure_loaded(dwrite);

    let resolved = FONT_STATE.with(|slot| -> (String, Option<IDWriteFontCollection>) {
        if let Some(ref st) = *slot.borrow() {
            let wants_mono = requested_family.eq_ignore_ascii_case("Geist Mono")
                || requested_family.eq_ignore_ascii_case("SF Mono")
                || requested_family.eq_ignore_ascii_case("JetBrains Mono");
            let wants_ui = requested_family.eq_ignore_ascii_case("Geist Sans")
                || requested_family.eq_ignore_ascii_case("Geist")
                || requested_family.eq_ignore_ascii_case("Inter")
                || requested_family.eq_ignore_ascii_case("Segoe UI")
                || requested_family.eq_ignore_ascii_case("SF Pro")
                || requested_family.eq_ignore_ascii_case("SF Pro Display")
                || requested_family.eq_ignore_ascii_case("SF Pro Text");

            if wants_mono {
                match st.preference.as_str() {
                    "apple_auto" | "sf_pro" => {
                        if let Some(ref sf_mono) = st.sf_mono_name {
                            if collection_for_family(st, sf_mono).is_some() {
                                return (sf_mono.clone(), collection_for_family(st, sf_mono));
                            }
                        }
                        if st.using_geist {
                            if let Some(ref gc) = st.geist_collection {
                                return (st.mono_font.clone(), Some(gc.clone()));
                            }
                        }
                    }
                    "segoe_variable" => {
                        for cand in ["Cascadia Mono", "Consolas"] {
                            if let Some(c) = collection_for_family(st, cand) {
                                return (cand.to_string(), Some(c));
                            }
                        }
                    }
                    _ => {
                        if st.using_geist {
                            if let Some(ref gc) = st.geist_collection {
                                return (st.mono_font.clone(), Some(gc.clone()));
                            }
                        }
                    }
                }
            } else if wants_ui {
                match st.preference.as_str() {
                    "apple_auto" | "sf_pro" => {
                        if st.sf_pro_installed {
                            let target = if size >= 15.0 {
                                st.sf_display_name.as_ref().or(st.sf_text_name.as_ref())
                            } else {
                                st.sf_text_name.as_ref().or(st.sf_display_name.as_ref())
                            };
                            if let Some(fam) = target {
                                if let Some(c) = collection_for_family(st, fam) {
                                    return (fam.clone(), Some(c));
                                }
                            }
                        }
                        if st.using_geist {
                            if let Some(ref gc) = st.geist_collection {
                                return (st.ui_font.clone(), Some(gc.clone()));
                            }
                        }
                    }
                    "segoe_variable" => {
                        let cands = if size >= 18.0 {
                            ["Segoe UI Variable Display", "Segoe UI Variable Text", "Segoe UI"]
                        } else {
                            ["Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI"]
                        };
                        for cand in cands {
                            if let Some(c) = collection_for_family(st, cand) {
                                return (cand.to_string(), Some(c));
                            }
                        }
                    }
                    _ => {
                        if st.using_geist {
                            if let Some(ref gc) = st.geist_collection {
                                return (st.ui_font.clone(), Some(gc.clone()));
                            }
                        }
                    }
                }
            }

            // Custom or explicitly named family (e.g. from user widget manifest)
            if let Some(c) = collection_for_family(st, requested_family) {
                return (requested_family.to_string(), Some(c));
            }
        }
        (requested_family.to_string(), None)
    });

    // Apple optical weights: never over-bold (Display = Semibold 600 max).
    let req_w = weight.0;
    let is_apple_or_geist = !requested_family.eq_ignore_ascii_case("Segoe UI")
        && !requested_family.eq_ignore_ascii_case("Inter");
    let weight = if is_apple_or_geist && req_w > 600 {
        DWRITE_FONT_WEIGHT(if size >= 15.0 { 600 } else { 500 })
    } else {
        weight
    };
    let fam_w: Vec<u16> = resolved
        .0
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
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
}

pub fn configure_text_layout(
    dwrite: &IDWriteFactory,
    layout: &IDWriteTextLayout1,
    text_len: u32,
    size: f32,
    tabular_nums: bool,
    custom_tracking_em: Option<f32>,
) {
    if text_len == 0 {
        return;
    }
    let range = DWRITE_TEXT_RANGE {
        startPosition: 0,
        length: text_len,
    };
    let tracking_em = match custom_tracking_em {
        Some(em) => em,
        None if size >= 15.0 => -0.02,
        None if size >= 11.0 => -0.011,
        None => 0.0,
    };
    if tracking_em.abs() > 0.0001 {
        let half_px = (tracking_em * size) * 0.5;
        unsafe {
            let _ = layout.SetCharacterSpacing(half_px, half_px, 0.0, range);
        }
    }
    if tabular_nums {
        unsafe {
            if let Ok(typo) = dwrite.CreateTypography() {
                let feat = DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                };
                if typo.AddFontFeature(feat).is_ok() {
                    let _ = layout.SetTypography(&typo, range);
                }
            }
        }
    }
}

pub fn clear_cache() {
    FONT_STATE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

use std::path::{Path, PathBuf};
use sha2::{Digest, Sha256};

/// Computes the 16-char lowercase hex SHA-256 hash matching v1 `IconService.cs`.
pub fn compute_icon_hash(exe_path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(exe_path.to_lowercase().as_bytes());
    let result = hasher.finalize();
    let full_hex = format!("{:x}", result);
    full_hex[..16].to_string()
}

pub fn get_icon_cache_path(cache_dir: &Path, exe_path: &str) -> PathBuf {
    cache_dir.join(format!("{}.png", compute_icon_hash(exe_path)))
}

pub fn get_cached_icon(cache_dir: &Path, exe_path: &str) -> Option<String> {
    if exe_path.trim().is_empty() {
        return None;
    }
    let target = get_icon_cache_path(cache_dir, exe_path);
    if target.is_file() {
        if let Ok(meta) = std::fs::metadata(&target) {
            if meta.len() > 0 {
                return Some(target.to_string_lossy().to_string());
            }
        }
    }
    None
}

pub fn extract_and_cache_icon(cache_dir: &Path, exe_path: &str) -> Option<String> {
    if exe_path.trim().is_empty() || !Path::new(exe_path).exists() {
        return None;
    }

    if let Some(cached) = get_cached_icon(cache_dir, exe_path) {
        return Some(cached);
    }

    #[cfg(windows)]
    {
        if std::fs::create_dir_all(cache_dir).is_err() {
            return None;
        }

        let target = get_icon_cache_path(cache_dir, exe_path);
        let (width, height, rgba) = win::extract_icon_rgba(exe_path)?;
        if write_png(&target, width, height, &rgba).is_ok() {
            return Some(target.to_string_lossy().to_string());
        }
        None
    }

    #[cfg(not(windows))]
    {
        let _ = (cache_dir, exe_path);
        None
    }
}

/// Copies a custom image icon (or extracts `.ico` to PNG) into `cache_dir` so it is servable
/// via Tauri's `assetProtocol` scope.
pub fn save_custom_icon(cache_dir: &Path, source_path: &str) -> Option<String> {
    let src = Path::new(source_path);
    if !src.is_file() {
        return None;
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "ico" {
        return extract_and_cache_icon(cache_dir, source_path);
    }

    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        return None;
    }

    std::fs::create_dir_all(cache_dir).ok()?;
    let bytes = std::fs::read(src).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash_hex = format!("{:x}", hasher.finalize());
    let target = cache_dir.join(format!("custom_{}.{}", &hash_hex[..16], ext));
    std::fs::write(&target, &bytes).ok()?;
    Some(target.to_string_lossy().to_string())
}

#[cfg(windows)]
fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateCompatibleDC, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
    };
    use windows_sys::Win32::UI::Shell::{
        SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW,
    };

    struct IconGuard(HICON);
    impl Drop for IconGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DestroyIcon(self.0);
                }
            }
        }
    }

    struct BitmapGuard(HBITMAP);
    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteObject(self.0);
                }
            }
        }
    }

    struct DcGuard(HDC);
    impl Drop for DcGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteDC(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn acquire_hicon(exe_path: &str) -> Option<IconGuard> {
        let wide_path = to_wide(exe_path);

        // Try PrivateExtractIconsW at preferred resolutions first
        for size in [64i32, 48, 32] {
            let mut hicon: HICON = std::ptr::null_mut();
            let mut icon_id: u32 = 0;
            let count = unsafe {
                PrivateExtractIconsW(
                    wide_path.as_ptr(),
                    0,
                    size,
                    size,
                    &mut hicon,
                    &mut icon_id,
                    1,
                    0,
                )
            };
            if count != u32::MAX && count > 0 && !hicon.is_null() {
                return Some(IconGuard(hicon));
            }
        }

        // Fallback to Windows shell icon (works for .bat/.cmd/.lnk/iconless .exe)
        let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
        let res = unsafe {
            SHGetFileInfoW(
                wide_path.as_ptr(),
                0,
                &mut shfi,
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res != 0 && !shfi.hIcon.is_null() {
            return Some(IconGuard(shfi.hIcon));
        }

        None
    }

    fn read_dib_bgra(hdc: HDC, hbmp: HBITMAP, width: u32, height: u32) -> Option<Vec<u8>> {
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        };

        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let lines = unsafe {
            GetDIBits(
                hdc,
                hbmp,
                0,
                height,
                buffer.as_mut_ptr() as *mut _,
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if lines == 0 {
            return None;
        }
        Some(buffer)
    }

    pub fn extract_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
        let hicon = acquire_hicon(exe_path)?;

        let mut icon_info: ICONINFO = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetIconInfo(hicon.0, &mut icon_info) };
        if ok == 0 {
            return None;
        }
        let color_bmp = BitmapGuard(icon_info.hbmColor);
        let mask_bmp = BitmapGuard(icon_info.hbmMask);

        let hdc = DcGuard(unsafe { CreateCompatibleDC(std::ptr::null_mut()) });
        if hdc.0.is_null() {
            return None;
        }

        let (width, height, mut pixels) = if !color_bmp.0.is_null() {
            let mut bm: BITMAP = unsafe { std::mem::zeroed() };
            let got = unsafe {
                GetObjectW(
                    color_bmp.0 as *mut _,
                    std::mem::size_of::<BITMAP>() as i32,
                    &mut bm as *mut _ as *mut _,
                )
            };
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                return None;
            }
            let w = bm.bmWidth as u32;
            let h = bm.bmHeight as u32;
            let bgra = read_dib_bgra(hdc.0, color_bmp.0, w, h)?;

            let mut out = bgra;
            let has_alpha = out.chunks_exact(4).any(|p| p[3] != 0);
            if !has_alpha {
                if !mask_bmp.0.is_null() {
                    if let Some(mask) = read_dib_bgra(hdc.0, mask_bmp.0, w, h) {
                        for (px, m) in out.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                            px[3] = if m[0] != 0 || m[1] != 0 || m[2] != 0 {
                                0
                            } else {
                                255
                            };
                        }
                    } else {
                        for px in out.chunks_exact_mut(4) {
                            px[3] = 255;
                        }
                    }
                } else {
                    for px in out.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            }
            (w, h, out)
        } else if !mask_bmp.0.is_null() {
            // Monochrome icon: top half is AND mask, bottom half is XOR mask
            let mut bm: BITMAP = unsafe { std::mem::zeroed() };
            let got = unsafe {
                GetObjectW(
                    mask_bmp.0 as *mut _,
                    std::mem::size_of::<BITMAP>() as i32,
                    &mut bm as *mut _ as *mut _,
                )
            };
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 1 {
                return None;
            }
            let w = bm.bmWidth as u32;
            let full_h = bm.bmHeight as u32;
            let h = full_h / 2;
            let full_mask = read_dib_bgra(hdc.0, mask_bmp.0, w, full_h)?;
            let row_bytes = (w * 4) as usize;
            let and_half = &full_mask[..(h as usize * row_bytes)];
            let xor_half = &full_mask[(h as usize * row_bytes)..(h as usize * 2 * row_bytes)];

            let mut out = vec![0u8; (w * h * 4) as usize];
            for (dst, (and_px, xor_px)) in out
                .chunks_exact_mut(4)
                .zip(and_half.chunks_exact(4).zip(xor_half.chunks_exact(4)))
            {
                let transparent = and_px[0] != 0 && xor_px[0] == 0;
                dst[0] = xor_px[0];
                dst[1] = xor_px[1];
                dst[2] = xor_px[2];
                dst[3] = if transparent { 0 } else { 255 };
            }
            (w, h, out)
        } else {
            return None;
        };

        // Convert BGRA -> RGBA
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }

        Some((width, height, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn hash_is_16_lowercase_hex_and_case_insensitive() {
        let h1 = compute_icon_hash("C:\\Apps\\Test.exe");
        let h2 = compute_icon_hash("c:\\apps\\test.exe");
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 16);
        assert!(h1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }

    #[cfg(windows)]
    #[test]
    fn extracts_valid_png_from_windows_binary() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let cache_dir = std::env::temp_dir().join(format!("portablehub_icon_test_{}", nanos));
        std::fs::create_dir_all(&cache_dir).unwrap();

        let candidate = if Path::new("C:\\Windows\\System32\\notepad.exe").exists() {
            "C:\\Windows\\System32\\notepad.exe"
        } else {
            "C:\\Windows\\System32\\cmd.exe"
        };

        let first = extract_and_cache_icon(&cache_dir, candidate).expect("icon extracted");
        let bytes = std::fs::read(&first).unwrap();
        assert!(bytes.len() > 8);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");

        // Second call returns cached path
        let second = get_cached_icon(&cache_dir, candidate).expect("cache hit");
        assert_eq!(first, second);

        let _ = std::fs::remove_dir_all(&cache_dir);
    }
}

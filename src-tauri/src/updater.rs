use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const REPO_OWNER: &str = "candy-blue";
const REPO_NAME: &str = "PortableHub";
const RELEASES_API_PATH: &str = "/repos/candy-blue/PortableHub/releases/latest";
const RELEASES_ATOM_PATH: &str = "/candy-blue/PortableHub/releases.atom";
const RELEASES_LATEST_PATH: &str = "/candy-blue/PortableHub/releases/latest";
pub const RELEASES_WEB_URL: &str = "https://github.com/candy-blue/PortableHub/releases";
pub const REPO_WEB_URL: &str = "https://github.com/candy-blue/PortableHub";

static RATE_LIMIT_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
static DOWNLOAD_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_CANCELLED: AtomicBool = AtomicBool::new(false);

struct DownloadGuard;
impl Drop for DownloadGuard {
    fn drop(&mut self) {
        DOWNLOAD_IN_PROGRESS.store(false, Ordering::Release);
    }
}

pub fn cancel_download() {
    DOWNLOAD_CANCELLED.store(true, Ordering::Release);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadProgress {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
    pub percent: f64,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_title: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub published_at: Option<String>,
    pub channel: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseJson {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

struct HttpResponse {
    status: u32,
    location: Option<String>,
    body: String,
}

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn clean_version_tag(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    trimmed.to_string()
}

pub fn is_newer_version(current_raw: &str, candidate_raw: &str) -> bool {
    let cur_clean = clean_version_tag(current_raw);
    let cand_clean = clean_version_tag(candidate_raw);

    let normalize_three_parts = |s: &str| -> String {
        let (core, suffix) = match s.find(['-', '+']) {
            Some(idx) => (&s[..idx], &s[idx..]),
            None => (s, ""),
        };
        let parts: Vec<&str> = core.split('.').collect();
        match parts.len() {
            1 => format!("{}.0.0{}", parts[0], suffix),
            2 => format!("{}.{}.0{}", parts[0], parts[1], suffix),
            _ => s.to_string(),
        }
    };

    let cur_norm = normalize_three_parts(&cur_clean);
    let cand_norm = normalize_three_parts(&cand_clean);

    if let (Ok(cur_ver), Ok(cand_ver)) = (
        semver::Version::parse(&cur_norm),
        semver::Version::parse(&cand_norm),
    ) {
        return cand_ver > cur_ver;
    }

    cand_clean != cur_clean && !cand_clean.is_empty()
}

fn is_api_rate_limited() -> bool {
    if let Ok(guard) = RATE_LIMIT_UNTIL.lock() {
        if let Some(until) = *guard {
            return Instant::now() < until;
        }
    }
    false
}

fn mark_api_rate_limited(seconds: u64) {
    if let Ok(mut guard) = RATE_LIMIT_UNTIL.lock() {
        *guard = Some(Instant::now() + Duration::from_secs(seconds.clamp(60, 3600)));
    }
}

pub fn check_for_updates(prefer_installer: bool) -> UpdateCheckResult {
    let current_ver = current_app_version();
    let current_display = format!("v{}", clean_version_tag(current_ver));
    let mut last_err: Option<String> = None;

    // Channel 1: GitHub Releases REST API (richest metadata + asset direct download URL)
    if !is_api_rate_limited() {
        match fetch_https("api.github.com", RELEASES_API_PATH, true, true) {
            Ok(resp) if resp.status == 200 => {
                if let Some(parsed) =
                    parse_rest_release_json(&resp.body, current_ver, prefer_installer)
                {
                    return parsed;
                }
            }
            Ok(resp) if resp.status == 403 || resp.status == 429 => {
                mark_api_rate_limited(900);
                last_err = Some("GitHub API 请求频率受限，正在切换免限流通道".to_string());
            }
            Ok(resp) => {
                last_err = Some(format!("GitHub API 响应状态异常 (HTTP {})", resp.status));
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    // Channel 2: GitHub Releases Atom XML Feed (exempt from REST API 60/hr unauthenticated limit)
    match fetch_https("github.com", RELEASES_ATOM_PATH, false, true) {
        Ok(resp) if resp.status == 200 => {
            if let Some(parsed) = parse_atom_feed(&resp.body, current_ver, prefer_installer) {
                return parsed;
            }
        }
        Ok(resp) => {
            if last_err.is_none() {
                last_err = Some(format!("Atom 更新源状态异常 (HTTP {})", resp.status));
            }
        }
        Err(err) => {
            if last_err.is_none() {
                last_err = Some(err);
            }
        }
    }

    // Channel 3: GitHub Releases Web 302 Redirect (/releases/latest -> /releases/tag/vX.Y.Z)
    match fetch_https("github.com", RELEASES_LATEST_PATH, false, false) {
        Ok(resp) if matches!(resp.status, 301 | 302 | 303 | 307 | 308) => {
            if let Some(loc) = resp.location.as_deref() {
                if let Some(parsed) = parse_redirect_location(loc, current_ver, prefer_installer) {
                    return parsed;
                }
            }
        }
        _ => {}
    }

    UpdateCheckResult {
        current_version: current_display.clone(),
        latest_version: current_display,
        has_update: false,
        release_title: None,
        release_notes: None,
        release_url: RELEASES_WEB_URL.to_string(),
        download_url: None,
        asset_name: None,
        asset_size: None,
        published_at: None,
        channel: "none".to_string(),
        error_message: Some(last_err.unwrap_or_else(|| {
            format!(
                "无法连接 GitHub ({}/{}) 检查更新，请检查网络或代理设置。",
                REPO_OWNER, REPO_NAME
            )
        })),
    }
}

fn select_best_asset(
    assets: &[GithubReleaseAsset],
    prefer_installer: bool,
) -> Option<&GithubReleaseAsset> {
    if prefer_installer {
        // Priority 1 (installed / C: AppData mode): NSIS setup installer executable
        if let Some(a) = assets.iter().find(|a| {
            let low = a.name.to_ascii_lowercase();
            low.ends_with(".exe") && (low.contains("setup") || low.contains("installer"))
        }) {
            return Some(a);
        }
    }

    // Priority 1 (portable mode) / Priority 2 (fallback): Light portable zip
    if let Some(a) = assets.iter().find(|a| {
        let low = a.name.to_ascii_lowercase();
        low.ends_with(".zip") && low.contains("portable") && low.contains("light")
    }) {
        return Some(a);
    }
    // Priority 2/3: Any portable zip
    if let Some(a) = assets.iter().find(|a| {
        let low = a.name.to_ascii_lowercase();
        low.ends_with(".zip") && low.contains("portable")
    }) {
        return Some(a);
    }
    // Priority 3/4: Any zip archive
    if let Some(a) = assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
    {
        return Some(a);
    }
    // Final fallback: Any Windows executable
    assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
}

fn parse_rest_release_json(
    raw: &str,
    current_ver: &str,
    prefer_installer: bool,
) -> Option<UpdateCheckResult> {
    let data: GithubReleaseJson = serde_json::from_str(raw).ok()?;
    let tag_clean = clean_version_tag(&data.tag_name);
    if tag_clean.is_empty() {
        return None;
    }

    let current_display = format!("v{}", clean_version_tag(current_ver));
    let latest_display = format!("v{}", tag_clean);
    let has_update = is_newer_version(current_ver, &tag_clean);
    let best_asset = select_best_asset(&data.assets, prefer_installer);

    Some(UpdateCheckResult {
        current_version: current_display,
        latest_version: latest_display.clone(),
        has_update,
        release_title: data.name.filter(|s| !s.trim().is_empty()).or(Some(latest_display)),
        release_notes: data.body.filter(|s| !s.trim().is_empty()),
        release_url: data
            .html_url
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{}/tag/{}", RELEASES_WEB_URL, data.tag_name)),
        download_url: best_asset.map(|a| a.browser_download_url.clone()),
        asset_name: best_asset.map(|a| a.name.clone()),
        asset_size: best_asset.map(|a| a.size).filter(|&sz| sz > 0),
        published_at: data.published_at,
        channel: "rest-api".to_string(),
        error_message: None,
    })
}

fn extract_xml_tag<'a>(src: &'a str, tag: &str) -> Option<&'a str> {
    let open_pat = format!("<{}", tag);
    let close_pat = format!("</{}>", tag);
    let start_tag = src.find(&open_pat)?;
    let after_open = &src[start_tag + open_pat.len()..];
    let gt_pos = after_open.find('>')?;
    let content_start = &after_open[gt_pos + 1..];
    let end_pos = content_start.find(&close_pat)?;
    Some(content_start[..end_pos].trim())
}

fn decode_xml_and_strip_html(input: &str) -> String {
    let decoded = input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&");

    let mut out = String::with_capacity(decoded.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in decoded.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if ch == '>' && in_tag {
            in_tag = false;
            let low = tag_buf.trim().to_ascii_lowercase();
            if matches!(
                low.as_str(),
                "br" | "br/" | "br /" | "/p" | "/li" | "/h1" | "/h2" | "/h3" | "/div"
            ) {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            } else if low == "li" {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("• ");
            }
        } else if in_tag {
            tag_buf.push(ch);
        } else {
            out.push(ch);
        }
    }

    let lines: Vec<&str> = out
        .lines()
        .map(|l| l.trim_end())
        .collect();
    lines.join("\n").trim().to_string()
}

fn extract_tag_from_url_or_id(text: &str) -> Option<String> {
    if let Some(idx) = text.find("/releases/tag/") {
        let rest = &text[idx + "/releases/tag/".len()..];
        let tag = rest
            .split(['"', '\'', '?', '#', '/', '<', ' '])
            .next()?
            .trim();
        if !tag.is_empty() {
            return Some(tag.to_string());
        }
    }
    if let Some(idx) = text.rfind('/') {
        let last = text[idx + 1..].trim();
        if !last.is_empty()
            && last
                .trim_start_matches(['v', 'V'])
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
        {
            return Some(last.to_string());
        }
    }
    None
}

fn synthesize_release_asset(tag_clean: &str, prefer_installer: bool) -> (String, String) {
    if prefer_installer {
        let name = format!("PortableHub-v{}-Setup-x64.exe", tag_clean);
        let url = format!("{}/download/v{}/{}", RELEASES_WEB_URL, tag_clean, name);
        (name, url)
    } else {
        let name = "PortableHub-v2-Portable-Light.zip".to_string();
        let url = format!("{}/download/v{}/{}", RELEASES_WEB_URL, tag_clean, name);
        (name, url)
    }
}

fn parse_atom_feed(xml: &str, current_ver: &str, prefer_installer: bool) -> Option<UpdateCheckResult> {
    let entry = extract_xml_tag(xml, "entry")?;

    let link_href = entry.find("href=\"").and_then(|pos| {
        let rest = &entry[pos + 6..];
        let end = rest.find('"')?;
        Some(&rest[..end])
    });

    let raw_id = extract_xml_tag(entry, "id").unwrap_or("");
    let tag_raw = link_href
        .and_then(extract_tag_from_url_or_id)
        .or_else(|| extract_tag_from_url_or_id(raw_id))?;

    let tag_clean = clean_version_tag(&tag_raw);
    if tag_clean.is_empty() {
        return None;
    }

    let title = extract_xml_tag(entry, "title")
        .map(decode_xml_and_strip_html)
        .filter(|s| !s.is_empty());
    let updated = extract_xml_tag(entry, "updated").map(|s| s.to_string());
    let notes = extract_xml_tag(entry, "content")
        .map(decode_xml_and_strip_html)
        .filter(|s| !s.is_empty());

    let release_url = link_href
        .map(|h| {
            if h.starts_with("http") {
                h.to_string()
            } else {
                format!("https://github.com{}", h)
            }
        })
        .unwrap_or_else(|| format!("{}/tag/{}", RELEASES_WEB_URL, tag_raw));

    let current_display = format!("v{}", clean_version_tag(current_ver));
    let latest_display = format!("v{}", tag_clean);
    let (asset_name, download_url) = synthesize_release_asset(&tag_clean, prefer_installer);

    Some(UpdateCheckResult {
        current_version: current_display,
        latest_version: latest_display.clone(),
        has_update: is_newer_version(current_ver, &tag_clean),
        release_title: title.or(Some(latest_display)),
        release_notes: notes,
        release_url,
        download_url: Some(download_url),
        asset_name: Some(asset_name),
        asset_size: None,
        published_at: updated,
        channel: "atom-feed".to_string(),
        error_message: None,
    })
}

fn parse_redirect_location(
    location: &str,
    current_ver: &str,
    prefer_installer: bool,
) -> Option<UpdateCheckResult> {
    let tag_raw = extract_tag_from_url_or_id(location)?;
    let tag_clean = clean_version_tag(&tag_raw);
    if tag_clean.is_empty() {
        return None;
    }

    let release_url = if location.starts_with("http") {
        location.to_string()
    } else {
        format!("https://github.com{}", location)
    };

    let current_display = format!("v{}", clean_version_tag(current_ver));
    let latest_display = format!("v{}", tag_clean);
    let (asset_name, download_url) = synthesize_release_asset(&tag_clean, prefer_installer);

    Some(UpdateCheckResult {
        current_version: current_display,
        latest_version: latest_display.clone(),
        has_update: is_newer_version(current_ver, &tag_clean),
        release_title: Some(latest_display),
        release_notes: None,
        release_url,
        download_url: Some(download_url),
        asset_name: Some(asset_name),
        asset_size: None,
        published_at: None,
        channel: "web-redirect".to_string(),
        error_message: None,
    })
}

pub fn updates_temp_dir() -> PathBuf {
    std::env::temp_dir().join("PortableHub-Updates")
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "仅支持通过 HTTPS 安全链接下载更新包".to_string())?;

    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return Err("无效的下载服务器地址".to_string());
    }

    let (host, port) = match authority.rfind(':') {
        Some(idx) if !authority[..idx].contains(']') || idx > authority.rfind(']').unwrap_or(0) => {
            let p_str = &authority[idx + 1..];
            let p = p_str
                .parse::<u16>()
                .map_err(|_| "无效的下载服务器端口".to_string())?;
            (&authority[..idx], p)
        }
        _ => (authority, 443),
    };

    if host.is_empty() {
        return Err("无效的下载主机名".to_string());
    }

    Ok((host.to_string(), port, path_and_query.to_string()))
}

fn is_allowed_update_host(host: &str) -> bool {
    let low = host.trim().to_ascii_lowercase();
    matches!(
        low.as_str(),
        "github.com"
            | "api.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
    ) || low.ends_with(".githubusercontent.com")
}

fn sanitize_asset_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .replace("..", "");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') {
        "PortableHub-Update.exe".to_string()
    } else {
        cleaned
    }
}

fn verify_file_magic(path: &Path, file_name: &str) -> Result<(), String> {
    let mut f = File::open(path).map_err(|e| format!("无法读取已下载文件：{}", e))?;
    let mut header = [0u8; 4];
    let n = f
        .read(&mut header)
        .map_err(|e| format!("读取文件头校验失败：{}", e))?;
    let low = file_name.to_ascii_lowercase();
    if low.ends_with(".exe") {
        if n < 2 || header[0] != b'M' || header[1] != b'Z' {
            return Err("下载的安装包格式无效（非有效 Windows 可执行文件）".to_string());
        }
    } else if low.ends_with(".zip") {
        if n < 2 || header[0] != b'P' || header[1] != b'K' {
            return Err("下载的压缩包格式无效（非有效 ZIP 文件）".to_string());
        }
    }
    Ok(())
}

pub fn validate_downloaded_installer(path: &Path) -> Result<PathBuf, String> {
    let dir = updates_temp_dir();
    if !dir.exists() {
        return Err("未找到更新缓存目录".to_string());
    }
    let canon_dir = fs::canonicalize(&dir).map_err(|e| format!("校验更新目录失败：{}", e))?;
    let canon_file = fs::canonicalize(path).map_err(|e| format!("安装包文件不存在：{}", e))?;
    if !canon_file.starts_with(&canon_dir) {
        return Err("拒绝执行非更新缓存目录内的安装包".to_string());
    }
    let name = canon_file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if !name.to_ascii_lowercase().ends_with(".exe") {
        return Err("仅支持直接运行 .exe 安装包".to_string());
    }
    verify_file_magic(&canon_file, name)?;
    Ok(canon_file)
}

#[cfg(windows)]
pub fn launch_installer_exe(path: &Path) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let validated = validate_downloaded_installer(path)?;
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = validated
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if code <= 32 {
        return Err(format!("启动安装程序失败（错误码 {}）", code));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn launch_installer_exe(_path: &Path) -> Result<(), String> {
    Err("当前平台不支持自动运行 Windows 安装程序".to_string())
}

#[cfg(windows)]
pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("文件不存在或已被移动".to_string());
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path.to_string_lossy()))
        .spawn()
        .map_err(|e| format!("打开资源管理器失败：{}", e))?;
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn download_update_asset<F>(
    initial_url: &str,
    asset_name: Option<&str>,
    expected_size: Option<u64>,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(UpdateDownloadProgress),
{
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders,
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };

    if DOWNLOAD_IN_PROGRESS
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("已有更新正在下载中，请稍候".to_string());
    }
    let _guard = DownloadGuard;
    DOWNLOAD_CANCELLED.store(false, Ordering::Release);

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct HandleGuard(*mut std::ffi::c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let (init_host, _, init_path) = parse_https_url(initial_url)?;
    if !is_allowed_update_host(&init_host) {
        return Err(format!("不受信任的更新下载域名：{}", init_host));
    }

    let fallback_name = init_path
        .split('?')
        .next()
        .and_then(|p| p.rsplit('/').next())
        .filter(|s| !s.is_empty())
        .unwrap_or("PortableHub-Update.exe");
    let safe_name = sanitize_asset_filename(asset_name.unwrap_or(fallback_name));

    let updates_dir = updates_temp_dir();
    fs::create_dir_all(&updates_dir).map_err(|e| format!("无法创建更新缓存目录：{}", e))?;
    let final_path = updates_dir.join(&safe_name);
    let part_path = updates_dir.join(format!("{}.part", safe_name));
    let _ = fs::remove_file(&part_path);

    let emit_error = |cb: &mut F, msg: &str, downloaded: u64, total: Option<u64>| {
        cb(UpdateDownloadProgress {
            stage: "error".to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total,
            speed_bytes_per_sec: 0,
            percent: 0.0,
            file_path: None,
            file_name: Some(safe_name.clone()),
            message: Some(msg.to_string()),
        });
    };

    on_progress(UpdateDownloadProgress {
        stage: "starting".to_string(),
        downloaded_bytes: 0,
        total_bytes: expected_size.filter(|&s| s > 0),
        speed_bytes_per_sec: 0,
        percent: 0.0,
        file_path: None,
        file_name: Some(safe_name.clone()),
        message: Some("正在连接下载服务器...".to_string()),
    });

    let ua = to_wide(&format!("PortableHub-Updater/{}", current_app_version()));
    let session_ptr = unsafe {
        let h = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if !h.is_null() {
            h
        } else {
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        }
    };
    if session_ptr.is_null() {
        let msg = "初始化 WinHTTP 下载会话失败";
        emit_error(&mut on_progress, msg, 0, expected_size);
        return Err(msg.to_string());
    }
    let _session = HandleGuard(session_ptr);
    unsafe {
        WinHttpSetTimeouts(session_ptr, 10000, 15000, 30000, 30000);
    }

    let mut current_url = initial_url.to_string();
    let max_redirects = 8usize;

    for hop in 0..=max_redirects {
        if DOWNLOAD_CANCELLED.load(Ordering::Acquire) {
            on_progress(UpdateDownloadProgress {
                stage: "cancelled".to_string(),
                downloaded_bytes: 0,
                total_bytes: expected_size.filter(|&s| s > 0),
                speed_bytes_per_sec: 0,
                percent: 0.0,
                file_path: None,
                file_name: Some(safe_name.clone()),
                message: Some("已取消下载".to_string()),
            });
            return Err("已取消下载".to_string());
        }

        let (host, port, path_and_query) = match parse_https_url(&current_url) {
            Ok(v) => v,
            Err(err) => {
                emit_error(&mut on_progress, &err, 0, expected_size);
                return Err(err);
            }
        };

        let host_w = to_wide(&host);
        let method_w = to_wide("GET");
        let path_w = to_wide(&path_and_query);

        let connect_ptr = unsafe { WinHttpConnect(session_ptr, host_w.as_ptr(), port, 0) };
        if connect_ptr.is_null() {
            let msg = format!("无法连接下载服务器 {}", host);
            emit_error(&mut on_progress, &msg, 0, expected_size);
            return Err(msg);
        }
        let _connect = HandleGuard(connect_ptr);

        let request_ptr = unsafe {
            WinHttpOpenRequest(
                connect_ptr,
                method_w.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                WINHTTP_FLAG_SECURE,
            )
        };
        if request_ptr.is_null() {
            let msg = "创建下载请求失败";
            emit_error(&mut on_progress, msg, 0, expected_size);
            return Err(msg.to_string());
        }
        let _request = HandleGuard(request_ptr);

        let disable_flag: u32 = WINHTTP_DISABLE_REDIRECTS;
        unsafe {
            WinHttpSetOption(
                request_ptr,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disable_flag as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }

        let header_w = to_wide("Accept: application/octet-stream, */*;q=0.8\r\n");
        unsafe {
            WinHttpAddRequestHeaders(
                request_ptr,
                header_w.as_ptr(),
                u32::MAX,
                WINHTTP_ADDREQ_FLAG_ADD,
            );
        }

        let sent = unsafe {
            WinHttpSendRequest(
                request_ptr,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                0,
                0,
            )
        };
        if sent == 0 {
            let msg = format!("连接下载服务器失败 ({})", host);
            emit_error(&mut on_progress, &msg, 0, expected_size);
            return Err(msg);
        }

        let received = unsafe { WinHttpReceiveResponse(request_ptr, std::ptr::null_mut()) };
        if received == 0 {
            let msg = format!("等待下载服务器响应超时 ({})", host);
            emit_error(&mut on_progress, &msg, 0, expected_size);
            return Err(msg);
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(
                request_ptr,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&mut status_code as *mut u32).cast(),
                &mut status_len,
                std::ptr::null_mut(),
            );
        }

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            if hop >= max_redirects {
                let msg = "下载重定向次数过多";
                emit_error(&mut on_progress, msg, 0, expected_size);
                return Err(msg.to_string());
            }
            let mut loc_bytes: u32 = 0;
            unsafe {
                WinHttpQueryHeaders(
                    request_ptr,
                    WINHTTP_QUERY_LOCATION,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    &mut loc_bytes,
                    std::ptr::null_mut(),
                );
            }
            let mut next_loc = None;
            if loc_bytes > 0 && loc_bytes < 16384 {
                let mut buf = vec![0u16; (loc_bytes as usize / 2) + 2];
                let mut actual = loc_bytes;
                let ok = unsafe {
                    WinHttpQueryHeaders(
                        request_ptr,
                        WINHTTP_QUERY_LOCATION,
                        std::ptr::null(),
                        buf.as_mut_ptr().cast(),
                        &mut actual,
                        std::ptr::null_mut(),
                    )
                };
                if ok != 0 {
                    let char_len = (actual as usize) / 2;
                    let raw = String::from_utf16_lossy(&buf[..char_len]).trim().to_string();
                    if !raw.is_empty() {
                        next_loc = Some(raw);
                    }
                }
            }
            let Some(loc) = next_loc else {
                let msg = "下载服务器返回了无效的重定向地址";
                emit_error(&mut on_progress, msg, 0, expected_size);
                return Err(msg.to_string());
            };
            current_url = if loc.starts_with('/') {
                if port == 443 {
                    format!("https://{}{}", host, loc)
                } else {
                    format!("https://{}:{}{}", host, port, loc)
                }
            } else {
                loc
            };
            continue;
        }

        if status_code != 200 {
            let msg = format!("下载失败，服务器返回 HTTP {}", status_code);
            emit_error(&mut on_progress, &msg, 0, expected_size);
            return Err(msg);
        }

        // Read Content-Length header if present
        let mut content_length: Option<u64> = None;
        let mut cl_bytes: u32 = 0;
        unsafe {
            WinHttpQueryHeaders(
                request_ptr,
                WINHTTP_QUERY_CONTENT_LENGTH,
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut cl_bytes,
                std::ptr::null_mut(),
            );
        }
        if cl_bytes > 0 && cl_bytes < 128 {
            let mut buf = vec![0u16; (cl_bytes as usize / 2) + 2];
            let mut actual = cl_bytes;
            let ok = unsafe {
                WinHttpQueryHeaders(
                    request_ptr,
                    WINHTTP_QUERY_CONTENT_LENGTH,
                    std::ptr::null(),
                    buf.as_mut_ptr().cast(),
                    &mut actual,
                    std::ptr::null_mut(),
                )
            };
            if ok != 0 {
                let char_len = (actual as usize) / 2;
                let text = String::from_utf16_lossy(&buf[..char_len]);
                content_length = text.trim().parse::<u64>().ok().filter(|&v| v > 0);
            }
        }
        let total_bytes = content_length.or_else(|| expected_size.filter(|&s| s > 0));

        let file = File::create(&part_path).map_err(|e| {
            let msg = format!("创建临时下载文件失败：{}", e);
            emit_error(&mut on_progress, &msg, 0, total_bytes);
            msg
        })?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);

        let started_at = Instant::now();
        let mut last_emit = Instant::now();
        let mut last_bytes: u64 = 0;
        let mut smoothed_speed: f64 = 0.0;
        let mut downloaded: u64 = 0;
        let mut chunk = vec![0u8; 64 * 1024];

        loop {
            if DOWNLOAD_CANCELLED.load(Ordering::Acquire) {
                drop(writer);
                let _ = fs::remove_file(&part_path);
                on_progress(UpdateDownloadProgress {
                    stage: "cancelled".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    speed_bytes_per_sec: 0,
                    percent: total_bytes
                        .map(|t| (downloaded as f64 / t as f64 * 100.0).min(100.0))
                        .unwrap_or(0.0),
                    file_path: None,
                    file_name: Some(safe_name.clone()),
                    message: Some("已取消下载".to_string()),
                });
                return Err("已取消下载".to_string());
            }

            let mut avail: u32 = 0;
            let ok_avail = unsafe { WinHttpQueryDataAvailable(request_ptr, &mut avail) };
            if ok_avail == 0 {
                drop(writer);
                let _ = fs::remove_file(&part_path);
                let msg = "下载连接中断，请检查网络后重试";
                emit_error(&mut on_progress, msg, downloaded, total_bytes);
                return Err(msg.to_string());
            }
            if avail == 0 {
                break;
            }

            let to_read = (avail as usize).min(chunk.len());
            let mut read: u32 = 0;
            let ok_read = unsafe {
                WinHttpReadData(
                    request_ptr,
                    chunk.as_mut_ptr().cast(),
                    to_read as u32,
                    &mut read,
                )
            };
            if ok_read == 0 {
                drop(writer);
                let _ = fs::remove_file(&part_path);
                let msg = "读取更新包数据失败，请重试";
                emit_error(&mut on_progress, msg, downloaded, total_bytes);
                return Err(msg.to_string());
            }
            if read == 0 {
                break;
            }

            if let Err(e) = writer.write_all(&chunk[..read as usize]) {
                drop(writer);
                let _ = fs::remove_file(&part_path);
                let msg = format!("写入临时文件失败：{}", e);
                emit_error(&mut on_progress, &msg, downloaded, total_bytes);
                return Err(msg);
            }
            downloaded += read as u64;

            let elapsed_since_emit = last_emit.elapsed();
            if elapsed_since_emit >= Duration::from_millis(80) {
                let dt = elapsed_since_emit.as_secs_f64().max(0.001);
                let inst_speed = (downloaded.saturating_sub(last_bytes)) as f64 / dt;
                smoothed_speed = if smoothed_speed <= 0.0 {
                    inst_speed
                } else {
                    smoothed_speed * 0.65 + inst_speed * 0.35
                };
                last_bytes = downloaded;
                last_emit = Instant::now();

                let percent = total_bytes
                    .map(|t| (downloaded as f64 / t as f64 * 100.0).min(99.9))
                    .unwrap_or(0.0);

                on_progress(UpdateDownloadProgress {
                    stage: "downloading".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    speed_bytes_per_sec: smoothed_speed as u64,
                    percent,
                    file_path: None,
                    file_name: Some(safe_name.clone()),
                    message: None,
                });
            }
        }

        if let Err(e) = writer.flush() {
            drop(writer);
            let _ = fs::remove_file(&part_path);
            let msg = format!("刷新临时文件失败：{}", e);
            emit_error(&mut on_progress, &msg, downloaded, total_bytes);
            return Err(msg);
        }
        drop(writer);

        let avg_speed = (downloaded as f64 / started_at.elapsed().as_secs_f64().max(0.001)) as u64;
        on_progress(UpdateDownloadProgress {
            stage: "verifying".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            speed_bytes_per_sec: avg_speed,
            percent: 100.0,
            file_path: None,
            file_name: Some(safe_name.clone()),
            message: Some("正在校验安装包完整性...".to_string()),
        });

        if downloaded == 0 {
            let _ = fs::remove_file(&part_path);
            let msg = "下载的文件为空，请重试";
            emit_error(&mut on_progress, msg, 0, total_bytes);
            return Err(msg.to_string());
        }
        if let Some(expected_cl) = content_length {
            if downloaded != expected_cl {
                let _ = fs::remove_file(&part_path);
                let msg = format!(
                    "下载文件不完整（已接收 {} / 应为 {} 字节）",
                    downloaded, expected_cl
                );
                emit_error(&mut on_progress, &msg, downloaded, total_bytes);
                return Err(msg);
            }
        }
        if let Err(err) = verify_file_magic(&part_path, &safe_name) {
            let _ = fs::remove_file(&part_path);
            emit_error(&mut on_progress, &err, downloaded, total_bytes);
            return Err(err);
        }

        let _ = fs::remove_file(&final_path);
        fs::rename(&part_path, &final_path).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            let msg = format!("保存更新包失败：{}", e);
            emit_error(&mut on_progress, &msg, downloaded, total_bytes);
            msg
        })?;

        on_progress(UpdateDownloadProgress {
            stage: "ready".to_string(),
            downloaded_bytes: downloaded,
            total_bytes: Some(downloaded),
            speed_bytes_per_sec: avg_speed,
            percent: 100.0,
            file_path: Some(final_path.to_string_lossy().into_owned()),
            file_name: Some(safe_name.clone()),
            message: Some("更新包已下载就绪".to_string()),
        });

        return Ok(final_path);
    }

    Err("下载重定向异常".to_string())
}

#[cfg(not(windows))]
pub fn download_update_asset<F>(
    _initial_url: &str,
    _asset_name: Option<&str>,
    _expected_size: Option<u64>,
    _on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(UpdateDownloadProgress),
{
    Err("当前平台暂未启用 WinHTTP 软件内下载".to_string())
}

#[cfg(windows)]
fn fetch_https(
    host: &str,
    path: &str,
    accept_github_json: bool,
    follow_redirects: bool,
) -> Result<HttpResponse, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_DISABLE_REDIRECTS,
        WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders,
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct HandleGuard(*mut std::ffi::c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let ua = to_wide(&format!("PortableHub-Updater/{}", current_app_version()));
    let host_w = to_wide(host);
    let method_w = to_wide("GET");
    let path_w = to_wide(path);

    let session_ptr = unsafe {
        let h = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if !h.is_null() {
            h
        } else {
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        }
    };
    if session_ptr.is_null() {
        return Err("初始化 WinHTTP 网络会话失败".to_string());
    }
    let _session = HandleGuard(session_ptr);

    unsafe {
        WinHttpSetTimeouts(session_ptr, 6000, 6000, 8000, 8000);
    }

    let connect_ptr = unsafe {
        WinHttpConnect(
            session_ptr,
            host_w.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        )
    };
    if connect_ptr.is_null() {
        return Err(format!("无法连接到服务器 {}", host));
    }
    let _connect = HandleGuard(connect_ptr);

    let request_ptr = unsafe {
        WinHttpOpenRequest(
            connect_ptr,
            method_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request_ptr.is_null() {
        return Err("创建 HTTPS 请求失败".to_string());
    }
    let _request = HandleGuard(request_ptr);

    if !follow_redirects {
        let disable_flag: u32 = WINHTTP_DISABLE_REDIRECTS;
        unsafe {
            WinHttpSetOption(
                request_ptr,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disable_flag as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    let header_str = if accept_github_json {
        "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n"
    } else {
        "Accept: application/atom+xml, text/xml, text/html;q=0.8, */*;q=0.5\r\n"
    };
    let header_w = to_wide(header_str);
    unsafe {
        WinHttpAddRequestHeaders(
            request_ptr,
            header_w.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD,
        );
    }

    let sent = unsafe {
        WinHttpSendRequest(
            request_ptr,
            std::ptr::null(),
            0,
            std::ptr::null(),
            0,
            0,
            0,
        )
    };
    if sent == 0 {
        return Err(format!("网络请求发送失败 ({})", host));
    }

    let received = unsafe { WinHttpReceiveResponse(request_ptr, std::ptr::null_mut()) };
    if received == 0 {
        return Err(format!("等待 {} 响应超时", host));
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request_ptr,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            (&mut status_code as *mut u32).cast(),
            &mut status_len,
            std::ptr::null_mut(),
        );
    }

    let mut location: Option<String> = None;
    let mut loc_bytes: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            request_ptr,
            WINHTTP_QUERY_LOCATION,
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut loc_bytes,
            std::ptr::null_mut(),
        );
    }
    if loc_bytes > 0 && loc_bytes < 8192 {
        let mut buf = vec![0u16; (loc_bytes as usize / 2) + 2];
        let mut actual = loc_bytes;
        let ok = unsafe {
            WinHttpQueryHeaders(
                request_ptr,
                WINHTTP_QUERY_LOCATION,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                &mut actual,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 {
            let char_len = (actual as usize) / 2;
            location = Some(String::from_utf16_lossy(&buf[..char_len]).trim().to_string());
        }
    }

    let mut body_bytes: Vec<u8> = Vec::new();
    const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
    if follow_redirects {
        loop {
            let mut avail: u32 = 0;
            let ok = unsafe { WinHttpQueryDataAvailable(request_ptr, &mut avail) };
            if ok == 0 || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(32768);
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            let ok_read = unsafe {
                WinHttpReadData(
                    request_ptr,
                    chunk.as_mut_ptr().cast(),
                    to_read as u32,
                    &mut read,
                )
            };
            if ok_read == 0 || read == 0 {
                break;
            }
            body_bytes.extend_from_slice(&chunk[..read as usize]);
            if body_bytes.len() >= MAX_BODY_BYTES {
                break;
            }
        }
    }

    Ok(HttpResponse {
        status: status_code,
        location,
        body: String::from_utf8_lossy(&body_bytes).into_owned(),
    })
}

#[cfg(not(windows))]
fn fetch_https(
    _host: &str,
    _path: &str,
    _accept_github_json: bool,
    _follow_redirects: bool,
) -> Result<HttpResponse, String> {
    Err("当前平台暂未启用 WinHTTP 更新通道".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("2.0.0", "v2.0.1"));
        assert!(is_newer_version("v2.0.0", "2.1"));
        assert!(!is_newer_version("2.0.0", "v2.0.0"));
        assert!(!is_newer_version("2.0.0", "v1.9.9"));
        assert!(!is_newer_version("2.0.0", "2.0.0-beta.1"));
        assert!(is_newer_version("2.0.0-beta.1", "2.0.0"));
    }

    #[test]
    fn parses_github_rest_json_and_picks_preferred_asset() {
        let sample = r####"{
            "tag_name": "v2.2.0",
            "name": "PortableHub v2.2.0",
            "body": "### 新增\n- 支持安装版与 C 盘数据存储",
            "html_url": "https://github.com/candy-blue/PortableHub/releases/tag/v2.2.0",
            "published_at": "2027-01-01T10:00:00Z",
            "assets": [
                {"name": "PortableHub-v2.2.0-Setup-x64.exe", "browser_download_url": "https://example.com/setup.exe", "size": 9000000},
                {"name": "PortableHub-v2-Portable-Light.zip", "browser_download_url": "https://example.com/light.zip", "size": 3100000}
            ]
        }"####;

        let portable_res = parse_rest_release_json(sample, "2.1.0", false).unwrap();
        assert!(portable_res.has_update);
        assert_eq!(portable_res.latest_version, "v2.2.0");
        assert_eq!(
            portable_res.asset_name.as_deref(),
            Some("PortableHub-v2-Portable-Light.zip")
        );
        assert_eq!(
            portable_res.download_url.as_deref(),
            Some("https://example.com/light.zip")
        );
        assert_eq!(portable_res.channel, "rest-api");

        let installer_res = parse_rest_release_json(sample, "2.1.0", true).unwrap();
        assert_eq!(
            installer_res.asset_name.as_deref(),
            Some("PortableHub-v2.2.0-Setup-x64.exe")
        );
        assert_eq!(
            installer_res.download_url.as_deref(),
            Some("https://example.com/setup.exe")
        );
    }

    #[test]
    fn parses_github_atom_feed_fallback() {
        let atom = r#"<?xml version="1.0" encoding="UTF-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
          <entry>
            <id>tag:github.com,2008:Repository/123/v2.2.0</id>
            <updated>2026-12-31T12:00:00Z</updated>
            <link rel="alternate" type="text/html" href="https://github.com/candy-blue/PortableHub/releases/tag/v2.2.0"/>
            <title>PortableHub 2.2.0</title>
            <content type="html">&lt;ul&gt;&lt;li&gt;性能优化&lt;/li&gt;&lt;/ul&gt;</content>
          </entry>
        </feed>"#;

        let res = parse_atom_feed(atom, "2.0.0", true).unwrap();
        assert!(res.has_update);
        assert_eq!(res.latest_version, "v2.2.0");
        assert_eq!(res.channel, "atom-feed");
        assert!(res.release_notes.unwrap().contains("性能优化"));
        assert_eq!(
            res.asset_name.as_deref(),
            Some("PortableHub-v2.2.0-Setup-x64.exe")
        );
        assert_eq!(
            res.download_url.as_deref(),
            Some("https://github.com/candy-blue/PortableHub/releases/download/v2.2.0/PortableHub-v2.2.0-Setup-x64.exe")
        );
    }

    #[test]
    fn parses_redirect_location_fallback() {
        let res = parse_redirect_location(
            "https://github.com/candy-blue/PortableHub/releases/tag/v2.0.5",
            "2.0.0",
            false,
        )
        .unwrap();
        assert!(res.has_update);
        assert_eq!(res.latest_version, "v2.0.5");
        assert_eq!(res.channel, "web-redirect");
        assert_eq!(
            res.asset_name.as_deref(),
            Some("PortableHub-v2-Portable-Light.zip")
        );
        assert_eq!(
            res.download_url.as_deref(),
            Some("https://github.com/candy-blue/PortableHub/releases/download/v2.0.5/PortableHub-v2-Portable-Light.zip")
        );
    }

    #[test]
    fn parses_https_urls_and_rejects_invalid() {
        let (h, p, pq) = parse_https_url("https://github.com/candy-blue/PortableHub/releases/download/v2.2.1/app.exe?raw=1").unwrap();
        assert_eq!(h, "github.com");
        assert_eq!(p, 443);
        assert_eq!(pq, "/candy-blue/PortableHub/releases/download/v2.2.1/app.exe?raw=1");

        let (h2, p2, pq2) = parse_https_url("https://objects.githubusercontent.com:8443/file").unwrap();
        assert_eq!(h2, "objects.githubusercontent.com");
        assert_eq!(p2, 8443);
        assert_eq!(pq2, "/file");

        assert!(parse_https_url("http://github.com/insecure.exe").is_err());
        assert!(parse_https_url("https://user:pass@github.com/a.exe").is_err());
        assert!(parse_https_url("file:///C:/temp/a.exe").is_err());
    }

    #[test]
    fn validates_allowed_update_hosts() {
        assert!(is_allowed_update_host("github.com"));
        assert!(is_allowed_update_host("api.github.com"));
        assert!(is_allowed_update_host("objects.githubusercontent.com"));
        assert!(is_allowed_update_host("release-assets.githubusercontent.com"));
        assert!(is_allowed_update_host("media.githubusercontent.com"));
        assert!(!is_allowed_update_host("evil.example.com"));
        assert!(!is_allowed_update_host("github.com.evil.com"));
    }

    #[test]
    fn sanitizes_download_filename() {
        assert_eq!(
            sanitize_asset_filename("../../Windows/System32/PortableHub-v2.2.1-Setup-x64.exe"),
            "PortableHub-v2.2.1-Setup-x64.exe"
        );
        assert_eq!(
            sanitize_asset_filename("PortableHub v2 (Setup).exe"),
            "PortableHubv2Setup.exe"
        );
        assert_eq!(sanitize_asset_filename("..."), "PortableHub-Update.exe");
    }
}

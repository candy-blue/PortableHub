use serde::{Deserialize, Serialize};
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
            if let Some(parsed) = parse_atom_feed(&resp.body, current_ver) {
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
                if let Some(parsed) = parse_redirect_location(loc, current_ver) {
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

fn parse_atom_feed(xml: &str, current_ver: &str) -> Option<UpdateCheckResult> {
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

    Some(UpdateCheckResult {
        current_version: current_display,
        latest_version: latest_display.clone(),
        has_update: is_newer_version(current_ver, &tag_clean),
        release_title: title.or(Some(latest_display)),
        release_notes: notes,
        release_url,
        download_url: None,
        asset_name: None,
        asset_size: None,
        published_at: updated,
        channel: "atom-feed".to_string(),
        error_message: None,
    })
}

fn parse_redirect_location(location: &str, current_ver: &str) -> Option<UpdateCheckResult> {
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

    Some(UpdateCheckResult {
        current_version: current_display,
        latest_version: latest_display.clone(),
        has_update: is_newer_version(current_ver, &tag_clean),
        release_title: Some(latest_display),
        release_notes: None,
        release_url,
        download_url: None,
        asset_name: None,
        asset_size: None,
        published_at: None,
        channel: "web-redirect".to_string(),
        error_message: None,
    })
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

        let res = parse_atom_feed(atom, "2.0.0").unwrap();
        assert!(res.has_update);
        assert_eq!(res.latest_version, "v2.2.0");
        assert_eq!(res.channel, "atom-feed");
        assert!(res.release_notes.unwrap().contains("性能优化"));
    }

    #[test]
    fn parses_redirect_location_fallback() {
        let res = parse_redirect_location(
            "https://github.com/candy-blue/PortableHub/releases/tag/v2.0.5",
            "2.0.0",
        )
        .unwrap();
        assert!(res.has_update);
        assert_eq!(res.latest_version, "v2.0.5");
        assert_eq!(res.channel, "web-redirect");
    }
}

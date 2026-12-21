//! Tool catalog: `catalog.json` -> each repository's `nimvoro.json` -> latest GitHub Release.
//! The launcher knows nothing about the tools in advance: a new tool is one line in `catalog.json` (see docs/ADDING_A_TOOL.md).
//!
//! Error strings returned here are codes (`E_...[:arg|arg]`) that the frontend translates; see `src/i18n.ts`.

use crate::platform;
use crate::store::{self, data_dir};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// Repository of the launcher itself: the fresh `catalog.json` and launcher updates come from here.
pub const LAUNCHER_REPO: &str = "GrigoryyKach/nimvoro";
/// Copy of the catalog baked into the build, used when there is no network on the first start.
const BUNDLED_CATALOG: &str = include_str!("../../catalog.json");
/// Tools that left the catalog (renamed or dropped). Cached entries and installed records for them are ignored.
pub const RETIRED_IDS: [&str; 1] = ["transluent"];

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct CatalogEntry {
    pub id: String,
    pub repo: String,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub version: String,
    pub published_at: String,
    pub url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
    /// `sha256:<hex>`: GitHub computes it for every release file.
    pub digest: Option<String>,
    /// Built from the tag alone (the API did not answer): the file name, size and digest still have to be fetched
    /// from the API before an installation. Never mixed with data of an older release.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub id: String,
    pub repo: String,
    /// `nimvoro.json` as is: the frontend picks the fields it needs (including `i18n`).
    pub manifest: Value,
    pub release: Option<Release>,
    /// What went wrong while loading (no release, no network...), as an error code.
    pub error: Option<String>,
}

impl Tool {
    /// Display name from the manifest (English base field).
    pub fn name(&self) -> String {
        self.manifest["name"].as_str().unwrap_or(&self.id).to_string()
    }
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Cache {
    fetched_at: u64,
    tools: Vec<Tool>,
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("NIMVORO/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("http client")
}

fn github_get(c: &reqwest::Client, url: &str) -> reqwest::RequestBuilder {
    let mut r = c.get(url).header("Accept", "application/vnd.github+json");
    // Optional: a token raises the API limit from 60 to 5000 requests per hour.
    if let Ok(t) = std::env::var("GITHUB_TOKEN") {
        if !t.is_empty() {
            r = r.bearer_auth(t);
        }
    }
    r.timeout(Duration::from_secs(20))
}

/// Test override: a local mirror of GitHub. With `NIMVORO_TEST_BASE_URL=http://127.0.0.1:8000` the launcher reads
/// `<base>/<repo>/main/<path>` instead of raw.githubusercontent.com and `<base>/repos/<repo>/releases/latest` instead of the API.
pub const TEST_BASE_ENV: &str = "NIMVORO_TEST_BASE_URL";

pub fn test_base() -> Option<String> {
    std::env::var(TEST_BASE_ENV).ok().map(|b| b.trim_end_matches('/').to_string()).filter(|b| !b.is_empty())
}

/// Where `raw_url` points: the frontend builds icon and screenshot URLs from it.
pub fn raw_base() -> String {
    test_base().unwrap_or_else(|| "https://raw.githubusercontent.com".into())
}

fn api_base() -> String {
    test_base().map(|b| format!("{b}/repos")).unwrap_or_else(|| "https://api.github.com/repos".into())
}

pub fn raw_url(repo: &str, path: &str) -> String {
    format!("{}/{repo}/main/{}", raw_base(), path.trim_start_matches('/'))
}

async fn fetch_catalog(c: &reqwest::Client) -> Vec<CatalogEntry> {
    let remote = async {
        let r = c.get(raw_url(LAUNCHER_REPO, "catalog.json")).timeout(Duration::from_secs(15)).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.json::<Vec<CatalogEntry>>().await.ok()
    };
    let list = match remote.await {
        Some(list) if !list.is_empty() => list,
        _ => serde_json::from_str(BUNDLED_CATALOG).unwrap_or_default(),
    };
    list.into_iter().filter(|e| !RETIRED_IDS.contains(&e.id.as_str())).collect()
}

pub fn parse_release(v: &Value, asset_name: Option<&str>) -> Release {
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    let asset = v["assets"].as_array().and_then(|list| {
        list.iter().find(|a| {
            let name = a["name"].as_str().unwrap_or_default();
            match asset_name {
                // "*-setup.exe": any name with this ending.
                Some(n) if n.starts_with('*') => name.ends_with(&n[1..]),
                Some(n) => name == n,
                // Without a name only Windows has a default (a zip); on Linux an unnamed asset is never guessed.
                None => cfg!(windows) && name.ends_with(".zip"),
            }
        })
    });
    Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        tag,
        published_at: v["published_at"].as_str().unwrap_or_default().to_string(),
        url: v["html_url"].as_str().unwrap_or_default().to_string(),
        asset_name: asset.and_then(|a| a["name"].as_str()).map(str::to_string),
        asset_url: asset.and_then(|a| a["browser_download_url"].as_str()).map(str::to_string),
        asset_size: asset.and_then(|a| a["size"].as_u64()).unwrap_or(0),
        digest: asset.and_then(|a| a["digest"].as_str()).map(str::to_string),
        partial: false,
    }
}

/// Base of the github.com pages (not the API): the `releases/latest` redirect is read from here.
fn web_base() -> String {
    test_base().unwrap_or_else(|| "https://github.com".into())
}

/// Client that does not follow redirects: the answer of `releases/latest` is the redirect itself.
fn redirect_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("NIMVORO/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("http client")
}

/// Tag from the `Location` of `github.com/<repo>/releases/latest`. Pure function (no network).
/// `Ok(Some(tag))`: a redirect to `.../releases/tag/<tag>`. `Ok(None)`: no releases (a repository without releases
/// redirects to `/releases`, a missing one answers 404). `Err`: anything unexpected.
pub fn parse_latest_redirect(status: u16, location: Option<&str>) -> Result<Option<String>, String> {
    match status {
        301 | 302 | 303 | 307 | 308 => {
            let loc = location.unwrap_or_default();
            let Some(i) = loc.find("/releases/tag/") else { return Ok(None) };
            let rest = &loc[i + "/releases/tag/".len()..];
            let tag = rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
            Ok((!tag.is_empty() && !tag.contains('/')).then(|| tag.to_string()))
        }
        404 => Ok(None),
        403 | 429 => Err("E_RATE_LIMIT".into()),
        s => Err(format!("E_GITHUB_STATUS:{s}")),
    }
}

/// Latest release tag without the API (it does not count against the 60 requests per hour of the API limit).
pub async fn latest_tag(repo: &str) -> Result<Option<String>, String> {
    let r = redirect_client()
        .get(format!("{}/{repo}/releases/latest", web_base()))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("E_NETWORK:{e}"))?;
    let loc = r.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()).map(str::to_string);
    parse_latest_redirect(r.status().as_u16(), loc.as_deref())
}

/// Release known only by its tag. The file URL is built from the exact asset name of the manifest (none for a pattern).
pub fn release_from_tag(repo: &str, tag: &str, asset_name: Option<&str>) -> Release {
    let name = asset_name.filter(|n| !n.starts_with('*'));
    Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        tag: tag.to_string(),
        published_at: String::new(),
        url: format!("https://github.com/{repo}/releases/tag/{tag}"),
        asset_name: name.map(str::to_string),
        asset_url: name.map(|n| format!("{}/{repo}/releases/download/{tag}/{n}", web_base())),
        asset_size: 0,
        digest: None,
        partial: true,
    }
}

/// Message code for the rate limit: with the minutes until the reset when GitHub told us.
fn rate_limit_code(h: &reqwest::header::HeaderMap) -> String {
    let reset = h.get("x-ratelimit-reset").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
    match reset {
        Some(at) => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            format!("E_RATE_LIMIT_IN:{}", ((at.saturating_sub(now) + 59) / 60).max(1))
        }
        None => "E_RATE_LIMIT".into(),
    }
}

/// Whether a cached release can be used as is for `tag`: same tag, full data from the API, the file of this manifest is there.
pub fn cache_is_complete(rel: &Release, tag: &str, asset_name: Option<&str>) -> bool {
    let name_ok = match (asset_name, rel.asset_name.as_deref()) {
        (Some(n), Some(a)) if n.starts_with('*') => a.ends_with(&n[1..]),
        (Some(n), Some(a)) => n == a,
        (None, Some(a)) => a.ends_with(".zip"),
        _ => false,
    };
    !rel.partial && rel.tag == tag && rel.asset_url.is_some() && name_ok
}

pub async fn latest_release(c: &reqwest::Client, repo: &str, asset_name: Option<&str>) -> Result<Release, String> {
    let r = github_get(c, &format!("{}/{repo}/releases/latest", api_base()))
        .send()
        .await
        .map_err(|e| format!("E_NETWORK:{e}"))?;
    match r.status().as_u16() {
        200 => {}
        404 => return Err("E_NO_RELEASES".into()),
        403 | 429 => return Err(rate_limit_code(r.headers())),
        s => return Err(format!("E_GITHUB_STATUS:{s}")),
    }
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok(parse_release(&v, asset_name))
}

/// The API tells nothing useful when the manifest names no file for this OS (a Windows-only tool seen from Linux; an
/// unnamed asset is only guessed on Windows). Such a tool is not installable here, so it costs no API call.
pub fn no_asset_for_os(os: &str, asset_name: Option<&str>) -> bool {
    os != "windows" && asset_name.is_none()
}

/// Release of a catalog tool with as few API calls as possible: the tag comes from the redirect; the API is only asked
/// when the tag is new (or the cache is incomplete). When the API refuses (limit), a newer tag is still shown as available.
async fn resolve_release(c: &reqwest::Client, repo: &str, asset_name: Option<&str>, cached: Option<&Release>) -> Result<Release, String> {
    let Some(tag) = latest_tag(repo).await? else { return Err("E_NO_RELEASES".into()) };
    if no_asset_for_os(platform::OS, asset_name) {
        // Same outcome as before (no file, so `E_NO_ASSET`), without asking the API.
        return Ok(Release { partial: false, ..release_from_tag(repo, &tag, None) });
    }
    if let Some(rel) = cached.filter(|r| cache_is_complete(r, &tag, asset_name)) {
        return Ok(rel.clone());
    }
    match latest_release(c, repo, asset_name).await {
        Ok(rel) => Ok(rel),
        Err(e) if e.starts_with("E_RATE_LIMIT") || e.starts_with("E_NETWORK") || e.starts_with("E_GITHUB_STATUS") => {
            Ok(release_from_tag(repo, &tag, asset_name))
        }
        Err(e) => Err(e),
    }
}

/// Fetches the full release through the API for an installation (digest included). Errors keep their codes
/// (`E_RATE_LIMIT_IN:<min>`), so an installation never starts without a checksum it could not get.
pub async fn full_release(tool: &Tool) -> Result<Release, String> {
    let asset = platform::manifest_str(&tool.manifest, "asset", platform::OS);
    let rel = latest_release(&client(), &tool.repo, asset.as_deref()).await?;
    if rel.asset_url.is_none() {
        return Err("E_NO_ASSET".into());
    }
    #[cfg(target_os = "macos")]
    if !valid_mac_asset(tool, &rel) || tool.release.as_ref().is_some_and(|old| old.version != rel.version) {
        return Err("E_CHECKSUM".into());
    }
    Ok(rel)
}

/// Remembers a release read outside of `load` (before an installation), so the next start does not ask the API again.
pub fn remember_release(id: &str, rel: &Release) {
    let path = data_dir().join(if cfg!(target_os = "macos") { "mac-releases.json" } else { "cache.json" });
    let Some(mut cache) = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Cache>(&s).ok()) else { return };
    if let Some(t) = cache.tools.iter_mut().find(|t| t.id == id) {
        t.release = Some(rel.clone());
        let _ = store::write_json(&path, &cache);
    }
}

async fn fetch_tool(c: &reqwest::Client, e: &CatalogEntry, cached: Option<&Tool>) -> Tool {
    let manifest = async {
        let r = c.get(raw_url(&e.repo, "nimvoro.json")).timeout(Duration::from_secs(15)).send().await.map_err(|e| format!("E_NETWORK:{e}"))?;
        if !r.status().is_success() {
            return Err(format!("E_NO_MANIFEST:{}", r.status().as_u16()));
        }
        r.json::<Value>().await.map_err(|e| format!("E_MANIFEST_PARSE:{e}"))
    };
    let (manifest, release) = match manifest.await {
        Ok(m) => {
            let asset = platform::manifest_str(&m, "asset", platform::OS);
            let rel = resolve_release(c, &e.repo, asset.as_deref(), cached.and_then(|t| t.release.as_ref())).await;
            (Ok(m), rel)
        }
        Err(err) => (Err(err), Err(String::new())),
    };
    let error = match (&manifest, &release) {
        (Err(e), _) => Some(e.clone()),
        (_, Err(e)) => Some(e.clone()),
        (_, Ok(r)) if r.asset_url.is_none() && !r.partial => Some("E_NO_ASSET".into()),
        _ => None,
    };
    Tool {
        id: e.id.clone(),
        repo: e.repo.clone(),
        manifest: manifest.unwrap_or(Value::Null),
        release: release.ok(),
        error,
    }
}

/// Loads the catalog. `refresh = false` takes it from the cache when there is one (start without network or update check).
pub async fn load(refresh: bool) -> Vec<Tool> {
    #[cfg(target_os = "macos")]
    if platform::OS == "macos" { return load_mac(refresh).await; }
    let path = data_dir().join("cache.json");
    let mut cached: Cache = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    cached.tools.retain(|t| !RETIRED_IDS.contains(&t.id.as_str()));
    // Errors cached by 1.0.0 are Russian sentences, not codes; drop them rather than show them in the wrong language.
    for t in &mut cached.tools {
        if t.error.as_deref().is_some_and(|e| !e.starts_with("E_")) {
            t.error = None;
        }
    }
    if !refresh && !cached.tools.is_empty() {
        return cached.tools;
    }
    let c = client();
    let entries = fetch_catalog(&c).await;
    let fresh = futures_util::future::join_all(entries.iter().map(|e| fetch_tool(&c, e, cached.tools.iter().find(|t| t.id == e.id)))).await;
    // Where loading failed, keep what the cache had, but with the error attached.
    let tools: Vec<Tool> = fresh
        .into_iter()
        .map(|mut t| {
            if let Some(old) = cached.tools.iter().find(|o| o.id == t.id) {
                if t.manifest.is_null() {
                    t.manifest = old.manifest.clone();
                }
                if t.release.is_none() {
                    t.release = old.release.clone();
                }
            }
            t
        })
        .collect();
    let _ = store::write_json(&path, &Cache { fetched_at: store::now_ms(), tools: tools.clone() });
    tools
}

#[cfg(target_os = "macos")]
pub(crate) fn bundled_package(url: &str) -> Option<&'static [u8]> {
    match url {
        "bundled:save-urls" => Some(include_bytes!("../macos/SaveUrls-macos-arm64.tar.gz")),
        "bundled:planora" => Some(include_bytes!("../macos/Planora-macos-arm64.tar.gz")),
        "bundled:remindo" => Some(include_bytes!("../macos/Remindo-macos-arm64.tar.gz")),
        "bundled:snapper" => Some(include_bytes!("../macos/Snapper-macos-arm64.tar.gz")),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn mac_catalog() -> Vec<Tool> {
    [
        (include_str!("../macos/nimvoro.json"), "v1.8.2", include_str!("../macos/save.sha256")),
        (include_str!("../macos/planora.json"), "v1.9.0", include_str!("../macos/planora.sha256")),
        (include_str!("../macos/remindo.json"), "v1.0.3", include_str!("../macos/remindo.sha256")),
        (include_str!("../macos/snapper.json"), "v1.8.1", include_str!("../macos/snapper.sha256")),
    ].into_iter().map(|(json, tag, digest)| {
        let manifest: Value = serde_json::from_str(json).expect("bundled manifest");
        let id = manifest["id"].as_str().expect("tool id").to_owned();
        let repo = format!("GrigoryyKach/{id}");
        let mut release = release_from_tag(&repo, tag, manifest["macos"]["asset"].as_str());
        let url = format!("bundled:{id}");
        release.asset_size = bundled_package(&url).expect("bundled archive").len() as u64;
        release.asset_url = Some(url);
        release.digest = Some(format!("sha256:{}", digest.trim()));
        release.partial = false;
        Tool { id, repo, manifest, release: Some(release), error: None }
    }).collect()
}

// A newer Windows/Linux tag alone is not an installable Mac update.
#[cfg(target_os = "macos")]
fn valid_mac_asset(tool: &Tool, rel: &Release) -> bool {
    let Some(name) = tool.manifest["macos"]["asset"].as_str() else { return false };
    let expected = format!("https://github.com/{}/releases/download/{}/{}", tool.repo, rel.tag, name);
    !rel.partial && rel.asset_name.as_deref() == Some(name)
        && rel.asset_url.as_deref() == Some(expected.as_str())
        && rel.digest.as_deref().and_then(|d| d.strip_prefix("sha256:"))
            .is_some_and(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(target_os = "macos")]
async fn load_mac(refresh: bool) -> Vec<Tool> {
    let path = data_dir().join("mac-releases.json");
    let cache: Cache = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut tools = mac_catalog();
    let c = client();
    futures_util::future::join_all(tools.iter_mut().map(|tool| async {
        let Some(local) = tool.release.as_ref() else { return };
        let cached = cache.tools.iter().find(|t| t.id == tool.id).and_then(|t| t.release.as_ref())
            .filter(|r| valid_mac_asset(tool, r) && crate::is_newer(&r.version, &local.version));
        if !refresh {
            if let Some(rel) = cached { tool.release = Some(rel.clone()); }
            return;
        }
        // Keep the embedded package when offline or when the latest release lacks a Mac build.
        let Ok(Some(tag)) = latest_tag(&tool.repo).await else { return };
        if !crate::is_newer(&tag, &local.version) { return; }
        if let Some(rel) = cached.filter(|r| r.tag == tag) {
            tool.release = Some(rel.clone());
            return;
        }
        let name = tool.manifest["macos"]["asset"].as_str();
        if let Ok(rel) = latest_release(&c, &tool.repo, name).await {
            if rel.tag == tag && valid_mac_asset(tool, &rel) {
                tool.release = Some(rel);
            }
        }
    })).await;
    if refresh {
        let _ = store::write_json(&path, &Cache { fetched_at: store::now_ms(), tools: tools.clone() });
    }
    tools
}

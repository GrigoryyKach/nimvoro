//! Update checks without the GitHub API: the redirect parser, the cache rules, the installer folder argument, and a
//! local mirror of GitHub that counts requests (a normal start or check with no new versions must make 0 API calls).
use nimvoro_lib::catalog::{self, cache_is_complete, no_asset_for_os, parse_latest_redirect, release_from_tag, Release};
#[cfg(windows)]
use nimvoro_lib::updater::nsis_install_dir_arg;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
#[cfg(windows)]
use std::path::Path;
use std::sync::{Arc, Mutex};

#[test]
fn parses_latest_redirect() {
    let loc = "https://github.com/GrigoryyKach/random-wheel/releases/tag/v1.2.3";
    assert_eq!(parse_latest_redirect(302, Some(loc)), Ok(Some("v1.2.3".into())));
    assert_eq!(parse_latest_redirect(301, Some("/o/r/releases/tag/v2.0.0?x=1")), Ok(Some("v2.0.0".into())));
    // A repository without releases redirects to the release list; a missing one answers 404.
    assert_eq!(parse_latest_redirect(302, Some("https://github.com/o/r/releases")), Ok(None));
    assert_eq!(parse_latest_redirect(302, None), Ok(None));
    assert_eq!(parse_latest_redirect(404, None), Ok(None));
    assert_eq!(parse_latest_redirect(429, None), Err("E_RATE_LIMIT".into()));
    assert_eq!(parse_latest_redirect(500, None), Err("E_GITHUB_STATUS:500".into()));
}

fn full(tag: &str, name: &str) -> Release {
    Release {
        tag: tag.into(),
        version: tag.trim_start_matches('v').into(),
        published_at: "2026-01-01T00:00:00Z".into(),
        url: String::new(),
        asset_name: Some(name.into()),
        asset_url: Some(format!("https://x/{name}")),
        asset_size: 5,
        digest: Some("sha256:ab".into()),
        partial: false,
    }
}

#[test]
fn no_api_without_an_asset_for_this_os() {
    // Linux: a manifest without a `linux` asset is not installable, so no API call; Windows keeps the default-zip guess.
    assert!(no_asset_for_os("linux", None));
    assert!(!no_asset_for_os("linux", Some("T.tar.gz")));
    assert!(!no_asset_for_os("windows", None));
    assert!(!no_asset_for_os("windows", Some("T.zip")));
}

#[test]
fn cache_rules() {
    let r = full("v1.0.0", "A.zip");
    assert!(cache_is_complete(&r, "v1.0.0", Some("A.zip")));
    assert!(cache_is_complete(&r, "v1.0.0", Some("*.zip")));
    assert!(!cache_is_complete(&r, "v1.0.1", Some("A.zip")), "new tag");
    assert!(!cache_is_complete(&r, "v1.0.0", Some("B.zip")), "other asset in the manifest");
    assert!(!cache_is_complete(&Release { asset_url: None, ..r.clone() }, "v1.0.0", Some("A.zip")));
    let p = release_from_tag("o/r", "v1.0.1", Some("A.zip"));
    assert!(p.partial && !cache_is_complete(&p, "v1.0.1", Some("A.zip")), "a tag-only release is never trusted as complete");
    assert_eq!(p.version, "1.0.1");
    assert_eq!(p.digest, None);
    assert!(p.asset_url.unwrap().ends_with("/o/r/releases/download/v1.0.1/A.zip"));
    assert_eq!(release_from_tag("o/r", "v1", Some("*-setup.exe")).asset_url, None);
}

#[cfg(windows)]
#[test]
fn installer_folder_argument() {
    // Spaces and Cyrillic stay as they are: NSIS wants no quotes, and `/D=` is last.
    assert_eq!(
        nsis_install_dir_arg(Path::new(r"D:\_СОФТ\Моя папка\NIMVORO\NIMVORO.exe")).as_deref(),
        Some(r"/D=D:\_СОФТ\Моя папка\NIMVORO")
    );
    assert_eq!(nsis_install_dir_arg(Path::new(r"\\?\C:\Apps\NIMVORO\NIMVORO.exe")).as_deref(), Some(r"/D=C:\Apps\NIMVORO"));
    assert_eq!(nsis_install_dir_arg(Path::new(r#"C:\a\"b\NIMVORO.exe"#)), None);
    assert_eq!(nsis_install_dir_arg(Path::new("NIMVORO.exe")), None);
}

#[derive(Default)]
struct Mirror {
    /// tool repo -> tag served by the `releases/latest` redirect (empty: "no releases")
    tags: HashMap<String, String>,
    /// when set, the API answers 403 with this reset header
    api_limited: Option<u64>,
    counts: HashMap<String, u32>,
}

fn serve(state: Arc<Mutex<Mirror>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let b2 = base.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut conn) = conn else { continue };
            let mut buf = [0u8; 4096];
            let n = conn.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            let mut st = state.lock().unwrap();
            let kind = if path.starts_with("/repos/") { "api" } else if path.ends_with("/releases/latest") { "redirect" } else { "raw" };
            *st.counts.entry(kind.into()).or_default() += 1;
            let resp = match kind {
                "raw" if path.ends_with("catalog.json") => ok_json(r#"[{"id":"a","repo":"o/a"},{"id":"b","repo":"o/b"}]"#),
                "raw" => ok_json(r#"{"name":"T","asset":"T.zip","exe":"t.exe","platforms":["windows","linux"],"linux":{"asset":"T.zip","exe":"t"}}"#),
                "redirect" => {
                    let repo = path.trim_end_matches("/releases/latest").trim_start_matches('/').to_string();
                    match st.tags.get(&repo).filter(|t| !t.is_empty()) {
                        Some(t) => format!("HTTP/1.1 302 Found\r\nLocation: {b2}/{repo}/releases/tag/{t}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                        None => format!("HTTP/1.1 302 Found\r\nLocation: {b2}/{repo}/releases\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    }
                }
                _ => {
                    let repo = path.trim_start_matches("/repos/").trim_end_matches("/releases/latest").to_string();
                    if let Some(reset) = st.api_limited {
                        format!("HTTP/1.1 403 Forbidden\r\nx-ratelimit-reset: {reset}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    } else {
                        let tag = st.tags.get(&repo).cloned().unwrap_or_default();
                        if repo == "GrigoryyKach/snapper" {
                            let name = "Snapper-macos-arm64.tar.gz";
                            ok_json(&serde_json::json!({"tag_name": tag, "assets": [{
                                "name": name, "browser_download_url": format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
                                "digest": format!("sha256:{}", "a".repeat(64))
                            }]}).to_string())
                        } else {
                        ok_json(&format!(
                            r#"{{"tag_name":"{tag}","published_at":"2026-01-01T00:00:00Z","html_url":"https://github.com/{repo}","assets":[{{"name":"T.zip","browser_download_url":"https://example.invalid/{tag}/T.zip","size":10,"digest":"sha256:{tag}"}}]}}"#
                        ))
                        }
                    }
                }
            };
            let _ = conn.write_all(resp.as_bytes());
        }
    });
    base
}

fn ok_json(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn catalog_checks_use_no_api_when_nothing_is_new() {
    let state = Arc::new(Mutex::new(Mirror::default()));
    {
        let mut s = state.lock().unwrap();
        s.tags.insert("o/a".into(), "v1.0.0".into());
        s.tags.insert("o/b".into(), "v2.0.0".into());
    }
    let base = serve(state.clone());
    let data = std::env::temp_dir().join(format!("nimvoro-catalog-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    std::env::set_var("NIMVORO_DATA_DIR", &data);
    std::env::set_var("NIMVORO_TEST_BASE_URL", &base);
    let api = |s: &Arc<Mutex<Mirror>>| *s.lock().unwrap().counts.get("api").unwrap_or(&0);
    let redirects = |s: &Arc<Mutex<Mirror>>| *s.lock().unwrap().counts.get("redirect").unwrap_or(&0);

    // First start: nothing cached, so each tool costs one API call.
    let tools = catalog::load(true).await;
    assert_eq!(tools.len(), 2);
    assert_eq!(api(&state), 2, "empty cache: one API call per tool");
    assert!(tools.iter().all(|t| t.error.is_none() && t.release.as_ref().is_some_and(|r| !r.partial && r.digest.is_some())));

    // Every later start or manual check with no new versions: 0 API calls, 2 redirect reads.
    for round in 1..=3u32 {
        let tools = catalog::load(true).await;
        assert_eq!(api(&state), 2, "round {round}: still 2 API calls in total");
        assert_eq!(redirects(&state), 2 + 2 * round);
        assert_eq!(tools[0].release.as_ref().unwrap().version, "1.0.0");
    }
    // Start with the cache only (no refresh) touches nothing.
    let before = state.lock().unwrap().counts.clone();
    let _ = catalog::load(false).await;
    assert_eq!(state.lock().unwrap().counts, before);

    // A new tag with the API limited: shown as available, the old data is not glued to it, no error.
    {
        let mut s = state.lock().unwrap();
        s.tags.insert("o/a".into(), "v1.1.0".into());
        s.api_limited = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 600);
    }
    let tools = catalog::load(true).await;
    let a = tools.iter().find(|t| t.id == "a").unwrap();
    let rel = a.release.as_ref().unwrap();
    assert_eq!((rel.version.as_str(), rel.partial, rel.digest.as_deref(), a.error.as_deref()), ("1.1.0", true, None, None));
    assert_eq!(rel.asset_url.as_deref(), Some(format!("{base}/o/a/releases/download/v1.1.0/T.zip").as_str()));
    let b = tools.iter().find(|t| t.id == "b").unwrap();
    assert_eq!(b.release.as_ref().unwrap().version, "2.0.0", "the other tool still comes from the cache");
    // Installing needs the digest: with the limit still on, the error names the wait and nothing is installed.
    let err = catalog::full_release(a).await.unwrap_err();
    assert!(err.starts_with("E_RATE_LIMIT_IN:") && (9..=11).contains(&err["E_RATE_LIMIT_IN:".len()..].parse::<u32>().unwrap()), "{err}");

    // The limit is over: the full release arrives with its digest.
    state.lock().unwrap().api_limited = None;
    let full = catalog::full_release(a).await.unwrap();
    assert!(!full.partial && full.digest.as_deref() == Some("sha256:v1.1.0"));
    catalog::remember_release("a", &full);
    let n = api(&state);
    let tools = catalog::load(true).await;
    assert_eq!(api(&state), n, "the remembered full release is used: no API call");
    assert_eq!(tools[0].release.as_ref().unwrap().digest.as_deref(), Some("sha256:v1.1.0"));

    // A repository without releases.
    state.lock().unwrap().tags.insert("o/b".into(), String::new());
    let tools = catalog::load(true).await;
    assert_eq!(tools.iter().find(|t| t.id == "b").unwrap().error.as_deref(), Some("E_NO_RELEASES"));

    // The launcher's own check: the tag alone, never the API.
    state.lock().unwrap().tags.insert(catalog::LAUNCHER_REPO.into(), "v9.0.0".into());
    let n = api(&state);
    assert_eq!(catalog::latest_tag(catalog::LAUNCHER_REPO).await, Ok(Some("v9.0.0".into())));
    assert_eq!(api(&state), n);
    let _ = std::fs::remove_dir_all(&data);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn mac_updates_only_use_matching_assets_and_reuse_cache() {
    let state = Arc::new(Mutex::new(Mirror::default()));
    let data = std::env::temp_dir().join(format!("nimvoro-mac-api-{}", std::process::id()));
    std::env::set_var("NIMVORO_DATA_DIR", &data);
    std::env::set_var(catalog::TEST_BASE_ENV, serve(state.clone()));
    let repo = "GrigoryyKach/snapper";
    let bundled = catalog::load(false).await;
    assert_eq!(bundled.len(), 4);
    assert!(state.lock().unwrap().counts.is_empty());
    {
        let mut s = state.lock().unwrap();
        s.tags.insert(repo.into(), "v9.0.0".into());
        s.tags.insert("GrigoryyKach/planora".into(), "v9.0.0".into());
        s.tags.insert("GrigoryyKach/remindo".into(), "v1.0.3".into());
    }
    for refresh in [true, false, true] {
        let tools = catalog::load(refresh).await;
        for t in tools {
            let r = t.release.unwrap();
            if t.id == "snapper" {
                assert_eq!(r.version, "9.0.0");
                assert!(r.asset_url.unwrap().starts_with("https://github.com/"));
            } else {
                assert_eq!(r.asset_url.unwrap(), format!("bundled:{}", t.id));
            }
        }
    }
    let mut s = state.lock().unwrap();
    assert_eq!(s.counts["redirect"], 8);
    assert_eq!(s.counts["api"], 3);
    s.tags.clear();
    drop(s);
    assert!(catalog::load(true).await.iter().all(|t| t.release.as_ref().unwrap().asset_url.as_ref().unwrap().starts_with("bundled:")));
    let _ = std::fs::remove_dir_all(data);
}

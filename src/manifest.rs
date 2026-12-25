use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub const DEFAULT_REGISTRY_URL: &str =
    "https://github.com/itsVentie/Kiosqq/releases/download/registry-latest/registry.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub version: String,
    pub description: String,
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    pub executable: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registry {
    pub categories: Vec<String>,
    pub apps: Vec<AppEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub version: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstalledState {
    pub apps: HashMap<String, InstalledApp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortMode {
    Relevant,
    ReleasesFirst,
    NameAsc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryFilter {
    #[serde(default)]
    pub pinned: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default = "default_true")]
    pub hide_forks: bool,
    #[serde(default = "default_true")]
    pub hide_archived: bool,
    #[serde(default = "default_true")]
    pub hide_empty_without_releases: bool,
}

fn default_true() -> bool {
    true
}

impl Default for RegistryFilter {
    fn default() -> Self {
        Self {
            pinned: vec![
                "latch".into(),
                "marrow".into(),
                "chessview".into(),
                "akiraedc".into(),
                "buzinauto".into(),
                "micore".into(),
                "invalru".into(),
            ],
            hidden: Vec::new(),
            hide_forks: true,
            hide_archived: true,
            hide_empty_without_releases: true,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    name: String,
    description: Option<String>,
    fork: bool,
    archived: bool,
    topics: Option<Vec<String>>,
    owner: GhOwner,
}

#[derive(Debug, Deserialize)]
struct GhOwner {
    login: String,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    draft: Option<bool>,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

pub fn apps_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("VentieDEV")
            .join("Kiosqq")
            .join("data")
            .join("apps")
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".local")
            .join("share")
            .join("Kiosqq")
            .join("apps")
    }
}

fn state_path() -> PathBuf {
    apps_dir()
        .parent()
        .map(|p| p.join("installed.json"))
        .unwrap_or_else(|| PathBuf::from("installed.json"))
}

fn cache_path() -> PathBuf {
    apps_dir()
        .parent()
        .map(|p| p.join("registry_cache.json"))
        .unwrap_or_else(|| PathBuf::from("registry_cache.json"))
}

fn filter_path() -> PathBuf {
    apps_dir()
        .parent()
        .map(|p| p.join("kiosqq_filter.json"))
        .unwrap_or_else(|| PathBuf::from("kiosqq_filter.json"))
}

impl InstalledState {
    pub fn load() -> Self {
        std::fs::read_to_string(state_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = state_path();
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, serde_json::to_string_pretty(self)?)
    }
}

impl RegistryFilter {
    pub fn load_or_default() -> Self {
        let p = filter_path();
        if !p.exists() {
            let def = Self::default();
            def.save();
            return def;
        }
        std::fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = filter_path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        let id_l = id.to_lowercase();
        self.hidden.iter().any(|h| h.to_lowercase() == id_l)
    }

    pub fn toggle_hidden(&mut self, id: &str) {
        let id_l = id.to_lowercase();
        if let Some(pos) = self.hidden.iter().position(|h| h.to_lowercase() == id_l) {
            self.hidden.remove(pos);
        } else {
            self.hidden.push(id_l);
        }
        self.save();
    }
}

impl Registry {
    pub fn builtin() -> Self {
        serde_json::from_str(include_str!("builtin.json")).unwrap_or_else(|_| Self {
            categories: vec![
                "Widgets".into(),
                "templates".into(),
                "Apps".into(),
                "Tools".into(),
            ],
            apps: vec![
                AppEntry {
                    id: "latch".into(),
                    name: "Latch".into(),
                    category: "Tools".into(),
                    version: "1.0.0".into(),
                    description: "Hybrid post-quantum proxy".into(),
                    url: String::new(),
                    sha256: String::new(),
                    executable: "latch.exe".into(),
                    icon: None,
                },
                AppEntry {
                    id: "marrow".into(),
                    name: "Marrow".into(),
                    category: "Apps".into(),
                    version: "0.4.2".into(),
                    description: "Zero-trust Messenger".into(),
                    url: String::new(),
                    sha256: String::new(),
                    executable: "marrow.exe".into(),
                    icon: None,
                },
            ],
        })
    }

    pub fn load_cached() -> Option<Self> {
        std::fs::read_to_string(cache_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn load_best_local() -> Self {
        Self::load_cached().unwrap_or_else(Self::builtin)
    }

    pub fn save_cache(&self) {
        let p = cache_path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }

    pub fn filtered_sorted(
        &self,
        filter: &RegistryFilter,
        sort: SortMode,
        show_hidden: bool,
    ) -> Vec<AppEntry> {
        let mut items: Vec<(usize, AppEntry)> = self
            .apps
            .iter()
            .filter(|a| {
                let hidden = filter.is_hidden(&a.id);
                if hidden && !show_hidden {
                    return false;
                }
                let has_release = !a.url.trim().is_empty()
                    && a.version != "0.0.0"
                    && !a.version.trim().is_empty();
                if filter.hide_empty_without_releases && !has_release {
                    return false;
                }
                true
            })
            .cloned()
            .enumerate()
            .collect();

        let pin_rank = |id: &str| -> usize {
            let id_l = id.to_lowercase();
            filter
                .pinned
                .iter()
                .position(|p| p.to_lowercase() == id_l)
                .unwrap_or(usize::MAX)
        };

        items.sort_by(|(idx_a, a), (idx_b, b)| {
            let pa = pin_rank(&a.id);
            let pb = pin_rank(&b.id);
            match sort {
                SortMode::Relevant => {
                    let ha = !a.url.trim().is_empty();
                    let hb = !b.url.trim().is_empty();
                    pb.cmp(&pa)
                        .reverse()
                        .then_with(|| hb.cmp(&ha))
                        .then_with(|| idx_a.cmp(idx_b))
                }
                SortMode::ReleasesFirst => {
                    let ha = !a.url.trim().is_empty();
                    let hb = !b.url.trim().is_empty();
                    hb.cmp(&ha)
                        .then_with(|| pb.cmp(&pa).reverse())
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                }
                SortMode::NameAsc => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            }
        });

        items.into_iter().map(|(_, a)| a).collect()
    }

    pub async fn fetch_manifest_url(url: &str) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent("Kiosqq-Updater")
            .build()
            .map_err(|e| e.to_string())?;

        let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
        let status = resp.status();
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let body = String::from_utf8_lossy(&bytes);
            return Err(format!("Manifest HTTP {status}: {body}"));
        }

        let mut reg: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if reg.categories.is_empty() {
            reg.categories = vec![
                "Widgets".into(),
                "templates".into(),
                "Apps".into(),
                "Tools".into(),
            ];
        }
        Ok(reg)
    }

    pub async fn fetch_registry_with_fallback(
        manifest_url: &str,
        owner: &str,
        filter: &RegistryFilter,
    ) -> Result<Self, String> {
        match Self::fetch_manifest_url(manifest_url).await {
            Ok(reg) if !reg.apps.is_empty() => Ok(reg),
            Ok(_) => Self::fetch_github_owner(owner, filter).await,
            Err(manifest_err) => match Self::fetch_github_owner(owner, filter).await {
                Ok(reg) => Ok(reg),
                Err(gh_err) => Err(format!("{manifest_err} | {gh_err}")),
            },
        }
    }

    pub async fn fetch_github_owner(owner: &str, filter: &RegistryFilter) -> Result<Self, String> {
        let mut req_builder = reqwest::Client::builder().user_agent("Kiosqq-Updater");
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                let mut headers = reqwest::header::HeaderMap::new();
                let auth = format!("Bearer {trimmed}");
                if let Ok(val) = reqwest::header::HeaderValue::from_str(&auth) {
                    headers.insert(reqwest::header::AUTHORIZATION, val);
                }
                req_builder = req_builder.default_headers(headers);
            }
        }
        let client = req_builder.build().map_err(|e| e.to_string())?;

        let repos_url = format!(
            "https://api.github.com/users/{}/repos?per_page=100&sort=updated",
            owner
        );
        let resp = client
            .get(&repos_url)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let repos_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let body = String::from_utf8_lossy(&repos_bytes);
            return Err(format!("GitHub API {status}: {body}"));
        }
        let repos: Vec<GhRepo> =
            serde_json::from_slice(&repos_bytes).map_err(|e| e.to_string())?;

        let mut apps = Vec::new();
        for repo in repos {
            if (filter.hide_forks && repo.fork) || (filter.hide_archived && repo.archived) {
                continue;
            }
            if repo.name.eq_ignore_ascii_case("kiosqq") {
                continue;
            }

            let category = infer_category(&repo.name, repo.topics.as_deref());
            let desc = repo
                .description
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("GitHub repository {}", repo.name));

            let release = fetch_best_release(&client, &repo.owner.login, &repo.name).await;

            let Some(rel) = release else {
                if filter.hide_empty_without_releases {
                    continue;
                }
                apps.push(AppEntry {
                    id: repo.name.to_lowercase(),
                    name: repo.name.clone(),
                    category,
                    version: "0.0.0".into(),
                    description: desc,
                    url: String::new(),
                    sha256: String::new(),
                    executable: format!("{}.exe", repo.name.to_lowercase()),
                    icon: repo.owner.avatar_url,
                });
                continue;
            };

            let ver = rel.tag_name.trim_start_matches('v').to_string();
            let asset = pick_asset(&rel.assets);
            if filter.hide_empty_without_releases && asset.is_none() {
                continue;
            }

            let (url, sha256, executable) = match asset {
                Some(a) => {
                    let digest = a
                        .digest
                        .as_deref()
                        .and_then(|d| d.strip_prefix("sha256:"))
                        .unwrap_or("")
                        .to_string();
                    (a.browser_download_url.clone(), digest, a.name.clone())
                }
                None => (
                    String::new(),
                    String::new(),
                    format!("{}.exe", repo.name.to_lowercase()),
                ),
            };

            apps.push(AppEntry {
                id: repo.name.to_lowercase(),
                name: repo.name,
                category,
                version: ver,
                description: desc,
                url,
                sha256,
                executable,
                icon: repo.owner.avatar_url,
            });
        }

        let categories = vec![
            "Widgets".into(),
            "templates".into(),
            "Apps".into(),
            "Tools".into(),
        ];

        Ok(Self { categories, apps })
    }
}

async fn fetch_best_release(
    client: &reqwest::Client,
    owner: &str,
    repo: &str,
) -> Option<GhRelease> {
    let latest_url = format!(
        "https://api.github.com/repos/{}/{}/releases/latest",
        owner, repo
    );
    if let Ok(resp) = client.get(&latest_url).send().await {
        if resp.status().is_success() {
            if let Ok(bytes) = resp.bytes().await {
                if let Ok(rel) = serde_json::from_slice::<GhRelease>(&bytes) {
                    if !rel.draft.unwrap_or(false) {
                        return Some(rel);
                    }
                }
            }
        }
    }

    let list_url = format!(
        "https://api.github.com/repos/{}/{}/releases?per_page=10",
        owner, repo
    );
    let resp = client.get(&list_url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let list: Vec<GhRelease> = serde_json::from_slice(&bytes).ok()?;
    list.into_iter().find(|r| !r.draft.unwrap_or(false))
}

fn infer_category(name: &str, topics: Option<&[String]>) -> String {
    let n = name.to_lowercase();
    if let Some(t) = topics {
        if t.iter().any(|x| x.contains("widget")) {
            return "Widgets".into();
        }
        if t.iter().any(|x| x.contains("template")) {
            return "templates".into();
        }
        if t.iter().any(|x| x.contains("proxy") || x.contains("cli") || x.contains("tool")) {
            return "Tools".into();
        }
    }
    if n.contains("widget") {
        "Widgets".into()
    } else if n.contains("template") {
        "templates".into()
    } else if n.contains("latch") || n.contains("proxy") || n.contains("cli") {
        "Tools".into()
    } else {
        "Apps".into()
    }
}

fn pick_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_lowercase();
                n.ends_with(".exe")
                    && (n.contains("x86_64") || n.contains("win64") || !n.contains("arm"))
            })
            .or_else(|| assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe")))
            .or_else(|| assets.iter().find(|a| a.name.to_lowercase().ends_with(".zip")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        assets
            .iter()
            .find(|a| {
                let n = a.name.to_lowercase();
                n.ends_with(".tar.gz") || n.ends_with(".appimage") || n.ends_with(".zip")
            })
            .or_else(|| assets.first())
    }
}
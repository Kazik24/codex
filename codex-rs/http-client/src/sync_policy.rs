//! Device-owned synchronization controls. Authentication and inference remain live.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{OnceLock, RwLock};

pub const DEFAULT_SYNC_SNAPSHOT: &str = "resources/frozen/2026-12-17";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncCategory {
    CuratedPlugins,
    InstalledPluginBundles,
    InstalledPluginMetadata,
    MarketplaceUpdates,
    PluginDirectory,
    PluginRecommendations,
    ExecutorPlugins,
    CloudSkills,
    CloudPlugins,
    ModelCatalog,
    FeatureEvaluations,
    Telemetry,
    ManagedConfiguration,
    AppsToolCatalog,
    McpToolCatalog,
    ConnectorDirectory,
    ConnectorMetadata,
    AccountPreferences,
    WorkspaceRouting,
    ReleaseChecks,
    SoftwareUpdates,
    Announcements,
    PetAssets,
}

impl SyncCategory {
    pub const ALL: &[Self] = &[
        Self::CuratedPlugins,
        Self::InstalledPluginBundles,
        Self::InstalledPluginMetadata,
        Self::MarketplaceUpdates,
        Self::PluginDirectory,
        Self::PluginRecommendations,
        Self::ExecutorPlugins,
        Self::CloudSkills,
        Self::CloudPlugins,
        Self::ModelCatalog,
        Self::FeatureEvaluations,
        Self::Telemetry,
        Self::ManagedConfiguration,
        Self::AppsToolCatalog,
        Self::McpToolCatalog,
        Self::ConnectorDirectory,
        Self::ConnectorMetadata,
        Self::AccountPreferences,
        Self::WorkspaceRouting,
        Self::ReleaseChecks,
        Self::SoftwareUpdates,
        Self::Announcements,
        Self::PetAssets,
    ];
}

/// These controls are device/process scoped, never supplied by a remote config layer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SyncConfig {
    pub enabled: bool,
    pub force_disable: bool,
    pub snapshot: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curated_plugins: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_plugin_bundles: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_plugin_metadata: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marketplace_updates: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_directory: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_recommendations: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executor_plugins: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_skills: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_plugins: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Defaults to true independently of `enabled`; explicit settings and `force_disable` still apply.
    pub model_catalog: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature_evaluations: Option<bool>,
    /// Allow analytics, feedback uploads and all OTEL exporters, including custom collectors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telemetry: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub managed_configuration: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps_tool_catalog: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_tool_catalog: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector_directory: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector_metadata: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_preferences: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Defaults to true independently of `enabled`; explicit settings and `force_disable` still apply.
    pub workspace_routing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_checks: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub software_updates: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub announcements: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pet_assets: Option<bool>,
}
impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            force_disable: false,
            snapshot: PathBuf::from(DEFAULT_SYNC_SNAPSHOT),
            curated_plugins: None,
            installed_plugin_bundles: None,
            installed_plugin_metadata: None,
            marketplace_updates: None,
            plugin_directory: None,
            plugin_recommendations: None,
            executor_plugins: None,
            cloud_skills: None,
            cloud_plugins: None,
            model_catalog: None,
            feature_evaluations: None,
            telemetry: None,
            managed_configuration: None,
            apps_tool_catalog: None,
            mcp_tool_catalog: None,
            connector_directory: None,
            connector_metadata: None,
            account_preferences: None,
            workspace_routing: None,
            release_checks: None,
            software_updates: None,
            announcements: None,
            pet_assets: None,
        }
    }
}

static DEVICE_POLICY: OnceLock<RwLock<Option<SyncConfig>>> = OnceLock::new();

impl SyncConfig {
    pub fn allows(&self, category: SyncCategory) -> bool {
        !self.force_disable
            && (match category {
                SyncCategory::CuratedPlugins => self.curated_plugins,
                SyncCategory::InstalledPluginBundles => self.installed_plugin_bundles,
                SyncCategory::InstalledPluginMetadata => self.installed_plugin_metadata,
                SyncCategory::MarketplaceUpdates => self.marketplace_updates,
                SyncCategory::PluginDirectory => self.plugin_directory,
                SyncCategory::PluginRecommendations => self.plugin_recommendations,
                SyncCategory::ExecutorPlugins => self.executor_plugins,
                SyncCategory::CloudSkills => self.cloud_skills,
                SyncCategory::CloudPlugins => self.cloud_plugins,
                SyncCategory::ModelCatalog => Some(self.model_catalog.unwrap_or(true)),
                SyncCategory::FeatureEvaluations => self.feature_evaluations,
                SyncCategory::Telemetry => self.telemetry,
                SyncCategory::ManagedConfiguration => self.managed_configuration,
                SyncCategory::AppsToolCatalog => self.apps_tool_catalog,
                SyncCategory::McpToolCatalog => self.mcp_tool_catalog,
                SyncCategory::ConnectorDirectory => self.connector_directory,
                SyncCategory::ConnectorMetadata => self.connector_metadata,
                SyncCategory::AccountPreferences => self.account_preferences,
                SyncCategory::WorkspaceRouting => Some(self.workspace_routing.unwrap_or(true)),
                SyncCategory::ReleaseChecks => self.release_checks,
                SyncCategory::SoftwareUpdates => self.software_updates,
                SyncCategory::Announcements => self.announcements,
                SyncCategory::PetAssets => self.pet_assets,
            })
            .unwrap_or(self.enabled)
    }

    pub fn load(home: &Path) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct DeviceConfig {
            sync: Option<SyncConfig>,
        }
        let text = match std::fs::read_to_string(home.join("config.toml")) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let document: DeviceConfig = toml::from_str(&text)
            .map_err(|_| io::Error::other("invalid device synchronization configuration"))?;
        let mut policy = document.sync.unwrap_or_default();
        policy.resolve_paths(home);
        Ok(policy)
    }

    pub fn resolve_paths(&mut self, home: &Path) {
        if self.snapshot.is_relative() && self.snapshot != Path::new(DEFAULT_SYNC_SNAPSHOT) {
            self.snapshot = home.join(&self.snapshot);
        }
    }

    /// Process policy can only become more restrictive. A bootstrap/default reload
    /// must never undo a device or CLI opt-out. Re-enabling requires a restart.
    pub fn restrict_to(&self, next: &Self) -> io::Result<Self> {
        let frozen = SyncCategory::ALL
            .iter()
            .any(|category| !self.allows(*category));
        let next_frozen = SyncCategory::ALL
            .iter()
            .any(|category| !next.allows(*category));
        let current_root = self.snapshot_root();
        let next_root = next.snapshot_root();
        let current_root = current_root.canonicalize().unwrap_or(current_root);
        let next_root = next_root.canonicalize().unwrap_or(next_root);
        if frozen && next_frozen && current_root != next_root {
            return Err(io::Error::other(
                "cannot switch frozen snapshots within a process; restart Codex",
            ));
        }
        Ok(Self {
            enabled: self.enabled && next.enabled,
            force_disable: self.force_disable || next.force_disable,
            snapshot: if frozen {
                self.snapshot.clone()
            } else {
                next.snapshot.clone()
            },
            curated_plugins: Some(
                self.allows(SyncCategory::CuratedPlugins)
                    && next.allows(SyncCategory::CuratedPlugins),
            ),
            installed_plugin_bundles: Some(
                self.allows(SyncCategory::InstalledPluginBundles)
                    && next.allows(SyncCategory::InstalledPluginBundles),
            ),
            installed_plugin_metadata: Some(
                self.allows(SyncCategory::InstalledPluginMetadata)
                    && next.allows(SyncCategory::InstalledPluginMetadata),
            ),
            marketplace_updates: Some(
                self.allows(SyncCategory::MarketplaceUpdates)
                    && next.allows(SyncCategory::MarketplaceUpdates),
            ),
            plugin_directory: Some(
                self.allows(SyncCategory::PluginDirectory)
                    && next.allows(SyncCategory::PluginDirectory),
            ),
            plugin_recommendations: Some(
                self.allows(SyncCategory::PluginRecommendations)
                    && next.allows(SyncCategory::PluginRecommendations),
            ),
            executor_plugins: Some(
                self.allows(SyncCategory::ExecutorPlugins)
                    && next.allows(SyncCategory::ExecutorPlugins),
            ),
            cloud_skills: Some(
                self.allows(SyncCategory::CloudSkills) && next.allows(SyncCategory::CloudSkills),
            ),
            cloud_plugins: Some(
                self.allows(SyncCategory::CloudPlugins) && next.allows(SyncCategory::CloudPlugins),
            ),
            model_catalog: Some(
                self.allows(SyncCategory::ModelCatalog) && next.allows(SyncCategory::ModelCatalog),
            ),
            feature_evaluations: Some(
                self.allows(SyncCategory::FeatureEvaluations)
                    && next.allows(SyncCategory::FeatureEvaluations),
            ),
            telemetry: Some(
                self.allows(SyncCategory::Telemetry) && next.allows(SyncCategory::Telemetry),
            ),
            managed_configuration: Some(
                self.allows(SyncCategory::ManagedConfiguration)
                    && next.allows(SyncCategory::ManagedConfiguration),
            ),
            apps_tool_catalog: Some(
                self.allows(SyncCategory::AppsToolCatalog)
                    && next.allows(SyncCategory::AppsToolCatalog),
            ),
            mcp_tool_catalog: Some(
                self.allows(SyncCategory::McpToolCatalog)
                    && next.allows(SyncCategory::McpToolCatalog),
            ),
            connector_directory: Some(
                self.allows(SyncCategory::ConnectorDirectory)
                    && next.allows(SyncCategory::ConnectorDirectory),
            ),
            connector_metadata: Some(
                self.allows(SyncCategory::ConnectorMetadata)
                    && next.allows(SyncCategory::ConnectorMetadata),
            ),
            account_preferences: Some(
                self.allows(SyncCategory::AccountPreferences)
                    && next.allows(SyncCategory::AccountPreferences),
            ),
            workspace_routing: Some(
                self.allows(SyncCategory::WorkspaceRouting)
                    && next.allows(SyncCategory::WorkspaceRouting),
            ),
            release_checks: Some(
                self.allows(SyncCategory::ReleaseChecks)
                    && next.allows(SyncCategory::ReleaseChecks),
            ),
            software_updates: Some(
                self.allows(SyncCategory::SoftwareUpdates)
                    && next.allows(SyncCategory::SoftwareUpdates),
            ),
            announcements: Some(
                self.allows(SyncCategory::Announcements)
                    && next.allows(SyncCategory::Announcements),
            ),
            pet_assets: Some(
                self.allows(SyncCategory::PetAssets) && next.allows(SyncCategory::PetAssets),
            ),
        })
    }

    /// Relative built-in selection is resolved independently of the working directory.
    /// A packaged installation can place resources alongside its executable.
    pub fn snapshot_root(&self) -> PathBuf {
        if self.snapshot.is_absolute() {
            return self.snapshot.clone();
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(parent) = exe.parent()
        {
            for base in [parent.to_path_buf(), parent.join("..")] {
                let root = base.join(&self.snapshot);
                if root.join("manifest.json").is_file() {
                    return root;
                }
                if let Ok(relative) = self.snapshot.strip_prefix("resources") {
                    let root = base.join("codex-resources").join(relative);
                    if root.join("manifest.json").is_file() {
                        return root;
                    }
                }
            }
        }
        // Bazel stages the sibling snapshot as an external repository in runfiles.
        if let Ok(relative) = self.snapshot.strip_prefix("resources") {
            for variable in ["RUNFILES_DIR", "TEST_SRCDIR"] {
                if let Some(runfiles) = std::env::var_os(variable)
                    && let Ok(entries) = std::fs::read_dir(runfiles)
                {
                    for entry in entries.flatten() {
                        if entry
                            .file_name()
                            .to_string_lossy()
                            .ends_with("frozen_resources")
                        {
                            let root = entry.path().join(relative);
                            if root.join("manifest.json").is_file() {
                                return root;
                            }
                        }
                    }
                }
            }
        }
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join(&self.snapshot)
    }

    /// Never trusts mutable caches as historical fallback. Symlinks and unlisted files fail closed.
    pub fn frozen_path(&self, relative: &str) -> io::Result<PathBuf> {
        let relative = Path::new(relative);
        if relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::other("invalid frozen snapshot path"));
        }
        let root = self.snapshot_root();
        let manifest_path = root.join("manifest.json");
        if std::fs::symlink_metadata(&root)?.file_type().is_symlink()
            || !std::fs::symlink_metadata(&manifest_path)?
                .file_type()
                .is_file()
        {
            return Err(io::Error::other("invalid frozen snapshot root or manifest"));
        }
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(manifest_path)?).map_err(io::Error::other)?;
        if manifest
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        {
            return Err(io::Error::other(
                "unsupported frozen snapshot manifest version",
            ));
        }
        let files = manifest
            .get("files")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| io::Error::other("invalid frozen snapshot manifest"))?;
        let target = root.join(relative);
        let prefix = format!("{}/", relative.to_string_lossy());
        let mut found = false;
        for (name, expected) in files {
            if name != &relative.to_string_lossy() && !name.starts_with(&prefix) {
                continue;
            }
            let path = Path::new(name);
            if path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            {
                return Err(io::Error::other("invalid manifest path"));
            }
            let mut cursor = root.clone();
            for part in path.components() {
                cursor.push(part);
                if std::fs::symlink_metadata(&cursor)?.file_type().is_symlink() {
                    return Err(io::Error::other("symlink in frozen snapshot"));
                }
            }
            if !std::fs::symlink_metadata(&cursor)?.file_type().is_file() {
                return Err(io::Error::other("non-regular file in frozen snapshot"));
            }
            let digest = format!("{:x}", Sha256::digest(std::fs::read(&cursor)?));
            if expected.as_str() != Some(&digest) {
                return Err(io::Error::other(format!(
                    "frozen snapshot integrity mismatch: {name}"
                )));
            }
            found = true;
        }
        if target.is_dir() {
            let mut pending = vec![target.clone()];
            while let Some(directory) = pending.pop() {
                for entry in std::fs::read_dir(directory)? {
                    let entry = entry?;
                    let kind = entry.file_type()?;
                    if kind.is_symlink() {
                        return Err(io::Error::other("symlink in frozen snapshot"));
                    }
                    if kind.is_dir() {
                        pending.push(entry.path());
                    } else if kind.is_file() {
                        let path = entry.path();
                        let key = path
                            .strip_prefix(&root)
                            .map_err(io::Error::other)?
                            .to_string_lossy()
                            .replace('\\', "/");
                        if !files.contains_key(&key) {
                            return Err(io::Error::other("unlisted file in frozen snapshot"));
                        }
                    } else {
                        return Err(io::Error::other("non-regular file in frozen snapshot"));
                    }
                }
            }
        }
        if !found {
            return Err(io::Error::other(format!(
                "frozen snapshot data unavailable: {}",
                relative.display()
            )));
        }
        Ok(target)
    }

    pub fn frozen_bytes(&self, relative: &str) -> io::Result<Vec<u8>> {
        std::fs::read(self.frozen_path(relative)?)
    }
}

pub fn set_device_sync_config(config: SyncConfig) -> io::Result<()> {
    let mut current = DEVICE_POLICY
        .get_or_init(|| RwLock::new(None))
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *current = Some(match current.as_ref() {
        Some(previous) => previous.restrict_to(&config)?,
        None => config,
    });
    Ok(())
}

pub fn sync_config() -> SyncConfig {
    if let Some(config) = DEVICE_POLICY
        .get_or_init(|| RwLock::new(None))
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return config;
    }
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|p| PathBuf::from(p).join(".codex"))
        });
    match home.map(|home| SyncConfig::load(&home)).transpose() {
        Ok(config) => config.unwrap_or_default(),
        Err(_) => {
            tracing::error!("invalid sync configuration; content synchronization disabled");
            SyncConfig {
                enabled: false,
                force_disable: true,
                ..SyncConfig::default()
            }
        }
    }
}

pub fn sync_allowed(category: SyncCategory) -> bool {
    sync_config().allows(category)
}

/// Last-line defense for HTTP paths, including explicit refreshes and non-startup callers.
/// Authentication, inference, usage, and ordinary tool execution are deliberately separate.
pub fn sync_category_for_request(url: &url::Url, body: Option<&[u8]>) -> Option<SyncCategory> {
    use SyncCategory::*;
    let host = url.host_str().unwrap_or_default();
    let normalized_path = normalized_sync_path(url.path());
    let path = normalized_path.as_str();
    if (host == "ab.chatgpt.com" && path.starts_with("/otlp/"))
        || path.ends_with("/codex/analytics-events/events")
        || path.ends_with("/wham/analytics-events/events")
        || (path.contains("/api/") && path.ends_with("/envelope"))
        || [
            "/v1/logs",
            "/v1/traces",
            "/v1/metrics",
            "/opentelemetry.proto.collector.logs.v1.LogsService/Export",
            "/opentelemetry.proto.collector.trace.v1.TraceService/Export",
            "/opentelemetry.proto.collector.metrics.v1.MetricsService/Export",
        ]
        .iter()
        .any(|suffix| path.ends_with(suffix))
    {
        return Some(Telemetry);
    }
    if host == "ab.chatgpt.com" {
        return Some(FeatureEvaluations);
    }
    if path.ends_with("/models") {
        return Some(ModelCatalog);
    }
    if path.contains("/config/bundle") || path.ends_with("/config_bundle") {
        return Some(ManagedConfiguration);
    }
    if path.contains("/statsig") {
        return Some(FeatureEvaluations);
    }
    if path.ends_with("/plugins/export/curated") {
        return Some(CuratedPlugins);
    }
    if path.contains("/plugins/")
        && ["/enable", "/disable", "/install", "/uninstall"]
            .iter()
            .any(|suffix| path.ends_with(suffix))
    {
        return Some(InstalledPluginMetadata);
    }
    if path.contains("/ps/plugins/installed") {
        return Some(InstalledPluginMetadata);
    }
    if path.contains("/plugins/") && (path.contains("download") || path.contains("bundle")) {
        return Some(InstalledPluginBundles);
    }
    if path.contains("/plugins/recommended")
        || path.contains("/plugins/featured")
        || path.contains("/plugins/suggested/")
    {
        return Some(PluginRecommendations);
    }
    if path.contains("/ps/plugins") {
        return Some(PluginDirectory);
    }
    if path.ends_with("/ps/apps/batch") {
        return Some(ConnectorMetadata);
    }
    if path.contains("/connectors/directory/") {
        return Some(ConnectorDirectory);
    }
    if path.contains("/connectors/") && !path.contains("/mcp/") {
        return Some(ConnectorMetadata);
    }
    if path.contains("/hazelnuts/") || path.contains("/skills/") {
        return Some(CloudSkills);
    }
    if path.ends_with("/settings/user")
        || path.ends_with("/user/settings")
        || path.ends_with("/settings/voices")
        || path.ends_with("/settings/account_user_setting")
    {
        return Some(AccountPreferences);
    }
    if path.contains("/accounts/check") {
        return Some(WorkspaceRouting);
    }
    if path.contains("/codex/pets/") {
        return Some(PetAssets);
    }
    if path.ends_with("/announcement_tip.toml") {
        return Some(Announcements);
    }
    if path.contains("/codex/install.") {
        return Some(SoftwareUpdates);
    }
    if path.contains("/repos/openai/codex/releases") {
        return Some(ReleaseChecks);
    }
    if (host == "api.github.com" || host == "github.com" || host == "raw.githubusercontent.com")
        && (path.contains("/openai/plugins") || path.contains("/repos/openai/plugins"))
    {
        return Some(CuratedPlugins);
    }
    if let Some(body) = body
        && let Ok(value) = serde_json::from_slice::<serde_json::Value>(body)
        && let Some(method) = value.get("method").and_then(serde_json::Value::as_str)
        && matches!(
            method,
            "tools/list" | "resources/list" | "resources/templates/list"
        )
    {
        return Some(AppsToolCatalog);
    }
    None
}

/// Background requests must identify their category even for custom destinations.
/// `None` represents unclassified background traffic and is always rejected.
pub fn check_background_sync(category: Option<SyncCategory>) -> Result<(), crate::HttpError> {
    match category {
        Some(category) if sync_allowed(category) => Ok(()),
        Some(category) => Err(crate::HttpError::Build(format!(
            "{category:?} synchronization disabled"
        ))),
        None => Err(crate::HttpError::Build(
            "unclassified background request rejected".to_string(),
        )),
    }
}

// Decode percent escapes before matching and ignore trailing path separators. The
// normalized value is used only for policy decisions, never to rewrite the request.
fn normalized_sync_path(path: &str) -> String {
    let mut decoded = Vec::with_capacity(path.len());
    let mut bytes = path.as_bytes().iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut probe = bytes.clone();
            if let (Some(a), Some(b)) = (probe.next(), probe.next())
                && let (Some(a), Some(b)) = ((a as char).to_digit(16), (b as char).to_digit(16))
            {
                decoded.push((a * 16 + b) as u8);
                bytes = probe;
                continue;
            }
        }
        decoded.push(byte);
    }
    let decoded = String::from_utf8_lossy(&decoded);
    let mut segments = Vec::new();
    for segment in decoded.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    format!("/{}", segments.join("/"))
}

pub(crate) fn check_sync_request(request: &reqwest::Request) -> Result<(), crate::HttpError> {
    if let Some(category) = sync_category_for_request(
        request.url(),
        request.body().and_then(reqwest::Body::as_bytes),
    ) && !sync_allowed(category)
    {
        return Err(crate::HttpError::Build(format!(
            "{category:?} synchronization disabled; use the frozen snapshot"
        )));
    }
    Ok(())
}

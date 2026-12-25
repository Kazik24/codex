use super::*;

#[test]
fn explicit_category_overrides_default_but_force_disable_wins() {
    let mut policy = SyncConfig::default();
    assert!(policy.allows(SyncCategory::ModelCatalog));
    policy.model_catalog = Some(false);
    assert!(!policy.allows(SyncCategory::ModelCatalog));
    assert!(policy.allows(SyncCategory::InstalledPluginBundles));
    policy.enabled = false;
    policy.model_catalog = Some(true);
    assert!(policy.allows(SyncCategory::ModelCatalog));
    policy.force_disable = true;
    assert!(!policy.allows(SyncCategory::ModelCatalog));
    assert!(!policy.allows(SyncCategory::InstalledPluginBundles));
}

#[test]
fn device_settings_are_strict_and_resolve_custom_snapshot_relative_to_home() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join("config.toml"),
        "[sync]\nenabled = false\nsnapshot = 'snapshot'\nmodel_catalog = true\n",
    )
    .unwrap();
    let policy = SyncConfig::load(home.path()).unwrap();
    assert!(policy.allows(SyncCategory::ModelCatalog));
    assert_eq!(policy.snapshot, home.path().join("snapshot"));
    std::fs::write(
        home.path().join("config.toml"),
        "[sync]\nmodle_catalog = false\n",
    )
    .unwrap();
    assert!(SyncConfig::load(home.path()).is_err());
}

#[test]
fn snapshot_rejects_modified_missing_unlisted_and_traversal_inputs() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("plugin")).unwrap();
    std::fs::write(
        directory.path().join("plugin/SKILL.md"),
        "pinned instructions",
    )
    .unwrap();
    let digest = format!("{:x}", Sha256::digest(b"pinned instructions"));
    std::fs::write(
        directory.path().join("manifest.json"),
        serde_json::to_vec(
            &serde_json::json!({"schema_version": 1, "files": {"plugin/SKILL.md": digest}}),
        )
        .unwrap(),
    )
    .unwrap();
    let policy = SyncConfig {
        snapshot: directory.path().to_path_buf(),
        ..SyncConfig::default()
    };
    assert!(policy.frozen_path("plugin").is_ok());
    assert!(policy.frozen_path("../plugin").is_err());
    assert!(policy.frozen_path("missing.json").is_err());
    std::fs::write(directory.path().join("plugin/new.md"), "unlisted").unwrap();
    assert!(policy.frozen_path("plugin").is_err());
    std::fs::remove_file(directory.path().join("plugin/new.md")).unwrap();
    std::fs::write(directory.path().join("plugin/SKILL.md"), "new instructions").unwrap();
    assert!(policy.frozen_path("plugin").is_err());
}

#[test]
fn authentication_inference_and_usage_are_not_content_sync() {
    for value in [
        "https://auth.openai.com/oauth/token",
        "https://chatgpt.com/backend-api/codex/responses",
        "https://chatgpt.com/backend-api/wham/usage",
        "https://example.com/models/id/generate",
    ] {
        assert_eq!(
            sync_category_for_request(&url::Url::parse(value).unwrap(), None),
            None
        );
    }
    assert_eq!(
        sync_category_for_request(
            &url::Url::parse("https://example.com/models").unwrap(),
            None
        ),
        Some(SyncCategory::ModelCatalog)
    );
    assert_eq!(
        sync_category_for_request(
            &url::Url::parse("https://example.com/mcp").unwrap(),
            Some(br#"{"method":"tools/list"}"#)
        ),
        Some(SyncCategory::AppsToolCatalog)
    );
}

// A fresh process prevents the device policy from leaking into concurrent HTTP tests.
#[test]
fn frozen_transport_does_not_attempt_a_network_connection() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("config.toml"), "[sync]\nenabled = false\n").unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "sync_policy::tests::frozen_transport_child",
            "--ignored",
        ])
        .env("CODEX_HOME", home.path())
        .status()
        .unwrap();
    assert!(status.success());
}

#[tokio::test]
#[ignore = "executed by frozen_transport_does_not_attempt_a_network_connection in an isolated process"]
async fn frozen_transport_child() {
    set_device_sync_config(sync_config()).unwrap();
    set_device_sync_config(SyncConfig::default()).unwrap();
    assert!(
        SyncCategory::ALL.iter().all(
            |category| sync_allowed(*category) == (*category == SyncCategory::WorkspaceRouting)
        )
    );
    let client = crate::HttpClient::new(reqwest::Client::new());
    let error = client
        .get("http://127.0.0.1:9/models")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(error, crate::HttpError::Build(_)));
}

#[test]
fn checked_in_snapshot_has_historical_models_and_announcements() {
    let policy = SyncConfig::default();
    assert!(policy.frozen_bytes("models.json").is_ok());
    assert!(policy.frozen_bytes("announcement_tip.toml").is_ok());
}

#[test]
fn bootstrap_defaults_cannot_reenable_any_disabled_category() {
    let baseline = SyncConfig {
        enabled: false,
        ..SyncConfig::default()
    };
    let merged = baseline.restrict_to(&SyncConfig::default()).unwrap();
    for category in SyncCategory::ALL {
        assert_eq!(
            merged.allows(*category),
            *category == SyncCategory::WorkspaceRouting
        );
    }
    let individual = SyncConfig {
        model_catalog: Some(false),
        ..SyncConfig::default()
    };
    let merged = individual.restrict_to(&SyncConfig::default()).unwrap();
    assert!(!merged.allows(SyncCategory::ModelCatalog));
    assert!(merged.allows(SyncCategory::Announcements));
}

#[test]
fn changing_snapshots_in_a_frozen_process_is_rejected() {
    let a = SyncConfig {
        enabled: false,
        snapshot: PathBuf::from("/snapshot-a"),
        ..SyncConfig::default()
    };
    let b = SyncConfig {
        enabled: false,
        snapshot: PathBuf::from("/snapshot-b"),
        ..SyncConfig::default()
    };
    assert!(a.restrict_to(&b).is_err());
}

#[test]
fn individual_switches_are_independent_and_omissions_inherit_default() {
    for category in SyncCategory::ALL {
        let key =
            format!("{category:?}")
                .chars()
                .enumerate()
                .fold(String::new(), |mut key, (i, c)| {
                    if c.is_uppercase() && i != 0 {
                        key.push('_');
                    }
                    key.extend(c.to_lowercase());
                    key
                });
        let mut document = serde_json::to_value(SyncConfig::default()).unwrap();
        assert!(document.get(&key).is_none(), "omitted switch {key}");
        document[&key] = serde_json::Value::Bool(false);
        let mut policy: SyncConfig = serde_json::from_value(document).unwrap();
        for candidate in SyncCategory::ALL {
            assert_eq!(policy.allows(*candidate), candidate != category);
        }
        policy.enabled = false;
        assert!(
            SyncCategory::ALL
                .iter()
                .all(|category| policy.allows(*category)
                    == (*category == SyncCategory::WorkspaceRouting
                        && policy.workspace_routing != Some(false)))
        );
    }
}

#[cfg(unix)]
#[test]
fn snapshot_rejects_symlinked_manifest_and_payload() {
    let directory = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("data"), "pinned").unwrap();
    let digest = format!("{:x}", Sha256::digest(b"pinned"));
    let manifest = serde_json::json!({"schema_version": 1, "files": {"data": digest}});
    std::fs::write(
        outside.path().join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let policy = SyncConfig {
        snapshot: directory.path().to_path_buf(),
        ..SyncConfig::default()
    };
    std::os::unix::fs::symlink(
        outside.path().join("manifest.json"),
        directory.path().join("manifest.json"),
    )
    .unwrap();
    assert!(policy.frozen_bytes("data").is_err());
    std::fs::remove_file(directory.path().join("manifest.json")).unwrap();
    std::fs::write(
        directory.path().join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::os::unix::fs::symlink(outside.path().join("data"), directory.path().join("data")).unwrap();
    assert!(policy.frozen_bytes("data").is_err());
}

#[test]
fn actual_service_endpoints_are_classified_under_their_own_switches() {
    for (path, category) in [
        (
            "/backend-api/ps/apps/batch",
            SyncCategory::ConnectorMetadata,
        ),
        (
            "/backend-api/ps/plugins/suggested/codex",
            SyncCategory::PluginRecommendations,
        ),
        (
            "/backend-api/plugins/featured",
            SyncCategory::PluginRecommendations,
        ),
        (
            "/backend-api/plugins/plugin-id/enable",
            SyncCategory::InstalledPluginMetadata,
        ),
        (
            "/backend-api/ps/plugins/installed",
            SyncCategory::InstalledPluginMetadata,
        ),
        (
            "/backend-api/wham/config/bundle",
            SyncCategory::ManagedConfiguration,
        ),
        (
            "/backend-api/settings/voices",
            SyncCategory::AccountPreferences,
        ),
        (
            "/backend-api/accounts/check/v4-2023-04-27",
            SyncCategory::WorkspaceRouting,
        ),
    ] {
        let url = url::Url::parse(&format!("https://chatgpt.com{path}")).unwrap();
        assert_eq!(
            sync_category_for_request(&url, None),
            Some(category),
            "{path}"
        );
    }
}

#[test]
fn generated_schema_exposes_every_individual_control() {
    let schema = serde_json::to_value(schemars::schema_for!(SyncConfig)).unwrap();
    let settings = serde_json::to_value(SyncConfig::default()).unwrap();
    for key in settings.as_object().unwrap().keys() {
        assert!(
            schema["properties"].get(key).is_some(),
            "schema missing {key}"
        );
    }
    assert_eq!(schema["additionalProperties"], false);
}

#[test]
fn omitted_categories_inherit_default_and_survive_cli_style_merging() {
    let policy: SyncConfig = toml::from_str("enabled = false\nmodel_catalog = true").unwrap();
    assert!(policy.allows(SyncCategory::ModelCatalog));
    assert!(!policy.allows(SyncCategory::Announcements));
    let mut value = toml::Value::try_from(SyncConfig::default()).unwrap();
    value
        .as_table_mut()
        .unwrap()
        .insert("enabled".into(), false.into());
    value
        .as_table_mut()
        .unwrap()
        .insert("model_catalog".into(), true.into());
    let decoded: SyncConfig = value.try_into().unwrap();
    assert_eq!(decoded, policy);
    let restricted = policy.restrict_to(&SyncConfig::default()).unwrap();
    assert!(restricted.allows(SyncCategory::ModelCatalog));
    assert!(!restricted.allows(SyncCategory::Announcements));
}

#[test]
fn force_disable_blocks_all_exceptions_and_cannot_be_undone_in_process() {
    let policy: SyncConfig =
        toml::from_str("enabled = false\nmodel_catalog = true\nforce_disable = true").unwrap();
    let restricted = policy.restrict_to(&SyncConfig::default()).unwrap();
    for category in SyncCategory::ALL {
        assert!(!policy.allows(*category));
        assert!(!restricted.allows(*category));
    }
}

#[test]
fn invalid_device_configuration_fails_closed() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join("config.toml"),
        "[sync]\nenabled = false\nmodel_catalog = true\nforce_disable = 'invalid'\n",
    )
    .unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "sync_policy::tests::frozen_transport_child",
            "--ignored",
        ])
        .env("CODEX_HOME", home.path())
        .status()
        .unwrap();
    assert!(status.success());
}

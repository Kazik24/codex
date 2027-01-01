# Remote synchronization controls in Codex 0.169.0

This inventory applies to branch `no_sync_v0.169.0`, based on upstream tag
`rust-v0.169.0`. It covers automatic refreshes and explicit acquisition paths
that retrieve remotely maintained configuration, catalogs, bundles or assets.
The controls are documented in [FROZEN-SYNC.md](FROZEN-SYNC.md).

| Configuration category | Controlled paths and frozen behavior |
| --- | --- |
| `curated_plugins` | [Curated repository synchronization](../codex-rs/core-plugins/src/startup_sync.rs); use the verified historical repository when disabled. |
| `installed_plugin_bundles` | [Bundle downloads](../codex-rs/core-plugins/src/remote_bundle.rs), Git/npm acquisition and [bundle selection](../codex-rs/core-plugins/src/store.rs); frozen selection never borrows current cache contents. |
| `installed_plugin_metadata` | [Account inventory refresh, reconciliation and cache reads](../codex-rs/core-plugins/src/manager.rs); current remote installation state is unavailable when disabled. |
| `marketplace_updates` | [Marketplace upgrades](../codex-rs/core-plugins/src/marketplace_upgrade.rs), Git acquisition and refresh; mutable remote checkouts are excluded when historical data is absent. |
| `plugin_directory` | [Remote plugin discovery](../codex-rs/core-plugins/src/remote.rs); current remote directory data is unavailable when disabled. |
| `plugin_recommendations` | [Featured and recommended plugins](../codex-rs/core-plugins/src/remote.rs); remote recommendations and their mutable cache fallbacks are disabled. |
| `executor_plugins` | Compatibility setting: the newer executor plugin reconciliation subsystem is absent from 0.169.0. No newer reconciliation implementation is imported. |
| `cloud_skills` | [Skill catalog refresh, availability and cloud reads](../codex-rs/ext/skills/src/state.rs); no live discovery or current cloud resource cache fallback when disabled. |
| `cloud_plugins` | [Cloud plugin catalog refresh](../codex-rs/ext/mcp/src/cloud_plugin.rs); account-specific historical catalogs are unavailable. |
| `model_catalog` | Defaults to enabled independently of `sync.enabled`, allowing discovery of new models. Explicit `model_catalog = false` or `force_disable = true` makes [catalog configuration](../codex-rs/core/src/config/mod.rs) load the verified historical model catalog. |
| `feature_evaluations` | Compatibility setting: the newer Statsig feature-evaluation runtime is absent from 0.169.0. Statsig metrics export uses `telemetry`. |
| `telemetry` | Analytics queues and authenticated sends, all built-in/custom OTEL log/trace/metric exporters, and feedback event/attachment uploads are disabled. OTEL SDK exports are gated independently of shared HTTP transport. Explicit category exceptions and `force_disable` retain normal precedence. |
| `managed_configuration` | [Managed auth setup and bundle loads](../codex-rs/cloud-config/src/bundle_loader.rs), plus [managed service requests](../codex-rs/cloud-config/src/service.rs); eligible accounts fail closed if historical policy is unavailable. |
| `apps_tool_catalog` | [Apps negotiation/listing](../codex-rs/codex-mcp/src/rmcp_client.rs) and [disk catalog cache](../codex-rs/connectors/src/connector_runtime/persistence.rs); current declarations are not frozen fallback. |
| `mcp_tool_catalog` | [Generic MCP catalog negotiation and listing](../codex-rs/codex-mcp/src/rmcp_client.rs); disabled catalogs are unavailable. |
| `connector_directory` | [Connector listing and cached directory reads](../codex-rs/connectors/src/lib.rs). |
| `connector_metadata` | [Metadata cache](../codex-rs/connectors/src/metadata_store.rs) and [backend connector requests](../codex-rs/chatgpt/src/connectors.rs). |
| `account_preferences` | [Git attribution preference resolution](../codex-rs/ext/git-attribution/src/policy.rs) uses disabled attribution; shared HTTP guards reject remote voice preference reads/writes. |
| `workspace_routing` | Defaults to enabled independently of `sync.enabled` for ChatGPT startup and inference routing. Explicit `workspace_routing = false` or `force_disable = true` makes shared HTTP guards reject discovery; historical account routes are unavailable. |
| `release_checks` | [TUI release checks](../codex-rs/tui/src/updates.rs) and matching shared HTTP requests. |
| `software_updates` | [Daemon updater selection](../codex-rs/app-server-daemon/src/lib.rs), [scheduled/manual updates and installer fetching](../codex-rs/app-server-daemon/src/update_loop.rs). |
| `announcements` | [Announcement selection](../codex-rs/tui/src/tooltips.rs) reads the historical announcement file. |
| `pet_assets` | [Pet assets](../codex-rs/tui/src/pets/asset_pack.rs) must be present in the verified snapshot; missing historical assets remain unavailable. |

## Enforcement and process boundaries

[The shared policy](../codex-rs/http-client/src/sync_policy.rs) preserves explicit
category settings, applies the force-disable switch and intersects effective
permissions across process reloads. The [device loader](../codex-rs/config/src/loader/mod.rs)
publishes user-file and CLI settings before awaiting remote configuration.
Project and remote configuration cannot grant synchronization permission.

Shared HTTP guards reject recognized disabled endpoints before connecting,
including direct and pooled requests and every redirect hop. Analytics matching
covers both `/codex/analytics-events/events` and `/wham/analytics-events/events`;
standard OTLP export paths and Sentry envelope paths are recognized independently
of the collector hostname. Paths are normalized for policy matching.
Categorized background requests also enforce their declared category for custom
URLs, and marked background traffic without a category is rejected. Opaque
imported HTTP clients fail closed under restricted sync policies because their
redirect settings cannot be verified. Feature gates also cover acquisition
through Git and npm, which do not pass through the HTTP client. Ordinary tools
and separate application processes remain outside this boundary.

When any category is frozen, the local TUI avoids automatic managed-daemon
selection and uses its embedded backend. This prevents a cached upstream daemon
from bypassing the fork's controls. Explicit remote servers and independently
started executors require their own compatible implementation and policy.

Authentication, inference, usage, user-requested tool networking and
external plugin scripts retain their existing controls. Cloud conversations,
remote-control sessions and local memory/compaction behavior are separate from
this catalog/configuration freeze. Hosted model weights and server-side behavior
cannot be pinned by the local snapshot. This static source inventory is not a
network sandbox or a claim that arbitrary indirect network effects are absent.

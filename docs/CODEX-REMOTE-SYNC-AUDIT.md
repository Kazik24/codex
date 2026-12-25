# Remote synchronization and mutable remote inputs in the Codex fork

Inspected on 2026-12-24 at commit
`469cdd483e88b7e88562f9ee05ce422c9e617928`.

The inventory describes remote paths with synchronization enabled. The fork's
implemented controls and frozen fallbacks are documented in
[FROZEN-SYNC.md](FROZEN-SYNC.md).

This is a static source audit, not a network capture or a statement that every
path is enabled in the running session. “Automatic” means that after the relevant
feature/account/session is enabled, refresh or acquisition can happen without
approving each refresh. Some paths log failures or announce results, so
“automatic” does not always mean invisible.

The inventory includes OpenAI services, OpenAI-controlled GitHub repositories,
and OpenAI asset CDNs. Configurable third-party sources are identified separately.
Ordinary inference and explicitly requested downloads are distinguished from
configuration synchronization. There is no claim that a static inspection proves
the absence of every possible indirect network effect.

In the paths below, `$CODEX_HOME` means the resolved Codex home, normally
`~/.codex`; providers, deployment policies, and platform can change applicability.

## Automatic update and synchronization mechanisms

### 1. Git-backed OpenAI curated plugin catalog and installed plugin refresh

- Trigger: plugin startup when plugins are enabled and the chosen marketplace
  provider uses the local curated source rather than the remote global catalog.
- Source: `https://github.com/openai/plugins.git`, with GitHub HTTP fallback.
  A final `chatgpt.com/backend-api/plugins/export/curated` fallback bootstraps a
  missing snapshot only; it does not refresh an existing snapshot.
- Changes: `$CODEX_HOME/.tmp/plugins`, `.tmp/plugins.sha`, locks/staging, and
  configured curated plugins under `plugins/cache`. Plugins removed from the
  refreshed catalog can have their stale cached installations removed.
- Evidence: [startup selection](../codex-rs/core-plugins/src/manager.rs#L1108),
  [download/sync](../codex-rs/core-plugins/src/startup_sync.rs#L23),
  [cache replacement/removal](../codex-rs/core-plugins/src/loader.rs#L407).

### 2. Account-installed remote plugin bundle reconciliation

- Trigger: plugin startup, plugin-list background work, and reconciliation after
  relevant install/account changes. Plugins must be enabled and compatible
  authenticated account access must be available.
- Source: Plugin Service `/ps/plugins/installed`, including download URLs.
- Changes: installs/replaces remote-owned plugin bundles, active release
  selection, installation receipts, staging and hook-trust bookkeeping;
  removes obsolete remote-owned cache entries when appropriate. Bundles can
  include skill instructions, references, scripts, app declarations, MCP
  declarations and hooks. Hook activation still has separate trust rules.
- This path does not require the remote global catalog selector to be enabled.
- Evidence: [startup scheduling](../codex-rs/core-plugins/src/manager.rs#L3396),
  [bundle-sync gate](../codex-rs/core-plugins/src/manager.rs#L2137),
  [inventory request](../codex-rs/plugin-materialization/src/remote.rs#L748),
  [reconcile](../codex-rs/plugin-materialization/src/reconcile.rs#L213),
  [materialization](../codex-rs/plugin-materialization/src/remote_bundle.rs#L603).

### 3. Installed-plugin metadata and effective availability refresh

- Trigger: startup and relevant list, account, workspace and mutation paths.
- Source: account Plugin Service inventory.
- Changes: in-memory installed metadata, enabled/available state and policy
  projections. These affect which cached skills/apps/MCP capabilities are visible
  even without downloading a new bundle. Effective changes invalidate skills and
  plugin caches and refresh MCP/hook runtimes.
- It need not rewrite `config.toml` to change effective behavior.
- Evidence: [metadata refresh](../codex-rs/core-plugins/src/manager.rs#L2108),
  [effective change propagation](../codex-rs/app-server/src/effective_plugin_change.rs#L24),
  [skill metadata projection](../codex-rs/core-plugins/src/manager/skill_catalog.rs#L18).

### 4. Configured Git marketplace auto-upgrade and plugin-cache refresh

- Trigger: a startup background worker when plugins and local marketplaces are
  available. This is separate from the built-in curated catalog sync.
- Source: configured marketplace Git URLs and refs; OpenAI-controlled if configured
  that way, otherwise third-party. Branch refs can move.
- Changes: marketplace checkouts and configured plugin caches, then effective
  runtime inventories. The operation retains Git-source policy checks.
- Evidence: [automatic startup worker](../codex-rs/core-plugins/src/manager.rs#L3410),
  [upgrade implementation](../codex-rs/core-plugins/src/marketplace_upgrade.rs#L114),
  [cache refresh after upgrade](../codex-rs/core-plugins/src/manager.rs#L3519).

### 5. Remote plugin directory, collections, featured entries and recommendations

- Trigger: discovery/list operations and scheduled background refresh; some
  recommendation paths require the separate `recommended_plugins` feature.
- Changes: remote catalog JSON under `cache/remote_plugin_catalog` and in-memory
  discovery/recommendation data, including install/availability metadata.
- Catalog disk freshness is three hours. A refreshed suggestion is not by itself
  an automatic installation of every suggested plugin.
- Evidence: [disk catalog cache](../codex-rs/core-plugins/src/remote/catalog_cache.rs#L26),
  [list background work](../codex-rs/core-plugins/src/manager.rs#L2365),
  [recommendations](../codex-rs/core-plugins/src/remote.rs#L680),
  [featured IDs](../codex-rs/core-plugins/src/remote_legacy.rs#L133).

### 6. Plugin reconciliation on selected executors

- Trigger: environment discovery/prewarm when `plugins` and
  `executor_plugin_reconciliation` are enabled and the executor advertises support.
  The latter feature defaults to false in this checkout.
- Source: the executor's own account-bound Plugin Service configuration.
- Changes: the executor's plugin cache and discovered capability inventories.
  This is a second synchronization location beyond the CLI host filesystem.
- Evidence: [host trigger](../codex-rs/core/src/session/executor_discovery.rs#L49),
  [executor preparation](../codex-rs/exec-server/src/plugin_reconcile.rs#L31),
  [executor commit](../codex-rs/exec-server/src/discoverV2/capability_manager.rs#L87).

### 7. Cloud plugin/skill catalogs and remote skill contents

- Trigger: Cloud-backed sessions, catalog preparation, resource invalidation and
  reads, where the host supplies Cloud providers. `cloud.skills` permits skills by
  default but does not itself create a provider.
- Source: Cloud/MCP catalog resources; the account picker also retrieves linked,
  uploaded and built-in skills from OpenAI services.
- Changes: in-memory catalog/read caches and model-visible skill metadata and
  instructions. Built-in skill files can be fetched on demand; this is not proof
  that all Cloud skills are automatically written into the host plugin cache.
- Evidence: [session catalog refresh](../codex-rs/core/src/session/cloud_plugins.rs#L80),
  [Cloud skill refresh/read cache](../codex-rs/ext/skills/src/state.rs#L301),
  [account skills](../codex-rs/core-plugins/src/remote/account_skills.rs#L140),
  [built-in downloads](../codex-rs/core-plugins/src/remote/account_skills.rs#L378),
  [configuration](../codex-rs/config/src/config_toml.rs#L150).

### 8. Model discovery, instruction templates, tool wording and capabilities

- Trigger: model discovery/cache misses, credential changes, response ETag hints,
  and the app-server maintenance worker (immediately, then every 270 seconds).
- Source: the selected provider's `/models` or explicit catalog endpoint. For
  normal ChatGPT-backed operation this is OpenAI.
- Changes: `models_cache.json` and scoped catalog caches, plus runtime metadata.
  The catalog includes base instructions, developer guidance, tool descriptions
  and prefixes, Apps/plugin wording, approval/permission messages, collaboration
  messages, budgets, confirmation-policy documents and capability/default data.
- Remote capability declarations do not themselves replace all client-side
  authorization checks. Catalog changes can nevertheless change model behavior.
- `model_catalog_json` selects a static manager for the inspected OpenAI provider
  path. The legacy `remote_models` feature is marked removed; do not treat it as
  an effective universal opt-out.
- Evidence: [periodic worker](../codex-rs/app-server/src/models_refresh_worker.rs#L11),
  [manager/cache](../codex-rs/models-manager/src/manager.rs#L47),
  [response-driven refresh](../codex-rs/core/src/session/turn.rs#L3979),
  [instruction fields](../codex-rs/protocol/src/openai_models.rs#L641),
  [tool wording fields](../codex-rs/protocol/src/openai_models.rs#L761),
  [static manager](../codex-rs/model-provider/src/provider.rs#L765).

### 9. Statsig feature evaluations and dynamic configuration

- Trigger: process startup if `statsig_gates` is enabled and a nonempty client key
  was bundled at compile time. The key also determines the default enablement.
- Source: account backend bootstrap and `ab.chatgpt.com` SDK endpoints.
- Changes: process-local decisions; normal successful refresh is every ten
  minutes, with one-minute bootstrap retries and auth-change handling.
- Current consumers include sandbox helper selection, a refusal fallback
  rollout, voice availability, member-usage visibility and usage-limit notices.
  This is not a mechanism that rewrites every TOML feature setting.
- Evidence: [startup gate/key](../codex-rs/core/src/statsig.rs#L40),
  [refresh loop](../codex-rs/statsig/src/evaluations.rs#L136),
  [feature default](../codex-rs/features/src/lib.rs#L1314).

### 10. Cloud-managed configuration and requirements

- Trigger: eligible business/education/enterprise-like ChatGPT accounts, or an
  explicitly configured managed config server. Startup loads a bundle; a worker
  refreshes normally every fifteen minutes, retrying startup timeouts sooner.
- Changes: `cloud-config-bundle-cache.json` (or source-scoped cache), and effective
  enterprise configuration/requirements observed by later config loads. A remote
  change can affect policy and settings without rewriting the user's TOML file.
- The loader validates bundles and binds them to account identity. Applicability
  to existing sessions depends on the particular runtime refresh path; it is not
  an unrestricted replacement of all live session settings every fifteen minutes.
- Evidence: [eligibility](../codex-rs/cloud-config/src/chatgpt.rs#L21),
  [backend](../codex-rs/cloud-config/src/backend.rs#L125),
  [worker ownership](../codex-rs/cloud-config/src/bundle_loader.rs#L209),
  [intervals](../codex-rs/cloud-config/src/service.rs#L35),
  [effective layering](../codex-rs/config/src/loader/mod.rs#L284).

### 11. Managed daemon/CLI software updater

- Trigger: eligible managed stable/latest installations and updater lifecycle.
  `daemon_updates` defaults true; daemon updater settings default to enabled with
  a sixty-minute interval. There is a five-minute initial background delay.
- Source: `https://chatgpt.com/codex/install.sh` or the Windows installer and the
  release infrastructure used by it.
- Changes: package releases, current selection links/markers, updater executable,
  daemon restarts/recovery state, release pruning and associated local state.
- Eligibility is conditional: merely compiling the fork does not make it an
  eligible latest-channel managed installation. Explicitly pinned/source layouts
  are checked separately; an auto-update selection marker is required.
- Evidence: [settings](../codex-rs/app-server-daemon/src/settings.rs#L18),
  [update loop](../codex-rs/app-server-daemon/src/update_loop.rs#L222),
  [eligibility](../codex-rs/app-server-daemon/src/managed_install.rs#L58),
  [explicit package pin](../codex-rs/app-server-daemon/src/prepare_install.rs#L44).

### 12. CLI release-version checking

- Trigger: release TUI startup, enabled by `check_for_update_on_startup`; stale
  version information is refreshed after twenty hours. Debug builds and the
  special source-build version are handled separately.
- Source: OpenAI's GitHub release metadata; package-manager variants also consult
  npm/Homebrew distribution metadata.
- Changes: `$CODEX_HOME/version.json` and update notices. This checker does not
  itself install a replacement binary; item 11 is the separate updater.
- Evidence: [checker and write](../codex-rs/tui/src/updates.rs#L27).

### 13. Authentication token refresh, recovery and agent identities

- Trigger: authentication use when refresh is due/near expiry, unauthorized
  recovery, and selected identity modes. Exact persistence depends on the auth
  storage mode; external token providers may own persistence themselves.
- Source: OpenAI OAuth/identity endpoints; explicitly configured enterprise MCP
  OAuth/config-server credentials have analogous refresh paths.
- Changes: stored tokens and last-refresh/account metadata in `auth.json` or
  keyring-backed storage; managed ChatGPT agent identity/task records can also be
  registered and persisted. Runtime agent registration has an in-memory lifecycle.
- Evidence: [refresh constants/endpoints](../codex-rs/login/src/auth/manager.rs#L252),
  [identity persistence](../codex-rs/login/src/auth/manager.rs#L833),
  [runtime registration](../codex-rs/runtime-agent-instance/src/registration.rs#L17).

### 14. Workspace/account route discovery

- Trigger: workspace account resolution and relevant account/workspace changes.
- Source: backend account checks.
- Changes: in-memory workspace name/routing/provider selection and related
  account projections; subsequent requests can use the resolved backend. This is
  not demonstrated as a periodic rewrite of user `config.toml`.
- Evidence: [discovery and cache](../codex-rs/app-server/src/request_processors/account_processor/workspace_routing.rs#L480).

### 15. Apps MCP tool catalog, server instructions and resource refresh

- Trigger: Apps MCP startup, discovery, relevant app/plugin/auth changes and
  server tool-list-change notifications. Generic configured MCP servers have
  similar behavior; they are OpenAI-sourced only if the selected server is.
- Changes: tool schemas/descriptions, namespace/server instructions, tool/resource
  caches and active runtime bindings. Apps persistence includes
  `cache/codex_apps_tools` and `cache/codex_apps_server_info`.
- Evidence: [server instructions and catalog invalidation](../codex-rs/codex-mcp/src/rmcp_client.rs#L1360),
  [catalog refresh](../codex-rs/codex-mcp/src/connection_manager/tool_catalog.rs#L929),
  [disk persistence](../codex-rs/connectors/src/connector_runtime/disk_persistence.rs#L34).

### 16. Connector directory and app metadata refresh

- Trigger: connector directory/metadata lookup, startup/UI prefetch where invoked,
  cache expiry and explicit refetch. Directory memory TTL is one hour.
- Source: OpenAI connector directory and workspace connector listing endpoints.
- Changes: `cache/codex_app_directory` JSON and process-local metadata, including
  accessibility/installation/display information. This is separate from tool
  definitions and plugin bundle downloads.
- Evidence: [directory fetch/publish](../codex-rs/connectors/src/lib.rs#L178),
  [directory disk cache](../codex-rs/connectors/src/directory_cache.rs#L12),
  [metadata store](../codex-rs/connectors/src/metadata_store.rs#L35).

### 17. Account-controlled Git attribution preference

- Trigger: Git attribution policy resolution during applicable sessions, cached
  by auth generation; transient timeout handling permits later retry.
- Source: backend user settings, specifically `commit_attribution_enabled`.
- Changes: effective attribution policy and therefore Git attribution behavior
  when the extension operates. This is an account preference fetched into memory,
  not a remote update of the local attribution implementation.
- Evidence: [policy fetch](../codex-rs/ext/git-attribution/src/policy.rs#L44).

### 18. Startup announcement text

- Trigger: TUI startup prewarm.
- Source: `raw.githubusercontent.com/openai/codex/main/announcement_tip.toml`.
- Changes: process-local announcement/tip data; no disk cache in this path.
- Evidence: [URL](../codex-rs/tui/src/tooltips.rs#L16),
  [prewarm](../codex-rs/tui/src/tooltips.rs#L188),
  [startup call](../codex-rs/tui/src/lib.rs#L1297).

### 19. Built-in pet asset acquisition/repair

- Trigger: loading a selected built-in pet when its cached spritesheet is absent
  or invalid. This can happen on a later startup for a previously selected pet.
- Source: `persistent.oaistatic.com/codex/pets/v1`.
- Changes: `$CODEX_HOME/cache/tui-pets/v1/assets`. Existing valid cached files are
  reused; this is on-demand acquisition/repair rather than a periodic updater.
- Evidence: [asset implementation](../codex-rs/tui/src/pets/asset_pack.rs#L26).

## Other remote state channels and conditional data updates

These count under a broad meaning of “data,” but should not be confused with
silent replacement of plugin/configuration files.

### 20. Usage, rate limits, costs, organization notices and voice preferences

The TUI/app-server fetches account rate limits, usage summaries, workspace
messages and voice settings on the appropriate UI/request paths. The turn-cost
worker polls at 150-second intervals while applicable; Responses streams also
carry rate-limit, usage and moderation data. These update UI/runtime data and
potentially thread/usage records through the normal event path. Voice settings
are explicitly read/written through account RPCs, not an unconditional background
rewrite of local voice configuration.

Evidence: [account fetches](../codex-rs/app-server/src/request_processors/account_processor.rs#L1440),
[voice preferences](../codex-rs/app-server/src/request_processors/account_processor/voice_settings.rs#L39),
[cost worker interval](../codex-rs/app-server/src/turn_cost_worker.rs#L27),
[Responses metadata](../codex-rs/codex-api/src/common.rs#L201).

### 21. Cloud session/message synchronization and remote control

When a Cloud backend/session or Dot room is selected, history, messages, live
events and room state are fetched/refreshed through their remote clients. When
remote control is explicitly enabled, enrollment, reconnect and forwarded RPCs
can update local enrollment/database state and perform the operations authorized
for that remote session. Daemon remote control defaults false. These are
feature/session-specific channels, not evidence that every local thread is
automatically imported from OpenAI.

Evidence: [Cloud client](../codex-rs/cloud-client/src/lib.rs),
[Cloud history](../codex-rs/cloud-client/src/history.rs),
[Dot synchronization](../codex-rs/tui/src/app/dots/sync.rs#L173),
[remote enrollment persistence](../codex-rs/app-server-transport/src/transport/remote_control/enroll.rs#L349),
[remote control default](../codex-rs/app-server-daemon/src/settings.rs#L27).

### 22. Infrastructure cookies and connection routing affinity

HTTP/WebSocket responses automatically update permitted infrastructure cookies
and connection routing pins. These stores are process/connection memory, not a
disk settings sync. They can change request routing while preserving scoped
origin/path rules.

Evidence: [shared cookie store](../codex-rs/http-client/src/chatgpt_cloudflare_cookies.rs#L17),
[routing affinity](../codex-rs/http-client/src/chatgpt_routing_affinity.rs#L1).

### 23. Catalog-dependent model selection and launch migrations

Remote catalog availability/default/upgrade metadata feeds client model
selection. This checkout also stages automatic launch choices and has a
conditional restored-thread upgrade path. The latter announces a successful
upgrade. Automatic new-thread choices explicitly do not save user defaults;
saving a launch choice has a separate explicit-acceptance requirement. Therefore
this can change the effective/thread model without justifying a claim of silent
global default replacement.

Evidence: [launch selection](../codex-rs/tui/src/app/model_welcome/launch.rs#L90),
[restored-thread upgrade](../codex-rs/tui/src/app/model_welcome/launch.rs#L245),
[explicit default save](../codex-rs/tui/src/app/model_welcome/launch.rs#L291).

## Related automatic writes that are not remote synchronization

- **System skills:** embedded into the executable and re-extracted to
  `skills/.system` if the embedded fingerprint changes. Local edits can be replaced,
  but this path does not fetch current skills from OpenAI. See
  [system skill installer](../codex-rs/skills/src/lib.rs#L69).
- **Memory pipeline:** when `memories` is enabled (default false here), eligible
  root startup launches model-assisted extraction/consolidation and local pruning.
  It changes local memory files/state using model results, rather than syncing a
  remote account memory folder. See
  [startup pipeline](../codex-rs/memories/write/src/start.rs#L20).
- **Remote compaction:** inference can replace retained conversation context with
  a server-produced summary and record it locally. This is normal session-context
  processing, not a downloaded configuration update. See
  [compaction installation](../codex-rs/core/src/compact_remote_v2_installation.rs#L96).
- **Model-generated titles and normal inference output:** remote results become
  session/UI data; executing model tool calls can edit files under normal tool
  authorization. This is not an independent arbitrary file-sync service. See
  [Cloud title generation](../codex-rs/app-server-client/src/cloud_backend/thread_title.rs#L77).
- **Desktop installation:** `codex app` can download/install the macOS desktop app
  when missing, but only on that invoked path and with a download message. See
  [desktop installer](../codex-rs/cli/src/desktop_app/mac.rs#L16).
- **Skill installer/docs scripts and package installation:**
  explicitly invoked or build-time downloads, not autonomous Codex startup sync.
- **Managed OS configuration:** macOS managed preferences and local config/file
  watchers can change effective settings, but they are not themselves a Codex
  download from OpenAI. A device-management product may update their inputs.
- **Telemetry and feedback:** outbound uploads are a separate inventory. Uploading
  logs is not a mechanism that downloads replacement policy/settings files.

## Controls and reproducibility implications

1. `features.plugins = false` is the broad host plugin startup gate in the inspected
   manager. `features.remote_plugin = false` alone is not a synchronization freeze:
   it can select Git-backed curated syncing, and installed-bundle reconciliation
   has its own gate. Cloud/executor capability sources must be considered separately.
2. `check_for_update_on_startup = false` controls the release notice checker, not
   plugin/model/config sync and not every managed daemon update path.
3. Managed daemon settings have `updater.autoUpdateEnabled`; latest-channel marker
   checks and `daemon_updates` also govern updater eligibility. Confirm the daemon
   package actually serving the client rather than relying only on `codex --version`.
4. `features.statsig_gates = false` disables the inspected Statsig startup path;
   disabling analytics logging is a different control.
5. A full static `model_catalog_json` uses the static manager on the inspected
   OpenAI provider path. Pinning only plugin skills does not freeze model-owned
   tool descriptions or base instruction templates.
6. There is no single verified “freeze all remote state” switch covering this
   inventory. Full reproducibility needs pinned complete plugin bundles, model
   catalogs and applicable managed configuration, explicit update policy and
   isolated storage, plus control of optional Cloud/MCP/executor sources.
7. Local source/content pinning cannot freeze a hosted model's weights, hidden
   service instructions, authorization decisions, or a remotely implemented
   tool's behavior. Those can change without any local file synchronization.

No source or runtime configuration was modified during this audit. Only this
report was added. No remote installation, update, synchronization or tests were
run; verification consisted of reading source and tracing callers and writes.

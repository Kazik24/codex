# Frozen synchronization implementation

The fork supports device-scoped `[sync]` controls and a vendored historical
snapshot stored alongside the fork at `../resources/frozen/2026-12-17`.
Synchronization is enabled by default, preserving normal behavior until the user opts out. `enabled` supplies the default for unspecified categories. Explicit category
settings override that default; `force_disable = true` disables every category.

```toml
[sync]
enabled = false
snapshot = "resources/frozen/2026-12-17"
```

This freezes remotely updated content, not authentication or inference. Restart
Codex and any serving daemon after changing these settings. A previously started
process or a different installed executable does not acquire these changes merely
because this source tree was edited.

## Individual controls

With `enabled = true`, each category can be frozen independently:

```toml
[sync]
enabled = true
snapshot = "resources/frozen/2026-12-17"

curated_plugins = false
installed_plugin_bundles = false
installed_plugin_metadata = false
marketplace_updates = false
plugin_directory = false
plugin_recommendations = false
executor_plugins = false
cloud_skills = false
cloud_plugins = false
model_catalog = false
feature_evaluations = false
managed_configuration = false
apps_tool_catalog = false
mcp_tool_catalog = false
connector_directory = false
connector_metadata = false
account_preferences = false
workspace_routing = false
release_checks = false
software_updates = false
announcements = false
pet_assets = false
```

The effective rule is `!force_disable && category.unwrap_or(enabled)`. These are device/process controls,
read from the device's `config.toml` before remote configuration is awaited.
CLI `-c sync.enabled=false` and other `sync.*` overrides are applied by the config
loader. Project configuration and remotely delivered configuration cannot grant
permission to synchronize. Profile-specific sync settings are not supported.
The device policy is shared within a process, rather than scoped to a thread.
Later config loads can only tighten it: default/bootstrap loads cannot re-enable
a disabled category. Switching a frozen snapshot also requires a restart.

The built-in snapshot string resolves to `../resources/frozen/2026-12-17`
relative to the fork during source execution and to
`codex-resources/frozen/2026-12-17` in a complete CLI package.
Other relative snapshot paths in device configuration resolve against Codex home;
an absolute path can select a separately reviewed snapshot. Complete package
assembly includes the frozen resources. Copying only the executable requires
providing a snapshot directory separately.

## Historical provenance

The snapshot contains actual public historical files, not current local account
caches renamed with an old date:

| Content | Historical source |
| --- | --- |
| Model catalog | Codex commit `5d11340c81210ed11d33befcc3745dd39392e5bd`, December 17, 2026 at 23:57:47 UTC |
| Announcement text | The same Codex commit |
| Curated plugin repository content | `openai/plugins` commit `9d78bafbb51a658db3628f44e0c349c20d619a22`, December 17, 2026 at 23:23:18 UTC |

`manifest.json` records sources, timestamps, SHA-256 hashes and unavailable
categories. Plugin instructions, references, scripts, manifests and assets are
included with their source executable bits. Files retain the licensing and
notices of their respective sources; the snapshot does not relicense plugins.
No credentials, account identifiers, conversations, databases or current account
caches were copied into the snapshot.

## Frozen behavior and missing data

| Category | Behavior when disabled |
| --- | --- |
| Model catalog | Read and validate historical `models.json`; use the static model manager, including its instructions and tool wording |
| Curated plugins | Read the historical repository; do not fetch Git/GitHub/export updates |
| Installed plugin bundles | Resolve configured curated plugin names to verified historical bundle roots; other marketplaces require their own snapshot entries and cannot use newer caches |
| Installed-plugin metadata | Do not reconcile current account inventory or let current remote enablement override local configuration |
| Marketplace updates | Suppress automatic upgrades, acquisition and refresh jobs; ignore mutable Git checkouts without historical data |
| Plugin directory | Do not use the remote provider; local historical curated discovery remains independently controlled by `curated_plugins` |
| Recommendations | No live featured/recommended requests |
| Executor plugins | Do not request reconciliation; executor also checks its own policy before preparing reconciliation |
| Cloud skills/plugins | No live Cloud discovery; absent historical account content is unavailable |
| Managed configuration | Eligible managed accounts fail with an explicit missing-historical-policy error; never substitute an empty policy or stale current cache |
| Apps/MCP catalogs | Do not negotiate or list current catalogs; historical account/tool inventories are unavailable in this snapshot |
| Connector directory/metadata | Do not serve newer mutable directory/metadata caches as historical fallback |
| Account preferences | Git attribution uses the local disabled fallback; remote voice preference reads/writes are blocked |
| Workspace routing | No live account-route discovery; account-dependent routing may be unavailable |
| Release checks/software updates | No release lookup or managed installer execution; the installed executable remains selected |
| Announcements | Parse the historical announcement file through ordinary display selection |
| Pets | Require a verified snapshot asset; absent assets are unavailable rather than fetched or borrowed from a newer cache |
| Feature evaluations | No live Statsig evaluation; consumers use their bundled false/empty defaults, not historical account decisions |

Disabling a prerequisite can also prevent a dependent operation. For example,
bundle reconciliation needs account inventory; setting `installed_plugin_metadata`
to false can prevent a live bundle reconciliation even if its own switch is true.
Set `force_disable = true` to disable every category regardless of exceptions.

A public plugin bundle does not establish that a user had installed/enabled that
plugin on the baseline date. The snapshot therefore does not auto-enable every
vendored plugin. Configure the desired plugin explicitly. A plugin that did not
exist in the historical repository remains unavailable; a recent account cache
is not an acceptable replacement.

The public snapshot contains no account-specific managed policies, installed-plugin
inventories, Cloud skills, Apps declarations, connector metadata or workspace
routes. Built-in false/empty feature defaults and disabled attribution are local
fallback choices; account-specific historical data remains unavailable.

## Enforcement

Typed configuration and a shared `SyncCategory` policy live in
[`sync_policy.rs`](../codex-rs/http-client/src/sync_policy.rs). The configuration
loader publishes device-owned settings before cloud-policy loads. Startup gates
suppress plugin refresh workers, Git marketplace updates, rollout initialization,
executor reconciliation, Cloud discovery, announcements and update checks.
Additional gates cover explicit plugin mutations, Git/npm acquisition, bundle downloads, managed
configuration fetches and MCP catalog negotiation.

The shared HTTP request layer additionally rejects recognized disabled sync
endpoints before connecting, including pooled requests and pooled redirects.
This is a defense behind the feature gates, not a generic network sandbox or a
promise to intercept arbitrary network activity by external plugin scripts.

Snapshot readers reject missing/unlisted content, unsupported manifest versions,
path traversal, symlinks and hash mismatches. Selected plugin directories are
validated before loading; frozen bundles are used in place and are not installed
over a user's mutable plugin cache. Per-plugin runtime data continues to use its
normal separate writable location.

Each executor is a separate process and must run this fork with its own frozen
policy/snapshot. The host suppresses its reconciliation requests; it cannot change
an independently running older executor's implementation or its unrelated work.

## Verification and acquisition

The `snapshot-codex-data.sh` helper supports:

```sh
snapshot-codex-data.sh --verify
snapshot-codex-data.sh --create 2026-12-17 --snapshot /new/review-snapshot.tar.gz
```

Verification uses local files only. Creation explicitly selects historical public
commits, downloads the pinned plugin archive, verifies its inventory and hashes,
and publishes a new gzip archive, checksum and readable manifest. It refuses
to overwrite an existing destination.
Neither operation changes runtime configuration or imports credentials. Review
and commit new snapshots explicitly; runtime fallback never refreshes them.

## Scope

Token refresh, live authorization, inference, rate limits, usage and transport
cookies remain operational. Optional Cloud conversation/message synchronization
and remote-control sessions retain their own feature controls; they are not
represented as frozen conversations. Ordinary user-requested tool actions and
external programs can still access the network under their existing permissions.
Local system-skill re-extraction, memory generation, conversation compaction and
normal generated output are separate local/runtime behaviors, not content sync.

Pinning local content cannot freeze hosted model weights, server-only
instructions, remote tool implementations or server authorization decisions.
This feature does not bypass managed account policy or other authorization rules.

## Baseline build validation

Completed validation on December 25, 2026 using the repository's pinned Rust
1.99.1 toolchain on Linux x86_64 GNU, with default features and the development
profile:

- `cargo check --workspace --locked`: passed, including voice-host.
- `cargo build --workspace --locked`: passed, including CLI, app-server, code-mode host and voice-host.
- `cargo test --locked -p codex-http-client sync_policy --lib`: twelve tests passed, plus the subprocess-only transport test. These ran in the actual workspace, with the snapshot in the sibling resources directory.
- `cargo test --locked -p codex-models-manager historical_catalog_is_compatible_with_current_model_schema --lib`: passed against the historical model catalog.
- `cargo test --locked -p codex-utils-cli --lib`: all 29 tests passed, including the regression for device sync overrides and rejection of unknown/profile sync fields.
- The compiled `codex-write-config-schema` generator reproduced the checked-in JSON schema exactly.
- Frozen snapshot: all 5,853 payload files verified against the manifest; the payload is owned by the parent repository, outside the fork.
- Snapshot acquisition/verification: four offline fixture tests passed.
- Complete package assembly: the targeted package-layout fixture test passed and verified the historical model catalog's packaged hash.
- The compiled CLI starts and reports `codex-cli 0.0.0`, matching the repository's development package version.
- CLI startup checks passed with both `-c sync.enabled=false` and `[sync] enabled = false` in `config.toml`.

## Native build requirements

On Debian 12, the development build requires `cmake`, `libcap-dev`,
`libasound2-dev` and `libudev-dev`, together with a matching GStreamer 1.28+
and GLib SDK for voice-host. The repository's
[native build recipe](../third_party/voice/README.md) builds the pinned,
hash-verified sources from `third_party/voice/sources.json`.

For Linux x86_64 GNU, the V8 archive and generated Rust bindings are pinned in
`MODULE.bazel` to the OpenAI Codex `rusty-v8-v152.2.0` release:

| Artifact | SHA-256 |
| --- | --- |
| `librusty_v8_ptrcomp_sandbox_release_x86_64-unknown-linux-gnu.a.gz` | `b3b490f2aa809eda7f6ac727f851fb00ce8355be72827577cfaac28c7137dbcd` |
| `src_binding_ptrcomp_sandbox_release_x86_64-unknown-linux-gnu.rs` | `3e4d5fecdbe0f98a6017e69d7ca82519a77fb032c5eb5e4cdbecdd3e2ec519d5` |

Select that archive/binding pair with `RUSTY_V8_ARCHIVE`,
`RUSTY_V8_ARCHIVE_SHA256` and `RUSTY_V8_SRC_BINDING_PATH`. Select the native
SDK with `PKG_CONFIG_PATH` and `LD_LIBRARY_PATH`. GStreamer and GLib must resolve
to the same SDK during linking and execution.

When the host also has an older GLib, keep default system library search paths
implicit so they cannot precede the selected SDK. Set `PKG_CONFIG` to a wrapper
containing:

```sh
#!/bin/sh
unset PKG_CONFIG_ALLOW_SYSTEM_LIBS
exec /usr/bin/pkg-config "$@"
```

The development voice-host binary depends on the selected SDK's shared libraries.
Runtime packaging uses the existing native-runtime staging pipeline.

The snapshot acquisition helper and package assembler use the sibling
`../resources` directory. Bazel declares it as the local `frozen_resources`
repository; building from source requires that directory beside the fork.

## Snapshot archive storage

The parent repository stores the snapshot as `2026-12-17.tar.gz`, with a
SHA-256 sidecar and readable manifest in `resources/frozen`. Its
`snapshot-codex-data.sh` helper verifies archives, acquires new dated archives,
and explicitly extracts snapshots for source execution. Docker extracts into
its build cache and packages the verified regular files. Package assembly
accepts `CODEX_FROZEN_RESOURCES` as the extracted `frozen` directory.

## Default, exceptions and kill switch

```toml
[sync]
enabled = false
model_catalog = true
force_disable = false
```

This enables only model discovery. Omitted categories inherit `enabled` (which
itself defaults to true). Explicit false settings disable individual categories.
`force_disable = true` overrides all exceptions and defaults to false. The same
settings are accepted as `-c sync.enabled=false -c sync.model_catalog=true` and
`-c sync.force_disable=true`. Process reloads only tighten effective permissions;
restart Codex and its daemon to re-enable a category or remove a kill switch.

Validation of the default/exception and kill-switch behavior: 15 policy tests
passed, including isolated subprocess transport checks, plus 11 CLI override
validator tests. These checks compiled the actual policy and validator sources
in a focused workspace using Rust 1.99.1. The updated sync schema was generated
from the Rust type. Full application compilation was not repeated for this change.

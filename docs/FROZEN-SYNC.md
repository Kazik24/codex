# Frozen synchronization for Codex 0.169.0

Branch `no_sync_v0.169.0` is based on upstream tag `rust-v0.169.0` and uses
Rust 1.95.0. It ports the sync changes from `main` without importing newer
application subsystems.

The fork supports device-scoped `[sync]` controls and a vendored historical
snapshot stored alongside the fork at `../resources/frozen/2026-12-17`.
Synchronization is enabled by default, preserving normal behavior until the user opts out. Model catalog sync and workspace routing default to true independently of `enabled`; explicit `model_catalog = false` or `workspace_routing = false` disables the respective category, and `force_disable = true` overrides both. `enabled` supplies the default for other unspecified categories. Explicit category
settings override that default; `force_disable = true` disables every category.

```toml
[sync]
enabled = false
snapshot = "resources/frozen/2026-12-17"
```

This freezes other remotely updated content and disables telemetry exports. Model discovery, workspace routing, authentication and inference remain available. Set `model_catalog = false` to use the frozen/local model catalog. Restart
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
telemetry = false
managed_configuration = false
apps_tool_catalog = false
mcp_tool_catalog = false
connector_directory = false
connector_metadata = false
account_preferences = false
workspace_routing = true # independent default; explicitly set false to block routing
release_checks = false
software_updates = false
announcements = false
pet_assets = false
```

The effective rule is `!force_disable && category.unwrap_or(enabled)`, except model catalog sync and workspace routing use `true` as their independent default. These are device/process controls,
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
| Model catalog | Enabled by default even when `enabled = false`, so model discovery can find newly released models. Explicit `model_catalog = false` or `force_disable = true` uses the verified historical `models.json` and static model manager, including its instructions and tool wording. |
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
| Workspace routing | Enabled by default even when `enabled = false`, because ChatGPT startup and model sessions need backend routing. Explicit `workspace_routing = false` or `force_disable = true` blocks discovery and can prevent ChatGPT-backed operation. |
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

The shared HTTP request layer rejects recognized disabled sync endpoints before
connecting. It recognizes both `/codex/analytics-events/events` and
`/wham/analytics-events/events`, standard OTLP HTTP/gRPC export paths, and Sentry
`/api/.../envelope` paths, including custom collector hosts. Policy matching
normalizes percent escapes, repeated separators, dot segments, and trailing
slashes without rewriting the URL sent to the server.

Background HTTP requests declare their category with
`RequestBuilder::background(Some(category))` or
`ReqwestTransport::background(Some(category))`. A marked background request with
no category is rejected even when synchronization is enabled. Explicit categories
protect custom catalog and artifact URLs independently of URL patterns; endpoint
rules remain an additional check. Catalog/configuration discovery, native
analytics, feedback, plugin catalogs and downloads, announcements, assets and
update checks carry categories at the shared HTTP boundary. Existing feature
checks remain responsible for frozen fallbacks, MCP catalog operations and
Git/npm subprocess acquisition. Git and npm categories are checked again immediately
before spawning network acquisition commands.

Codex follows HTTP redirects itself for both direct and routed clients, checking
URL policy and the background category before every hop. Direct redirects retain
a single request timeout budget and remove sensitive cross-origin headers.
Opaque imported `reqwest` clients are rejected when any sync category is disabled
or the request is marked as background, because their internal redirect policy
cannot be verified; use `HttpClientBuilder` or `RouteAwareClientPool` instead.

Unmarked operational traffic, including authentication, inference and usage
queries, remains allowed unless its destination matches a disabled category.
New background callers must use the categorized API; the HTTP layer cannot infer
intent from an arbitrary unknown URL. These controls are not a network sandbox
for ordinary tools, separate Desktop/extension processes or external scripts.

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

## Native build requirements

The Linux GNU CLI build requires C/C++ build tools, OpenSSL development
headers, pkg-config, `cmake` and `libcap-dev`. The build uses the toolchain
pinned in `codex-rs/rust-toolchain.toml`.

For Linux x86_64 GNU, the V8 archive and generated Rust bindings are pinned in
`MODULE.bazel` to the OpenAI Codex `rusty-v8-v152.2.0` release:

| Artifact | SHA-256 |
| --- | --- |
| `librusty_v8_ptrcomp_sandbox_release_x86_64-unknown-linux-gnu.a.gz` | `b3b490f2aa809eda7f6ac727f851fb00ce8355be72827577cfaac28c7137dbcd` |
| `src_binding_ptrcomp_sandbox_release_x86_64-unknown-linux-gnu.rs` | `3e4d5fecdbe0f98a6017e69d7ca82519a77fb032c5eb5e4cdbecdd3e2ec519d5` |

Select that archive/binding pair with `RUSTY_V8_ARCHIVE`,
`RUSTY_V8_ARCHIVE_SHA256` and `RUSTY_V8_SRC_BINDING_PATH`. The parent repository's
Docker helper selects and verifies these artifacts from `MODULE.bazel`.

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
model_catalog = true # optional: defaults to true independently of enabled
force_disable = false
```

Model discovery and workspace routing remain enabled even if their settings are omitted. Other omitted categories inherit `enabled` (which
itself defaults to true). Explicit false settings disable individual categories.
`force_disable = true` overrides all exceptions and defaults to false. The same
settings are accepted as `-c sync.enabled=false -c sync.model_catalog=true` and
`-c sync.force_disable=true`. Process reloads only tighten effective permissions;
restart Codex and its daemon to re-enable a category or remove a kill switch.


## Telemetry and feedback

`sync.telemetry` defaults to `sync.enabled`. With `sync.enabled = false`, Codex
creates no analytics queue or OTEL exporters and disables feedback uploads.
This covers unauthenticated Statsig metrics, authenticated product analytics,
custom OTLP HTTP/gRPC log, trace and metric exporters, and Sentry feedback events
and attachments. No historical telemetry is replayed from the snapshot.

An explicit `sync.telemetry = true` permits these channels while other categories
remain disabled; existing `analytics`, `feedback` and `otel` settings still apply.
`sync.force_disable = true` blocks telemetry regardless of that exception or an
explicitly enabled custom collector. As with other categories, policy reloads
only tighten permissions; re-enabling requires a restart.

Analytics checks the policy before queueing and sending, before refreshing auth
for delivery. OTEL checks before provider creation and at SDK export/flush time,
including transports outside the shared HTTP client. Feedback checks before
preparing an upload and before sending or retrying events and persisted report
parts. A report saved explicitly to a local archive remains available. Settings
forwarded to child processes omit disabled built-in metrics exporters.

These controls govern Codex telemetry exports. Local conversation history,
ordinary terminal/file logging, model inference, user-requested tool networking
and independently configured external programs retain their separate behavior.
Already transmitted data cannot be recalled by changing a running process's policy.

## Release-specific behavior

`executor_plugins` and `feature_evaluations` remain valid compatibility settings;
the newer plugin-reconciliation protocol and Statsig feature-evaluation runtime
are absent from 0.169.0. Existing executor discovery keeps its separate controls. Telemetry export is
controlled by `sync.telemetry` in addition to the existing telemetry settings. The other categories gate the implementations present in this
release; see [the audit](CODEX-REMOTE-SYNC-AUDIT.md).

Freezing any category suppresses automatic local managed-daemon selection so a
cached newer upstream backend cannot bypass the fork's policy. The TUI uses its
embedded 0.169.0 backend. `--no-daemon` explicitly selects embedded operation even
when all synchronization is enabled. Explicit remote servers must independently
run this fork and apply their own policy.

## Validation

The Linux x86_64 port was compiled with the release's Rust 1.95.0 toolchain.
The native package build completed for the CLI, code-mode host, exec server and
bubblewrap; the packaged CLI reports `codex-cli 0.169.0`. Runtime library checks
and fresh-profile CLI smoke checks passed for both `sync.force_disable=true`
and `sync.enabled=false` with `sync.model_catalog=true`. The package verified
all 5,853 snapshot payload files.

The configuration schema was regenerated using the 0.169.0 generator. Cargo.lock aligns internal workspace
package versions with 0.169.0; third-party versions, sources and checksums remain
unchanged from the release.

This validates the native Linux package; a Docker image build was not run in
this environment.

## Behavioral regression checks

The fork adds three regression tests in `scripts/test_frozen_sync_behavior.py`.
They check network traffic and public API outcomes for telemetry and catalog
synchronization, plus rejection and filesystem effects for unsafe snapshots.
Enabled controls prove that the local receivers and valid snapshot fixtures work.
The tests make no assertions about private state, schema layout, exact error text
or particular historical catalog contents. Existing upstream tests are preserved.

Run against a freshly built executable, without using your normal credentials:

```sh
CODEX_TEST_BINARY=/path/to/codex python3 -B -m unittest discover \
  -s scripts -p test_frozen_sync_behavior.py -v
```

The network checks use isolated temporary Codex homes and local receivers; they
skip when `CODEX_TEST_BINARY` is not set. Snapshot checks run without a Codex
binary or network access. The acquisition fixture supplies only external HTTP
responses; assertions concern the operation result and published files.

The shared HTTP boundary also has one integration test in
`codex-rs/http-client/tests/sync_egress.rs`. It observes TCP connection attempts
for normalized endpoints, uncategorized background requests, category overrides,
force-disable, direct/routed redirects, opaque clients, custom transport URLs,
and permitted operational requests:

```sh
cd codex-rs
cargo test -p codex-http-client --test sync_egress
```

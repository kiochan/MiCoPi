# Project Structure and Ownership

Drawing latency counters live in `src/application/drawing_performance.rs`, outside
document state, history and replay metadata. `src/plugins/windows.rs` exposes
their query-time JSON through existing diagnostics. Recording tile byte views,
digest reuse and compatibility/cost fixtures stay in `src/engine/replay.rs` and
`src/engine/replay/performance_tests.rs`. Desktop layout checkpoint deferral stays
in `src/desktop/mod.rs`. See [drawing diagnostics](workbench-diagnostics.md#drawing-timing-observations).

`src/engine/paint_admission.rs` compares the source metadata behind the last
successful compositor check. `src/plugins/adjustments.rs` checks the current
registered image definitions against the last accepted adjustment stack.
`src/plugins/tools.rs` uses both checks at contact start. Their transient
snapshots contain no pixels, mutable loans or replay state.

`src/platform/windows/pen_queue.rs` owns the bounded per-window packet queue
and reentrant history buffer. `desktop_bridge.rs` retrieves coalesced pen
updates and converts screen positions before borrowing the window hook.
`src/desktop/mod.rs` and `src/desktop/native_windows.rs` drain the canvas
owner's queue. The desktop submits only edited scalar fields to `brush.set`.

`src/engine/display.rs` converts straight document pixels onto opaque checker
cells in document coordinates. `Document` owns the damage list and protects
the last good frame on composition failure. `src/desktop/document_texture.rs`
converts just those rows into shared canvas and navigator uploads and measures
their cost. Preview surfaces use the same conversion in
`src/desktop/preview_image.rs` and keep independent damage and memory budgets.

`plugins/canvas/eyedropper_preview.rs` reads up to 49 pixels from the current
composite after refresh. Its local magnifier and comparison swatches use
the canvas view transform and never issue a pointer event or texture upload.

`src/engine/history_stack.rs` owns the shared undo/redo pages and byte
totals for retained edits. `document.rs` prices each edit, swaps inverse
payloads, and publishes completed edits and groups. `metadata_history.rs`
holds small reversible values for nonvisual edits and restores row and mask
focus without invalidating the image. Session transactions pin those roots
through `src/application/atomic.rs`.

`src/engine/tile_history.rs` swaps packed history rows with live RGBA or A8
storage and reports the changed bounds inside each tile. The mask owner
expands those bounds by the feather radius before requesting composition.

`src/engine/replay_damage.rs` tracks touched surface tiles independently of
display updates. `src/engine/replay/writer.rs` queues snapshots and handles
background encoding and append for one segment at a time. The engine captures
dirty tiles and the Session owns publication, sample admission and rollback.
Only the desktop control entry in `src/application/session.rs` can enqueue
an intervening tool selection or brush setting behind an existing pen write.
`src/application/replay.rs` shares ordered checkpoints across both event types.

System glass stays in the existing presentation boundary: `src/configuration.rs`
validates material preferences, `plugins/workbench/preferences.rs` exposes search
controls, `src/desktop/theme.rs` gates translucent workspace colors per native
viewport, and `src/platform/windows/chrome.rs` / `desktop_bridge.rs` negotiate and
cache the documented DWM backdrop. Canvas pixels and plugin algorithms do not own
window materials. See [Interface design](interface-design.md#system-glass).

`src/desktop/diagnostics.rs` publishes cached presentation observations through
the transient Session diagnostic slot. `src/plugins/windows.rs` exposes the same
read-only window-state handler as `workbench.diagnostics` / `workbench.debug`;
`scripts/inspect-workbench.py` collects local reports and correlated renderer PNGs
through the existing authenticated attachment. These observations are excluded
from recorded UI/document state. See [Workbench diagnostics](workbench-diagnostics.md).

The [workspace domain plan](workspace-domains.md#source-ownership-and-dependencies)
maps future Painting/Layout/Video responsibilities onto these existing ownership
boundaries. Suggested new module paths are proposals, not current files; no
source has moved and no video engine is implemented. `src/desktop/workspaces.rs`
now owns the first named-layout library, bounded version-2 persistence, legacy
reading, native/local contact rechecks and Workspace menu. Registered operations
route through `src/plugins/windows.rs`; Session preserves document revisions and
excludes presentation changes from document atomic execution. See
[Named workspace layouts](workspace-layouts.md) for exact behavior and evidence.

`src/engine/adjustments.rs`, `adjustment_editing.rs` and `groups.rs` own optional
shared raster bindings, root-only controller validation and deterministic
per-source graph expansion. `src/plugins/adjustments.rs` owns public binding and
fenced preview schemas/handlers. `plugins/adjustments/panel.rs` owns inspector
controls and cached preview textures. `plugins/adjustments/creation.rs` captures
optional layer bindings in the desktop effect menu and submits one registered
creation action. `src/engine/owner_preview.rs` borrows the
validated candidate plan without copying raw layers. Scoped CJK catalogs live in
`plugins/adjustments/locales/`; default legacy metadata omits bindings. The
[shared adjustment guide](shared-adjustments.md) records limits and open evidence.
`src/application/painting_integration_tests.rs` covers combined shared-tone and
Liquify ownership, previews, stale drafts and grouped Undo.

Liquify's host draft can release its large working set while retaining only
captured intent for failed Apply recovery; the compiled Canvas adapter owns the
explicit Retry Apply/Preview lifecycle. `tests/reference/apply_failure.rs` provides
one-shot output-write failure injection for scalar/grouped desktop fixtures.
Host released-resource/scope tests and feature-owned UI tests verify recovery
without adding a second document publication path.

`src/plugins/liquify_regions.rs` partitions four dirty unions into disjoint
regions; `liquify_steps.rs` retains bounded inline arm records with unchanged JSON
arrays. `src/desktop/preview_image.rs` owns the separately bounded CPU display
cache and exact changed-pixel texture uploads shared by Liquify and adjustment
previews. Feature adapters retain their debounce and source-fence policies;
full composition remains separate.


`src/plugins/liquify.rs` owns captured requests, cost/lock admission, typed cached
multi-owner drafts and shared preview/Apply handlers. `src/plugins/native_liquify.rs`
negotiates the optional DLL table and owns cached handles. Pixel field/sampling
stays in `plugins/painting/src/liquify_field.rs` and `liquify.rs`, with independent
native references. `src/plugins/liquify_history.rs` tracks draft gestures and
serializes background field reconstruction. `plugins/canvas/liquify.rs` owns the
compiled desktop adapter and typed input. `plugins/canvas/liquify_controls.rs`
routes local Undo, Redo and radius changes. `src/engine/owner_affine.rs` shares grouped raw publication
without replacing the affine Repeat recipe. Session, engine, UI and transport
regressions accompany the source integration; [Liquify delivery gates](liquify-design.md)
remain open until verified.

`docs/painting-requirements.md` owns current artist outcomes and acceptance;
`ROADMAP.md` maps delivery scope, while `docs/photoshop-essentials.md` retains
the former comparison backlog. Keep product requirements separate from claims
of implemented or verified behavior in `CHANGELOG.md` and feature guides.

`plugins/painting/src/symmetry.rs` owns fixed-size native dab reflection, while
`raster.rs` shares the existing per-stamp deposits and capped influence cache.
`ToolOptionsSymmetry` is an optional SDK/C-header tail; `src/application/brush_symmetry.rs` supplies scalar intent; Session, configuration
and preset adapters retain old default wire data. `plugins/brush/symmetry_ui.rs`
owns idle controls and `plugins/canvas/symmetry_feedback.rs` owns view-aware guides
and reflected cursor geometry. `symmetry_tests.rs` reuses the padded native loan harness.

`plugins/canvas/brush_adjust.rs` owns the temporary brush drag and its size
readout. The Canvas panel routes mouse and Ink input, `src/ui/keymap.rs`
owns the two hold bindings and the Brush and Tool Options panels show
their current values. Release routes through the shared `brush.set` action.

`application::View` owns the optional horizontal/vertical mirror flags. The workbench registers
both view toggles and the shared painting/view adapter validates desktop/contact scope.
`plugins/canvas/panel.rs` owns forward/inverse screen mapping and texture UVs;
selection, crop, Move and transform overlays reuse those helpers.

`plugins/compositing/src/quantization_cost.rs` owns the opt-in quantization
callback cost matrix. It is a child of the existing test-only histogram cost
module, sharing its allocator and padded-ROI instrumentation; production DLLs
contain neither the probe nor the test allocator.

`src/plugins/quantization_preview.rs` owns direct Threshold/Posterize parameter
adaptation, fenced PNG results and presentation queue requests. It reuses the
shared immutable color loan and native quantization renderer. The compiled
`plugins/native-paint/hsl_panel.rs` cache now also hosts typed quantization drafts
with the shared compositing integer controls; UI objects never cross the DLL ABI.

`plugins/native-paint/src/quantize_math.rs` owns shared pure integer kernels,
independently compiled into both native DLLs. `plugins/compositing/src/quantization.rs`
prepares instruction-indexed kernels; optional callbacks share validated plan/
histogram evaluation. `src/plugins/native_quantization.rs` owns startup negotiation
and native inventory. `src/engine/quantization.rs` owns typed document intent;
prepared color slots, graph compilation and adjustment metadata retain host
ownership. `plugins/compositing/quantization_ui.rs` supplies shared local integer
controls to source and adjustment drafts. Runtime validation remains pending.

`plugins/native-paint/src/quantize.rs` owns direct Threshold cutoff parsing and
Posterize table preparation/pixel lookup. DLL descriptors register their schemas;
Session retains permission, selection, Undo and replay ownership.

`plugins/native-paint/src/grayscale.rs` owns direct weighted-gray parsing and
the exact integer full-strength path. Partial strength calls the shared legacy
filter source; Session retains clipping, permission/history and outcome ownership.

`plugins/native-paint/hsl_panel.rs` now hosts typed HSL, tonal and grayscale draft variants
with one shared cache, guarded scope and Apply/Cancel lifecycle.
`plugins/native-paint/tonal_controls.rs` owns the local percent sliders/numeric
fields, including grayscale default/reset at 100%. All three open actions use `color_preview.rs` queue admission; feature-owned
delivery guards reject stale requests before showing controls. These UI sources
compile into the host and do not cross the C ABI.

`src/plugins/grayscale_preview.rs` owns grayscale parameter/schema adaptation,
native filter-plan construction, fenced PNG results and desktop queue requests.
It delegates immutable staging to the shared color pipeline.

`src/plugins/color_preview.rs` owns the admitted immutable color-preview loan,
bounded private raster, selection mix and final borrowed owner composition.
`hsl_preview.rs` retains its existing HSL schema/PNG adapter; `tonal_preview.rs`
adds the Brightness/Contrast schema and legacy native-plan adapter. The host
orchestrates native callbacks instead of implementing color arithmetic.

`plugins/compositing/src/filter_math.rs` owns the unchanged pure legacy scalar
filter function, independently compiled into both native DLLs.
`plugins/native-paint/src/brightness_contrast.rs` prepares its 256-byte direct-edit
table at command start. Host validation, region/selection loans, tiled history
and outcomes remain in Session/native integration; no pixel math moves into UI.

`src/engine/hsl.rs` owns typed non-destructive HSL intent/schema/validation.
The shared prepared color cache stores HSL records separately from byte tables;
common renderer dispatch carries both domains through composition, bakes and
previews. `plugins/compositing/hsl_ui.rs` owns local controls shared by source and
adjustment panels; public mutations remain `graph.set` and adjustment actions.
The existing node observation module preserves both storage indices when
redirecting a private output. See [HSL editing](hue-saturation.md).

`plugins/native-paint/src/hue_saturation.rs` owns the direct HSL JSON adapter.
It calls `plugins/native-paint/src/hsl_math.rs`, a pure scalar
source module compiled independently into both painting and compositor DLLs.
`plugins/compositing/src/hsl.rs` owns optional HSL plan rendering/observation,
while `src/plugins/native_hsl.rs` owns startup negotiation and capability inventory.
`src/plugins/hsl_preview.rs` owns fenced read-only direct preview orchestration
and the shared PNG/Apply contract. `src/engine/owner_preview.rs` shares immutable
composition between geometry and color overrides while keeping position-lock
admission distinct. Pixel math and selection mixing remain in native DLLs.
`plugins/native-paint/hsl_panel.rs` owns the compiled desktop draft, debounced
private texture, captured-source refresh and Apply/Cancel controls. The shared
Workbench command form hosts that adapter and Canvas consumes only valid draft
textures; neither owns a second writable document.
The same package registers the desktop-only open action. The host queues its
captured scope in `hsl_preview.rs`; the feature UI adapter validates delivery
before opening controls. Localization capture automation uses this registered
entry point rather than hard-coding mouse coordinates.
SDK Rust/C contracts and fixtures describe this native prerequisite; the typed
document integration is implemented in source, pending CI. See [Native HSL](native-hsl.md).
Its DLL contribution declares schemas, pixel access, atomic support and idle-only
admission. The host registry/native dispatcher owns the optional `requires_idle`
contract, and `src/plugins/command_contact.rs` propagates frontend admission
through declared command wrappers. No document or UI types enter the DLL.

`plugins/compositing/src/histogram_plan.rs` owns bounded prepared-plan observations
through an optional SDK tail. It shares grid selection with raw histogram sampling
and instruction evaluation with `masks.rs`; it never allocates an image buffer.
`plugins/compositing/src/histogram_cost.rs` owns the ignored Release callback
probe and test-only thread-local allocation counter, invoked explicitly by CI.
`src/plugins/native_histogram.rs` owns cached negotiation, adapter bounds and
shared complete result/grid validation. Native/host fixtures accompany both
modules. `src/engine/histogram_observation.rs` owns source/actual graph discovery, private
output projection, stable table indices and immutable mask/layer loans.
`src/plugins/histogram.rs` validates explicit node selectors and document/revision
fences. [Node queries](histogram-plan.md) use the shared Session action.

The optional `LevelsApiChannels` SDK tail and C layout fixtures describe native
master/R/G/B preparation. `plugins/compositing/src/levels.rs` owns the fixed-table
algorithm; channel rendering reuses the native three-table evaluator.
`src/plugins/native_levels.rs` owns startup negotiation, cached capabilities and
argument/header validation. Dedicated native/host fixtures accompany the modules.
The [channel contract](channel-levels.md) now feeds typed `LevelsRange` and optional
serialized `LevelsChannels` intent in `src/engine/levels.rs`. Graph compilation,
capability checks and shared prepared plans retain variable-width slot ownership;
source/adjustment UI edits local ranges and dispatches existing shared actions.

`plugins/compositing/src/histogram.rs` owns bounded immutable pixel statistics.
`src/plugins/native_histogram.rs` negotiates/caches its optional ABI and validates
complete results. `src/plugins/histogram.rs` owns the shared read-only action,
source/argument validation and published snapshot schema; document ownership and
recording remain in Session. The manifest registers its generated workflow node.
`plugins/compositing/histogram_ui.rs` owns manual query controls, one shared
bounded snapshot and presentation-only charts reused by Levels/Curves controls.
It dispatches Session actions and never scans pixels.
`plugins/compositing/histogram_nodes_ui.rs` owns cached published graph choices,
stable structural/owner identity checks, image-port selection and scope metadata
validation. It borrows generated owner names through the engine observation helper
and never samples pixels or publishes local editor drafts.

`plugins/compositing/src/curves.rs` owns bounded cold channel-curve interpolation
and the independent optional Curves export. `src/plugins/native_curves.rs`
negotiates/caches that export, validates host arguments and publishes only
successful byte tables and prepared-channel rendering. SDK Rust/C layouts live
in `crates/plugin-api/` with compile-only C/C++ fixtures under `tests/fixtures/`.
`src/engine/curves.rs` owns typed master/channel intent, schema and preparation.
The existing `PreparedLevelsPlan` caches mixed one-table Levels and three-table
Curves intents without changing history ownership. `compositing.curves` registers
source-node defaults/schema. `plugins/compositing/curves_ui.rs` owns shared local
point controls and a bounded native preview cache for nodes/adjustments; custom
aliases retain schema editing. Adjustment
metadata carries an optional strict Curves tail; `src/plugins/adjustments.rs`
merges nested object patches, replaces point arrays and validates provider bounds.
Generated adjustment nodes reuse the prepared renderer; histogram UI reuses the
shared registered query rather than introducing another pixel execution path.

`src/plugins/native_levels.rs` negotiates and caches optional native Levels
preparation, validates host arguments and publishes successful byte tables.
It also admits borrowed prepared-table rendering through the shared renderer.

`src/engine/levels.rs` owns typed five-field Levels intent and cold preparation
through the shared Renderer contract. Derived LUTs are borrowed render inputs,
not serialized intent. `group_editing.rs` installs derived caches with document plans.
`PreparedLevelsPlan` provides a bounded reusable cache with transactional rebuilds
and retained renderer lifetime. `compositing.levels` registers the source-node
schema in its feature manifest. `src/plugins/adjustments.rs` validates provider
contracts and merges nested patches; mixed-stack metadata carries optional Levels
intent and generates native Levels plus Normal Mix/MaskedMix nodes.
`plugins/compositing/levels_ui.rs` owns the shared local-draft Levels controls,
owner-aware labels, grayscale ramps and appearance-derived node height budget.

The repository separates executable source, plugin packages, examples, documentation and local output. Paths that participate in the runtime contract remain stable; documentation and examples are grouped for navigation.

```text
micopi/
├── README.md                 English project overview
├── README.zh.md              Chinese overview
├── README.ja.md              Japanese overview
├── README.ko.md              Korean overview
├── ROADMAP.md               Priorities, milestones and acceptance criteria
├── AGENTS.md                Repository instructions for coding agents
├── Cargo.toml / Cargo.lock   Host package, workspace and locked dependencies
├── src/
│   ├── main.rs              Desktop entry point
│   ├── bin/micopi-cli.rs    CLI and MCP entry point
│   ├── application/         Session, action and pipeline contracts
│   ├── automation/          JSONL, MCP and GUI attachment
│   ├── desktop/             Shared window host, input routing and texture cache
│   ├── engine/              Document, composition, tiled history and replay codec
│   ├── plugins/             Host registry, DLL loader and adapters
│   ├── platform/            Windows input, chrome and file integration
│   ├── ui/                  Commands, shortcuts and workspace models
│   ├── configuration.rs     Validated settings persistence
│   ├── i18n.rs              Embedded English and owner-aware presentation lookup
│   └── i18n_external.rs     Bounded external catalog watcher and snapshots
├── crates/plugin-api/       Independent C ABI SDK and C header
├── plugins/                 Feature UI adapters, manifests and DLL source
├── locales/                 English source and three external UI catalogs
├── assets/                  Runtime assets and upstream notices
├── docs/
│   ├── README.md            Guide index
│   ├── philosophy.md        Product and engineering principles
│   ├── reference/           Machine-readable reference files
│   └── screenshots/         Current captures and a historical archive
├── examples/
│   ├── automation/          Runnable JSONL programs
│   ├── config/              Current settings examples
│   ├── mcp/                 Client connection examples
│   ├── plugins/             Small extension examples
│   └── legacy/              Historical INI examples
├── scripts/                 Build, bootstrap, smoke and repository checks
├── tests/                   ABI/replay fixtures and reference implementations
├── .github/                 CI and contribution templates
├── target/                  Local builds, toolchains and test output [ignored]
├── dist/                    Local release artifacts and licenses [ignored]
└── artworks/                Personal artwork [ignored]
```

## Runtime ownership

`src/plugins/` and root `plugins/` have different jobs. The former is host integration: registration, validation, lifecycle and dispatch. The latter is the installable extension boundary: manifests and independent DLL implementations. Feature UI adapters are source-owned in `plugins/<feature>/panel.rs` and compiled into the desktop host. Shared window lifecycle lives in `src/desktop/windows.rs`; native viewport presentation lives in `src/desktop/native_windows.rs` and topology-preserving group moves in `src/desktop/window_groups.rs`; the unified grip/tab/button row lives in `src/desktop/group_bar.rs`; cross-viewport drag/drop resolution lives in `src/desktop/group_drop.rs`; the document texture cache lives in `src/desktop/document_texture.rs`. This source boundary does not expose egui objects through the native C ABI. See [Plugin Windows](plugin-windows.md). Keep new pixel algorithms in the appropriate plugin, while the host retains document and history ownership.

The `engine` directory contains shared document structures and the image graph model. The legacy GDI UI under `src/platform/windows/` remains a regression reference. It is not the production desktop entry point; moving it requires its own measured refactor, not a cosmetic directory change.

`src/plugins/packages.rs` owns package metadata validation, lifecycle inventory, contribution ownership and dependency planning. Loaded packages declare optional external language files in their manifests; `src/i18n_external.rs` merges those owner-scoped files with host catalogs and profile overrides. Only English is compiled into the executable. See [Plugin System](plugin-system.md) and [Localization](localization.md).

## Document execution modules

`src/plugins/layer_arrangement.rs` owns cold arrangement planning and dispatch, including signed center/equal-gap layout. It reuses native bounds/integer samplers and engine owner-history groups; `plugins/layers/arrangement.rs` owns the feature UI. Shared action schemas, revision guards and replay context remain in `src/application/`.

| Path | Responsibility |
| --- | --- |
| `src/application/session.rs` | Single document owner, validation and execution boundaries |
| `src/application/actions.rs`, `src/application/result_revision_tests.rs`, `scripts/smoke-result-revisions.py` | Explicit Session-owned result-revision publication, optimistic guards, opaque producer values and nested historical-report verification |
| `src/plugins/command_contact.rs`, `src/desktop/commands.rs`, `plugins/workbench/command_panel.rs`, `plugins/layers/contact_admission_ui_tests.rs` | Desktop-only private command cache, window-free declared-reference analysis, parameter/view draft fencing and behavioral input-continuity coverage; see [Command Contact Admission](command-contact-admission.md) |
| `src/application/atomic.rs` | Shared-tile rollback checkpoints and atomic action capability checks |
| `src/application/replay.rs` | Recording boundaries, project persistence and replay actions |
| `src/application/presentation_captures.rs` | Session-scoped capture IDs and bounded pending/recent diagnostics, separate from document and recorded UI state |
| `src/desktop/capture.rs`, `src/desktop/capture_tests.rs` | Root Screenshot token matching, acknowledged FIFOs, preview isolation and presentation-only regression checks |
| `src/desktop/native_windows.rs`, `src/desktop/capture_writer.rs` | Native framebuffer readback, scoped request ownership, bounded lazy background PNG encoding and atomic file publication |
| `scripts/capture_checks.py`, `scripts/smoke-captures.py` | Attached-process request polling, decoded PNG/client-rectangle checks and explicit unavailable/file-error verification |
| `src/engine/document.rs` | Pixels, composition and copy-on-write undo tiles |
| `src/engine/raster_masks.rs`, `src/engine/raster_mask_editing.rs` | Bounded stable-ID mask metadata, raw uniform/dense A8 storage, contact leases and independent byte-tile history |
| `src/engine/raster_mask_project.rs` | MICOPI04 byte-plane directory, strict payload validation and cold uniform canonicalization |
| `src/engine/mask_composition.rs`, `src/engine/mask_composition_tests.rs`, `src/engine/mask_graph_tests.rs` | Generated layer/group coverage gates, cached descriptors, typed ports and exact composition/budget checks |
| `src/engine/mask_effects.rs`, `src/engine/mask_effects_tests.rs` | Separate effective-A8 caches, exact feather influence damage and cold capacity preparation |
| `src/engine/mask_apply.rs` | Staged raster-owner raw-alpha mask baking with retained filters/opacity and shared Undo |
| `src/engine/mask_owner_editing.rs`, `src/engine/layer_editing.rs` | Cold single-raster owner-mask candidate planning, source copy/removal, target mapping and compound structural history |
| `src/plugins/layers.rs`, `src/application/mask_owner_editing_tests.rs`, `plugins/layers/owner_structure_ui_tests.rs`, `scripts/smoke-mask-owners.py` | Shared owner copy/delete dispatch, guaranteed result IDs, idle UI admission and ownership/rollback/transport regressions |
| `src/plugins/raster_masks.rs` | Eleven mask action schemas/handlers, metadata state, bounded raw snapshots and guaranteed workflow results |
| `src/plugins/tools.rs`, `src/plugins/native_mask_tools_tests.rs` | Cached typed A8 contact routing, capability admission and scoped cross-domain loan checks |
| `plugins/compositing/src/mask_effects.rs`, `src/plugins/native_mask_effects_tests.rs` | Independent native density/feather/inversion kernel, instance/reserve ABI and lifecycle negotiation |
| `plugins/layers/masks.rs` | Compiled raw grayscale thumbnails, painting-target feedback and revision-guarded property drafts |
| `src/engine/mask_boundary.rs`, `src/application/mask_boundary.rs` | Remaining rejection guards for mask-unaware structural, geometric, merge and transfer edits |
| `src/engine/raster_mask_tests.rs`, `src/application/raster_mask_tests.rs` | Raw storage/history/project regressions, target boundaries and Session rollback/persistence checks |
| `src/application/raster_mask_workflow_tests.rs`, `src/application/raster_mask_failure_tests.rs`, `scripts/smoke-mask-editing.py` | Dynamic schema/result binding, mask-edit rollback, retained raw-alpha semantics and transport/UI checks |
| `src/engine/canvas_editing.rs` | Staged geometry, shared transform validation/publication and borrowed-source preview composition |
| `src/engine/transform.rs`, `src/engine/owner_affine.rs`, `src/engine/owner_affine_tests.rs` | Strict fixed-size captured owner recipes, exact pair revalidation and grouped raw/recipe history with legacy wire compatibility |
| `src/engine/owner_preview.rs`, `src/engine/owner_preview_tests.rs` | Borrowed-source owner composition, temporary effective overrides and separate bounded preview costs |
| `src/plugins/owner_affine.rs`, `src/application/owner_affine_tests.rs` | Explicit transform selectors, native union bounds, one-matrix staging, shared contact admission and exact-scope repeat |
| `src/plugins/owner_movement.rs`, `src/engine/owner_movement.rs`, `src/application/owner_movement_tests.rs`, `scripts/smoke-owner-movement.py` | Whole-domain integer destination/source admission, borrowed one-owner native staging, raw-only compound history and cross-client reference/rollback checks |
| `plugins/canvas/movement.rs`, `plugins/canvas/movement_mask_ui_tests.rs` | Contact-safe masked outline gestures, stable destination capture, localized owner/link feedback and actual mouse/pen/nudge regressions |
| `src/engine/layer_links.rs`, `src/plugins/layer_links.rs`, `src/plugins/linked_movement.rs` | Strict persistent raster relationships, structural projection, shared action/state contracts and explicit-set staging/grouped history |
| `plugins/layers/links.rs`, `plugins/canvas/linked_movement_ui_tests.rs`, `src/application/linked_movement_tests.rs` | Link controls, captured linked Move/nudge targets, active-only painting and shared input/workflow/rollback/persistence regressions |
| `plugins/painting/src/stroke.rs`, `plugins/painting/src/stroke_tests.rs` | Sparse capped stroke influence, live original-based RGBA/A8 recomposition, independent numeric oracles and bounded native cost/reuse probes |
| `src/application/brush_tip.rs`, `src/plugins/brush_tip.rs`, `src/application/brush_tip_tests.rs` | Scalar tip intent/defaults, capability-checked angle commands and shared parameter/contact/preset/history/outcome regressions |
| `src/application/pressure_curve.rs`, `crates/plugin-api/src/pressure.rs`, `plugins/brush/pressure_ui.rs` | Validated pressure points, shared monotone evaluator and cached pressure graph with a cancelable drag |
| `src/plugins/brush_preview.rs`, `plugins/painting/src/stroke_preview.rs`, `plugins/brush/stroke_cards.rs` | Immutable stroke preview requests, optional native callback, isolated pressure sweeps and the bounded desktop preview queue |
| `plugins/painting/src/tip.rs`, `plugins/painting/src/tip_tests.rs` | Cached fixed-angle native ellipse/rectangle geometry, conservative regions/row culling, independent references and bounded synthetic contact probes |
| `plugins/brush/tip_geometry.rs`, `plugins/brush/tip_ui_tests.rs`, `plugins/canvas/brush_tip_cursor_tests.rs`, `scripts/smoke-brush-tips.py` | Cached nominal contours, actual Brush/Canvas controls and five-case JSONL/MCP/project/DLL-free replay references |
| `src/engine/origin_loans.rs`, `src/plugins/native.rs`, `src/plugins/native_origin_tools_tests.rs` | No-copy Undo-original views, scoped target/lock/lease admission and additive SDK origin/option negotiation |
| `src/application/brush_opacity_tests.rs`, `src/application/stroke_opacity_tests.rs`, `plugins/brush/opacity_ui_tests.rs`, `plugins/workbench/brush_opacity_settings_tests.rs`, `scripts/smoke-stroke-opacity.py` | Shared Flow/mode defaults, persistence, pressure/selection/history/rollback contracts, actual Brush/Settings UI and transport references |
| `src/configuration/brush_presets.rs`, `src/configuration/brush_presets_tests.rs` | Strict versioned scalar preset records/library/bundles, raw parameter validation, canonical encoding and settings storage regressions |
| `src/application/brush_presets.rs`, `src/plugins/brush_presets.rs` | Session profile cache/token, exact provider admission, seven shared preset actions, file-effect boundaries and public state |
| `plugins/brush/tool_recall.rs`, `src/plugins/painting.rs` | Desktop Brush and Eraser memory, shared complete tool selection and preserved color swatches |
| `plugins/brush/presets.rs`, `plugins/brush/presets_ui_tests.rs`, `src/application/brush_presets_tests.rs`, `scripts/smoke-brush-presets.py` | Compiled searchable user library, cache synchronization, Session/contact/provider/rollback and bounded CLI/MCP reference regressions |
| `plugins/painting/src/a8_sampler.rs`, `src/plugins/native_a8_sampler_tests.rs` | Optional borrowed dense/uniform A8 reframe/permutation/sampling ABI, native validation and host negotiation checks |
| `plugins/painting/src/a8_affine.rs`, `plugins/painting/src/a8_affine_tests.rs`, `src/plugins/native_a8_affine_tests.rs` | Independent raw-A8 affine sampler and optional neutral-support bounds, pure descriptor validation, explicit exterior bytes and cached borrowed dispatch |
| `src/application/canvas_geometry.rs`, `src/application/image_size.rs` | Shared frame/unit plans, separate raster/selection/raw-A8 costs, contact state and sampler capability |
| `src/plugins/mask_geometry.rs` | Cached borrowed native A8 staging, complete ordered mask bundles and idle geometry admission |
| `src/engine/mask_geometry.rs`, `src/engine/mask_geometry_tests.rs` | Atomic all-plane Canvas publication, semantic sample equality, Undo/Redo and effect/lease/replay invalidation |
| `src/application/mask_canvas_geometry_tests.rs`, `scripts/smoke-mask-geometry.py` | Independent all-plane references, dynamic plans, rollback/history/persistence/replay and cross-client geometry verification |
| `plugins/canvas/geometry_mask_ui_tests.rs`, `plugins/canvas/geometry_contact_ui_tests.rs`, `plugins/canvas/image_size_mask_ui_tests.rs`, `src/desktop/canvas_geometry_command_tests.rs` | Four-language geometry footer/cost presentation, modal/command contact ownership and guarded Apply regressions |
| `src/engine/layer_merge.rs` | Compositor-backed layer consolidation and structural buffer ownership |
| `src/engine/group_merge.rs`, `src/application/group_merge_tests.rs`, `scripts/smoke-group-merge.py` | Staged subtree/visible-group baking, retained hidden branches and shared action/history/replay verification |
| `src/engine/selected_merge.rs`, `src/plugins/selected_merge.rs` | Pure explicit-target/LCA projection plans, staged selected-only baking, shared merge dispatch and bounded presentation requests |
| `plugins/layers/merge_selected.rs` | Compiled nonmodal selected-merge review, captured-target/revision guards and shared plan/execute controls |
| `src/application/selected_merge_tests.rs`, `scripts/smoke-selected-merge.py` | Selected-only pixels, retained buffer/filter identities, graph budgets, contacts, history/rollback and cross-client replay verification |
| `plugins/compositing/src/blends.rs`, `plugins/compositing/src/blend_tests.rs` | Independent extended color equations, exact rounding and native/reference compatibility checks |
| `src/engine/blend_modes.rs`, `src/desktop/blend_modes.rs`, `src/application/blend_mode_tests.rs`, `scripts/smoke-blend-modes.py` | Shared renderer-capability preflight, bounded family menus and cross-client blend/history/replay checks |
| `src/engine/mix.rs`, `plugins/compositing/src/mix_tests.rs`, `src/application/pass_through_tests.rs`, `scripts/smoke-pass-through.py` | Backdrop-mix capability preflight, native interpolation references and Pass Through policy/history/transport verification |
| `src/application/layer_query.rs`, `src/application/layer_organization_tests.rs` | Read-only layer discovery, organization schema and lock/label/history/replay contracts |
| `src/engine/layer_selection.rs`, `src/plugins/layer_batch.rs` | Sparse stable-ID layer selection, bounded history grouping and explicit shared-handler batch execution |
| `src/engine/groups.rs`, `src/engine/group_editing.rs`, `src/plugins/groups.rs` | Versioned group trees, cached isolated composition/visibility, buffer-preserving hierarchy edits and shared public commands |
| `src/engine/adjustments.rs`, `src/engine/adjustment_editing.rs`, `src/engine/adjustment_tests.rs` | Bounded non-raster records, v3 allocator floors, affect-below metadata edits, owned-mask history and structural/compatibility regressions |
| `src/plugins/adjustments.rs`, `plugins/adjustments/manifest.json`, `plugins/adjustments/panel.rs` | Registered Filter alias/schema admission, shared action/state contracts and compiled inspection drafts separate from raster painting |
| `plugins/layers/groups.rs`, `plugins/compositing/groups_view.rs` | Compiled hierarchy/property inspection and the actual-composition node view |
| `plugins/layers/reorder.rs`, `plugins/layers/drop_plan.rs`, `plugins/layers/reorder_tests.rs` | Layer drag feedback, ID-only sibling placement, revision-checked group moves and desktop interaction tests |
| `src/engine/document.rs`, `src/engine/raster_mask_editing.rs`, `src/engine/mask_group_editing.rs`, `src/engine/mask_group_editing_tests.rs`, `src/application/mask_group_delete_tests.rs` | Shared immutable multi-plane structural history, consumed-owner staging, original-order result IDs and subtree deletion/rollback/persistence regressions |
| `src/application/group_tests.rs`, `scripts/smoke-groups.py` | Group composition, structural/history/persistence contracts and cross-transport parity |
| `src/application/mask_group_editing_tests.rs`, `plugins/layers/group_structure_ui_tests.rs`, `scripts/smoke-mask-groups.py`, `examples/automation/mask-groups.jsonl` | Mask-bearing group creation/movement admission, mapped-opacity/reference and unchanged-A8/history/contact/result/persistence contracts |
| `src/engine/mask_group_duplicate_tests.rs`, `src/application/mask_group_duplicate_tests.rs`, `plugins/layers/group_duplicate_ui_tests.rs`, `scripts/smoke-mask-group-duplicate.py` | Staged copied-owner storage, independent samples, ordered fresh IDs, explicit targets/selection, compound Undo/rollback and UI/transport/outcome regressions |
| `src/application/layer_batch_tests.rs`, `scripts/smoke-layer-batch.py` | Batch selection, atomic/history/persistence contracts and transport parity |
| `plugins/layers/panel.rs` | Compiled layer properties, metadata-based filter cache, markers, names and responsive rows |
| `plugins/layers/search.rs`, `plugins/layers/search_tests.rs` | Direct raster match selection, group context, UTF-8 input limits and desktop interaction checks |
| `plugins/layers/text_focus.rs`, `plugins/layers/text_focus_tests.rs` | Docked and detached search and rename focus, IME handling, external rename guards and keyboard regressions |
| `plugins/layers/painted_pixels.rs`, `plugins/layers/painted_pixel_tests.rs`, `src/application/selection_alpha_tests.rs` | Stable thumbnail gestures, multi-source alpha menus, contact admission and verified soft selection outcomes |
| `src/engine/selection.rs` | Immutable coverage storage, bounded encoding and shared selection snapshots |
| `src/application/movement_preferences.rs`, `src/application/movement_tests.rs` | Validated move targets/steps, public state and shared history/replay regressions |
| `src/engine/homography.rs`, `src/application/perspective_tests.rs` | Finite convex quad geometry, horizon validation and projective action/history/persistence contracts |
| `src/application/output_size.rs`, `src/application/export_tests.rs` | Pure output-unit/aspect planning and shared export/history/transport contracts |
| `src/application/units.rs`, `src/application/creation.rs`, `src/application/physical_creation_tests.rs` | Shared bounded physical-unit conversion, creation plans without raster allocation and lifecycle/persistence regressions |
| `src/application/image_size.rs`, `src/application/physical_resample_tests.rs` | Unit-aware all-layer/selection-coverage sizing plans, source-dependent limits and atomic resampling/replay contracts |
| `plugins/canvas/image_size.rs` | Compiled physical Image Size draft, density/revision guards, shared planning and responsive controls |
| `src/plugins/export.rs` | Borrowed composed-frame sampling, preview/file orchestration and compact artifact context |
| `plugins/canvas/export.rs` | Compiled export draft, explicit cached preview, source guards and responsive controls |
| `src/application/png_io.rs`, `src/application/png_density_tests.rs` | Bounded PNG scanning, shared density encoding, legacy-byte and persistence/transport regressions |
| `src/application/geometry_density_tests.rs` | Density axis semantics under document geometry and structural undo |
| `src/engine/document_info.rs`, `src/application/document_setup_tests.rs` | Bounded physical metadata, legacy omission and setup/history/replay contracts |
| `src/configuration/canvas.rs` | Validated central new-canvas defaults and artist preset collections |
| `plugins/canvas/new_document.rs` | Compiled preset dialog, revision-guarded creation, sizing and cancellation regressions |
| `src/engine/transform.rs`, `src/application/transform_repeat_tests.rs` | Bounded document-owned repeat recipes, persistence validation and repeat/copy history/replay contracts |
| `src/application/skew_tests.rs` | Local shear order, coefficient bounds and native action/history/rollback contracts |
| `src/plugins/affine.rs`, `src/application/affine_tests.rs` | Shared affine plans, staged outputs, borrowed-source preview composition and action/history/replay contracts |
| `plugins/painting/src/projective.rs` | Optional homography sampling export, independent references, rejection fixtures and kernel measurements |
| `plugins/painting/src/affine.rs` | Allocation-free inverse affine sampling with transparent edges and independent references |
| `plugins/canvas/transform_perspective.rs`, `plugins/canvas/transform_perspective_tests.rs` | Compiled four-corner controls, provisional gestures, affine-frame conversion and viewport checks |
| `plugins/canvas/transform.rs`, `plugins/canvas/transform_tests.rs` | Reversible numeric/handle drafts, idle textures, source guards and UI regressions |
| `src/plugins/movement.rs` | Atomic movement orchestration, resolved targets, staged selection coverage/pixels and compact context |
| `plugins/painting/src/movement.rs` | Allocation-free integer layer/selected-pixel/mask kernels and native references |
| `plugins/canvas/movement.rs` | Cached outline drag, source guards, cancellation and Tool Options adapter |
| `src/application/selection_sampling.rs` | Configured selection defaults, session control overrides and compact public state |
| `src/plugins/layer_transfer.rs` | Selection-to-layer orchestration through native extraction/placement and one host-owned undo entry |
| `src/platform/clipboard/` | Bounded PNG/DIB image codecs, desktop resource adapter and Win32 memory/window ownership |
| `src/plugins/system_clipboard.rs` | Explicit system transfers, verified origin hints, public state and external-effect audit context |
| `src/plugins/resample.rs` | Image dimensions/aspect validation and staged all-layer/selection-coverage resampling publication |
| `plugins/painting/src/resample.rs` | Rational pixel-center nearest/bilinear sampling and bounded axis plans |
| `plugins/painting/src/resample/area.rs` | Exact shrinking footprints, per-axis linear enlargement and bounded streaming premultiplied sums |
| `plugins/canvas/geometry.rs` | Compiled framing, crop and aspect-locked image sizing dialogs |
| `plugins/canvas/trim.rs` | Compiled trim controls, revision guards and parameter-cached read-only bounds preview |
| `src/plugins/trim.rs` | Shared trim options, result metadata and all-layer frame publication |
| `plugins/painting/src/trim.rs` | Allocation-free alpha/corner bounds, also reused for raw-layer transform handles |
| `src/plugins/geometry.rs` | Shared exact-geometry orchestration, staged selection coverage/layers and lock/selection guards |
| `plugins/painting/src/geometry.rs` | Allocation-free tiled orthogonal pixel and coverage permutations |
| `src/engine/canvas_editing.rs` | Dimensioned framing/geometry publication and shared-buffer structural history |
| `src/plugins/clipboard.rs` | Bounded Session clipboard ownership, transfer actions and public summaries |
| `plugins/painting/src/selection/transfer.rs` | Allocation-free native extraction and clipped placement kernels |
| `plugins/painting/src/selection/alpha.rs` | Read-only raw layer alpha unions and combination with existing soft selection coverage |
| `src/plugins/selection.rs` | Selection schema dispatch, history publication and DLL geometry calls |
| `plugins/painting/src/selection.rs` | Typed geometry and premultiplied selection blending kernels |
| `plugins/painting/src/selection/edges.rs` | Exact disk morphology, fixed-point feather/smoothing and independent references |
| `plugins/painting/src/selection/color.rs` | Immutable color sampling, connected selection and exact Grow/Similar palette kernels |
| `plugins/canvas/selection.rs`, `selection_preview_tests.rs` | Selection contours, coverage tint, status controls and the single-job desktop preview worker |
| `plugins/canvas/selection_gesture.rs` | Bounded marquee/lasso previews and single-action completion adapters |
| `src/engine/linked_graph.rs` | Validated layer-stack topology, per-layer filter branches and metadata-only synchronization |
| `src/engine/replay.rs` | Journal storage, compressed tile/metadata encoding and integrity verification |
| `src/engine/replay/masks.rs`, `src/engine/replay/mask_tests.rs` | Separate A8 byte-cell deltas/references, verified restoration, legacy hashes and failure/persistence regressions |
| `plugins/replay/panel.rs` | Read-only time-lapse presentation |
| `plugins/replay/manifest.json` | Public action/state registration for automation and workflow nodes |

The host owns transaction and verification rules. Plugins own drawing and processing algorithms; transports and the desktop dispatch through the same Session. See [Atomic Operations](atomic-operations.md) and [Verified Replay](replay.md) for the contracts.

## Tests and local output

Native A8 prerequisites live in the existing SDK/header, `plugins/painting/src/raster.rs` and `plugins/compositing/src/masks.rs`. `src/plugins/native_masks_tests.rs` checks negotiation and dispatch; `tests/fixtures/native-layout.c`, `scripts/check-native-abi.py` and `scripts/smoke-native-masks.py` check C/C++ layouts and actual DLL behavior. The document byte-plane/history/project/replay foundation is specified in [Raster Mask Storage](raster-mask-storage.md). The [Raster Mask Editing](raster-mask-editing.md) subset adds registered commands/state, typed pressure/stabilized painting, cached native density/feather, raw snapshots, raster-owner Apply and compiled thumbnail/property controls. [Document-wide geometry](mask-canvas-geometry.md) stages every raw plane alongside RGBA and pixel selections with separate budgets and shared history/outcomes. Plain [single-layer owner copy/delete](mask-owner-editing.md) stages owner metadata and chosen source buffers with one compound history edit. [Owner-preserving group creation/movement](mask-group-editing.md) validates both source and candidate storage/capabilities, publishes only hierarchy/permutation changes and preserves raw planes and targets. [Subtree deletion](mask-group-delete.md) removes both descendant owner kinds with shared immutable multi-plane history, explicit fallbacks and guaranteed result arrays. [Subtree duplication](mask-group-duplicate.md) copies complete descendant ownership under fresh IDs with independent raw buffers, mapped targets/selection and the same compound history foundation. Owner geometry, ungrouping a folder with its own mask, batches, merge and transfer integration remain planned in [Raster Masks Design](raster-masks-design.md); the full mask roadmap item stays unchecked.

Compositor effect tests and reusable-capacity benchmarks live beside `plugins/compositing/src/mask_effects.rs`; engine cache/apply tests, Session workflow/failure tests and compiled Layers tests retain their own scopes. `scripts/smoke-mask-editing.py` exercises the public routes. These file locations describe ownership and available checks; they do not imply that a pending suite, GUI capture or physical tablet validation has passed.

Unit tests stay near their implementation. Shared support lives under `tests/reference/`, ABI rejection fixtures under `tests/fixtures/native-incompatible/`, and historical recording fixtures under `tests/fixtures/replay/`. Keep each binary fixture with its provenance and expected hashes. See [Development](development.md) for commands and `tests/README.md` for shared support.

Capture fixtures exercise asynchronous presentation and file publication independently of the document journal. `scripts/capture_checks.py` is shared by the dedicated capture and localization smokes; it correlates request IDs and checks physical client dimensions instead of accepting an old file's presence. See [Capture Requests](capture-requests.md) for its lifecycle and bounds. These PNGs are presentation artifacts rather than verified document outcome tiles.

Generated smoke captures, extracted packages, benchmarks and artwork from examples belong under ignored `target/test-output/` or `target/example-output/`. Only reviewed screenshots are promoted to `docs/screenshots/`; portable deliverables stay under ignored `dist/`.

CI portable staging belongs to `scripts/package-ci.py`. It reuses verified MSVC release outputs, includes app-local CRT files and records build identity. `scripts/package.py` owns the archive whitelist, plugin catalog admission and virtual documentation links. `scripts/smoke-portable.py` validates the extracted deliverable independently of checkout plugin discovery. The final main-only steps in `.github/workflows/ci.yml` upload ZIP/checksum artifacts from ignored `target/artifacts/` after all verification succeeds. See [automatic main builds](development.md#automatic-main-builds) for downloads and retention.

`scripts/package-website.py` prepares an offline [website development bundle](development.md#website-development-bundle) from the tested ZIP, sidecar and full commit. `scripts/test-package.py` covers the catalogue handoff and rejection paths. The Next.js sites, release receiver and publication credentials are managed separately from the desktop repository.

`scripts/collect-licenses.py` owns locked, offline notice staging; `scripts/licenses/` contains reviewed upstream legal-text supplements and their provenance pins. `scripts/test-collect-licenses.py` covers archive validation, declared coverage, staging rollback and package admission; `scripts/test-package.py` checks relative links against the files actually distributed. Generated dependency notices and `LICENSES.json` belong in the ignored portable staging tree, not alongside the source supplements. The full collection contract is `scripts/licenses/README.md` in the source checkout.

## Documentation and screenshots

English technical guides live directly under `docs/`, with an index in `docs/README.md`. Translated root READMEs summarize the same capabilities and link to the English technical contracts. Current screenshots use stable, descriptive filenames. Older captures are retained under `docs/screenshots/archive/` and are not used to represent the current workbench.

Runtime assets belong in `assets/`; documentation screenshots do not. Avoid placing personal artwork, test output or raw captures in either directory. Promote only selected, reviewed captures from `target/test-output/` into documentation.

## Version-control boundaries

Track source, manifests, translation catalogs, SDK headers, reference examples, selected screenshots, notices and `Cargo.lock`. Ignore compiled executables/DLLs, all Cargo target directories, downloaded toolchains, release archives, session endpoints, personal settings, editor state and artwork.

The repository uses `main` as the baseline branch. Follow the maintainer's requested workflow: current maintainer-directed agent work commits coherent changes directly to `main`; external contributions normally use focused branches. Annotate reviewed release versions with `vX.Y.Z`. Keep the existing release version when a change only organizes documentation. Never manufacture historical commits for versions that were not previously recorded. Agent-specific instructions live in [AGENTS.md](../AGENTS.md).

Run `python scripts/check-repository.py` after moving documentation or examples. Run the relevant build and smoke checks when executable paths, runtime contracts or source behavior change. See [Contributing](../CONTRIBUTING.md) for the Git workflow.

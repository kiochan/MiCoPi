# Architecture

The desktop entry point and CLI share `application::Session`, the sole owner of mutable document state. Presentation does not maintain a second writable canvas.

```mermaid
flowchart TD
    GUI[egui workbench] --> A[Action or typed Pointer]
    CLI[JSONL] --> A
    MCP[MCP stdio / GUI attachment] --> A
    GRAPH[Plugin workflow graph] --> P[Pipeline compiler]
    P --> A
    REG[Plugin manifests and DLL descriptors] --> S[Session validation and dispatch]
    A --> S
    S --> DLL[Native actions / typed tools / compositor]
    DLL --> D[Document and tiled history]
    D --> O[Partial texture / PNG / Project]
```

## Boundaries

The [workspace domain decomposition](workspace-domains.md) separates a proposed
Painting/Layout/Video shell from document ownership, versioned asset publication
and optional media workers. Text and video domains remain planned. The first
[named-layout increment](workspace-layouts.md) reuses
the desktop dock/window boundary; the existing Session and painting-first scope
remain authoritative.

| Module | Responsibility |
| --- | --- |
| application | Session, actions, validation, revision, events, pipeline and workflow compilation |
| src/plugins | Atomic contribution registration, DLL loading, host handlers and tool routing |
| plugins | Independently compiled algorithms, presets, actions, state and panel definitions |
| automation | JSONL, MCP and local GUI request transport |
| engine | Pixel layers, image DAG, dirty rectangles and tiled history |
| configuration | Window-free settings validation and atomic persistence |
| i18n / locales | Embedded English, external catalog snapshots and owner-scoped plugin translations |
| desktop | egui presentation, coordinates, caches, dock state and dialogs |
| platform | Windows Ink, DWM, file replacement and native integration |

The default desktop feature uses eframe Glow, egui_dock and egui-snarl. No WebView, wgpu or scripting engine is required. A headless build excludes desktop/OpenGL dependencies and does not create a window or graphics context. The retained GDI frontend is a regression reference, not an alternate production execution core.

## Execution and concurrency

Actions carry an ID, JSON arguments and optional expected revision. Session validates schemas and native constraints before dispatch. Macros expand into existing actions. Workflow graphs compile into `pipeline.run`, using typed result references and explicit ordering edges. Runtime failures preserve earlier completed work and report partial completion.

Built-in state-bearing results publish their existing top-level Session revision after outcome recording, matching the outer response for optimistic follow-up actions. Explicit operation ownership preserves native/provider/settings values and historical nested reports; compact payloads gain no new fields. Contact samples and existing revision rules remain unchanged. See [Action Results](action-results.md).

GUI request transport parses and queues on worker threads; the GUI thread executes mutations against its Session. Requests do not call DLLs from transport threads. External pointer streams survive loss of GUI focus. Long-running actions occupy the Session thread; independent headless sessions suit offline batch work.

Read-only queries cannot mutate document pixels or dispatch mutating actions. They do not finish strokes or increment revision. A bounded event buffer retains the most recent 512 action/pointer events for diagnostics, not persistent event sourcing. A separate append-only outcome journal records document mutations, raw pen samples and changed tiles with a SHA-256 chain. Playback applies verified results without executing plugins or external effects.

## Painting and performance

Layers are contiguous `Vec<u32>` buffers in straight-alpha `0xAARRGGBB`. The painting DLL uses the typed tool ABI for pressure, stabilization, interpolation and rasterization. Ordinary MOVE input does not serialize JSON, look up the tool registry, create instances or copy entire regions.

Default Flow 1 / Dab mode retains that exact raster path. Opt-in [stroke opacity](stroke-opacity.md) accumulates sparse native `u16` influence and recomposes each live dirty region against immutable originals borrowed from the existing 64×64 Undo tiles. Complete SDK 1.3 origin/options tails are negotiated at DOWN; scoped original/current loans have matching coordinates, disjoint storage and no additional copy. First touches still capture normal Undo tiles and can allocate bounded coverage tiles. The host retains history, locks and rollback; the DLL retains accumulation arithmetic. No JSON, options reconfiguration or whole-image snapshot is added to typed MOVE.

Raster-mask contacts use separate A8 loans and a document-owned slot/epoch lease, resolved with tool options at DOWN. The same native Brush/Eraser state machine handles desktop pointers and `canvas.stroke`; layer pixel/transparency locks do not lock the separate mask plane. Density/feather produce bounded derived coverage without changing raw byte history. Known uniform coverage and native capacity reservation avoid a full feather pass merely to begin a contact. See [Raster mask editing](raster-mask-editing.md) for arithmetic, cache bounds and remaining editing limits.

The host snapshots a touched 64×64 tile once per stroke; history has a 64 MiB budget. The compositor receives a dirty region and a typed topology, rather than one DLL call or full-size allocation per node. Default normal-layer rendering retains its existing fast path. Metadata history caches its accounting size to avoid serializing workflow JSON per brush point.

Document display updates return dirty rectangles. Plain and native stacks
coalesce nearby marks into at most eight regions. The native path prepares
layer and mask descriptors once and publishes updates only after all regions
succeed. Desktop uploads partial textures, shares document textures with the
navigator, reuses color-wheel/thumbnail/input buffers and repaints on demand.
The CPU performs painting and compositing. The GPU presents the UI and textures.

The desktop reads DPI once per Windows Ink batch and skips copying promoted
mouse events during normal pen contacts. Typed Move samples update pressure
and contact state directly. Tool feedback flags request foreground or view
synchronization as needed. Texture size checks remain at contact boundaries
and full Session refreshes. Layer and mask rows retain interaction outside
the scroll viewport while only visible thumbnails sample their pixels.

Free Transform keeps provisional parameters in the compiled Canvas UI adapter. Read-only geometry plans expose raw content bounds, pivots and matrices; desktop-only preview requests preserve document state/revision. Idle previews invoke the shared native sampler against immutable source buffers and borrow untouched layer descriptors for the existing compositor. They do not clone source layers, publish document outcomes or replace the committed canvas texture. Apply dispatches the same atomic action used by workflows, MCP and headless clients. A bounded optional document recipe remembers the resolved numerator matrix, optional homogeneous denominator row and target/method for repeat and copy-repeat, with history, project and outcome replay ownership in the host; changed canvas geometry invalidates it. See [Free Transform](canvas-editing.md#free-transform).

The separate [raw-A8 affine sampler](native-a8-affine.md) is a borrowed-input,
caller-owned-output native primitive with an optional neutral-support bounds
tail. It does not publish document edits itself; [owner/linked Free
Transform](owner-affine.md) supplies explicit scope, bounded staging, validation,
grouped history and exact-ID recipes through the shared action boundary.

The internal selection container stores full-canvas 8-bit coverage in immutable shared buffers. No active mask means unrestricted editing; an active all-zero mask selects nothing. Composition/history clones share coverage and its cached encoding. Compression runs only when constructing a changed mask, not while cloning a pointer-event snapshot. Current and previous masks follow canvas crop/resize and undo. Each mask is bounded to 4096 pixels per side and 128 KiB of compressed data; metadata uses cached lowercase hexadecimal Deflate bytes. Decoding checks the exact output length, complete stream termination, absence of trailing data and document dimensions. Project saves reject metadata above the reader's 1 MiB limit before replacing a file. Native geometry, typed tool clipping and cold action blending now use independent DLL kernels; see [Selections](selections.md) for commands and desktop gestures, color-selection commands and [Session clipboard](clipboard.md) transfers.

Desktop Sessions also own a cold external clipboard adapter bound to the root window/UI thread. Windows copy/cut/paste uses bounded PNG/DIB codecs and the same native pixel transfer kernels as internal transfers. Explicit system mutations take local recovery checkpoints but are excluded from atomic document groups; rollback cannot undo a successful OS write. Clipboard data stays outside document/project metadata, and replay records compact transfer context plus document outcomes without invoking the adapter. See [Clipboard](clipboard.md) for limits and the still-open native interoperability gate.

[Shared targeted adjustments](shared-adjustments.md) reuse stable non-raster
controllers with optional legacy-omitted raster bindings. Targeted controllers
apply in controller-ID order after each bound source's filters and before owner
mask/opacity/group blending, with their own opacity/mask mixed per source. They
are skipped at their stack row; an empty binding is inert. Controllers stay at
root in the first contract, while targets can cross groups. Immutable candidate
plan previews borrow current raw owners and share native kernels; Apply remains
one Session metadata edit/outcome. The new integration's runtime/artist evidence
is pending.

## Persistence and presentation

Selection changes, names, locks, row colors, links, resolution, workflow edits
and Repeat's stored transform can use a narrow history entry. Each swap
exchanges the changed values, row selection and paint target without touching
the compiled image, pending pixel or display regions, or a render failure.
These edits still publish their normal document and recording metadata.
Changing a group gate or adjustment parameter refreshes the composite. Only
a changed depth-first raster order requires resnapshotting all raw layer slots
when editing the tree.

Brush and mask Undo, Redo and interrupted-contact rollback exchange saved
rows and report changed bounds inside each 64-pixel tile. Rows that match
are left in place. Effective mask coverage expands the changed rectangle by
its feather radius. Disabled or zero-density masks still record raw changes.
Full-plane staged raster output, including Liquify, marks only differing tile
intersections. Whole-plane mask replacement and structural composition
changes retain full invalidation.

MICOPI03 projects save layer pixels, blend properties, image/workflow metadata and a sealed verified event journal when mask state has never been used; MICOPI01/02 remain readable. Mask-aware MICOPI04 stores raw A8 planes outside bounded composition JSON. Its separate byte-tile history and outcome namespace preserve legacy default bytes/hashes and permit DLL-free restoration. Generated coverage gates represent layer and group masks in Actual Composition; editable source filters remain separate. Public painting, density/feather, mask commands and document-wide geometry share this storage. Plain [single-layer owner copy/delete](mask-owner-editing.md) combines raster/mask toggles in one structural history entry. [Owner-preserving group creation/movement](mask-group-editing.md) compiles the source-mapped opacity and candidate coverage graph before publishing a tree/permutation, retaining raw planes, paint target and selected/active identities through one history/outcome. [Subtree deletion](mask-group-delete.md) stages complete descendant owner removal and stores removed raw planes/slots in one shared immutable structural record, retaining atomic checkpoint isolation when Undo resurrects later-edited samples. Required consumed-ID arrays expose the result through nodes/MCP/headless. [Subtree duplication](mask-group-duplicate.md) preflights bounded owner maps and complete source/candidate graphs before copying intentional raster/A8 buffers. It retains source allocations, maps copied targets/selection and returns fresh group/raster/mask IDs in their documented distinct orders; copied slot history shares the same compound structural foundation. Source-filter node positions may be arranged when raster order changes; their identity and parameters remain attached to stable raster IDs. [Integer raster-owner movement](raster-owner-movement.md) stages one linked pair or independent raw mask and publishes one raw-only compound history edit. [Owner affine Free Transform](owner-affine.md) adds exact captured raster sets, linked companions and independent raw raster masks with one grouped recipe/outcome. Group-mask movement, selected-pixel transfers, ungrouping a folder with its own mask, batches, merging and transfer remain guarded at unsupported boundaries. See [Raster-mask storage](raster-mask-storage.md), [editing](raster-mask-editing.md) and [canvas geometry](mask-canvas-geometry.md). The undo stack is not persisted; the replay journal is independent. See [Verified Replay](replay.md). Image decoding checks dimensions before allocation; PNG export preserves alpha.

Project headers are recognized independently of the filename extension; renamed projects retain their save path when opened. Layer creation is a structural undo entry that restores the previous active layer and invalidates the old redo branch.

Document resolution, optional exact PNG density and initial-background provenance are bounded composition metadata, shared by history, projects and verified replay. Defaults are omitted from legacy serialization. New-canvas replacement is an explicit lifecycle boundary with journal-failure recovery; metadata-only resolution changes use ordinary atomic history. Central presets and the compiled Canvas creation dialog do not change document state until a revision-guarded Create. See [Document Setup](document-setup.md) and [PNG Density](png-density.md). Live and recorded-state PNG output share an encoder; strict bounded import validates density through IEND before document installation.

`settings.json` contains appearance, language, keybindings, painting/selection/movement defaults and plugin preferences. Saving validates ranges/conflicts, preserves unknown root fields and atomically replaces the file. Dock trees and floating rectangles are kept in `workspace.egui.json`; new plugin panels are reconciled without reopening previously closed panels.

[User brush presets](brush-presets.md) are a versioned, bounded settings library, not runtime registry contributions. Session caches complete scalar Brush/Eraser snapshots under monotonic IDs and an ephemeral library token; both color swatches remain independent. Shared actions validate exact contribution owners and native capabilities before Apply, while explicit idle file operations publish validated settings before replacing the cache. A dedicated UI effect synchronizes library data without applying painting defaults. Existing resolved tool/parameter replay metadata remains independent of the library, and external profile effects are outside document Undo/atomic execution. This source increment is awaiting CI validation.

Localization is applied at presentation boundaries. English metadata, machine IDs, schemas, file paths and documents stay independent of display language. Only English is embedded; external Chinese, Japanese and Korean JSON catalogs hot-reload through a bounded background watcher and immutable UI snapshots. Existing Windows CJK fonts provide glyph fallback without a bundled font pack. See [Localization](localization.md) for file precedence, validation and fallback behavior.

The plugin registry validates package metadata and compatibility before native loading, resolves dependencies and registers contributions atomically. Package inventory retains disabled, blocked and failed records with paths and diagnostics. Settings and automation share a pure dependency planner; saving its disabled list does not unload live instances. Contribution and DLL changes take effect after restart. Loaded packages supply scoped locale sources to the same catalog watcher; their text cannot replace another owner's labels. See [Plugin System](plugin-system.md).

Window activation is forwarded to winit. `WM_NCACTIVATE` uses `lParam=-1` to preserve activation handling while suppressing native non-client repaint; see [Microsoft's message contract](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-ncactivate).

Layer arrangement uses explicit raster IDs and raw positive-alpha bounds. Contact-safe plans resolve integer offsets without copying frames; idle execution stages changed RGBA/linked-A8 owners before one existing raw history group. Standalone event context derives from the captured handler result rather than rescanning moved pixels. See [Layer arrangement](layer-arrangement.md).

## Verification

Multiple selected layers use bounded stable IDs in sparse composition metadata, with the active painting layer always included. Desktop gestures and automation share `layer.selection.set`; ordinary painting stays active-layer only. `layer.batch` validates explicit targets, dispatches the existing handlers under one document transaction and wraps their metadata/tile/structural edits into one reversible history group. It publishes one revision and verified outcome without running batch work on pointer MOVE. See [Layer Editing](layer-editing.md#multiple-selected-layers-and-explicit-batches).

See [Development](development.md) for unit, actual-DLL and end-to-end checks. Runtime smoke tests compare identical PNG bytes across JSONL, MCP and GUI. Localization checks cover catalogs, placeholders, settings round trips, search and four-language UI captures. Actual tablet/driver compatibility still needs hardware testing.

Document transactions and provisional pen contacts pin replay state and the
two history roots for rollback. Each undo or redo page holds up to 64 edit
handles. When a checkpoint still shares a stack, appending copies page
handles and the changing tail. Pruning drops handles at the front. Neither
operation clones the saved edits. Undo and Redo detach only the edit being
swapped and price its inverse again, since a structural edit can gain or
release a layer or mask. The live byte counter retains the same 64 MiB
history budget and always keeps the latest edit. It excludes allocator
overhead and older snapshots retained by in-flight checkpoints.

Atomic pipelines suppress child journal writes and publish one outcome after
success. Failure restores the checkpoint. A journal append publishes its
index and head only after writing the entire compressed record. Partial
writes truncate the uncommitted tail. MCRPLY02 adds metadata deltas,
intra-event tile references and sparse XOR blocks. MCRPLY01 remains readable.
See [Atomic Operations](atomic-operations.md).

PNG export sizing uses pure unit/aspect plans and a cached native sampler on the composed frame. Previews remain read-only; file export stages its PNG before replacement and binds a compact artifact digest to its external-effect event. It does not resize source layers or add document undo. See [PNG Export Sizing](export-sizing.md).

New Canvas and PNG export share cold unit conversion with bounded positive half-up rounding. Creation plans validate dimensions, density and background without allocating pixels; the mutating New action uses the same plan before the existing document/journal lifecycle replacement. Physical-unit creation records explicit square density; legacy pixel defaults remain omitted. Desktop presets retain canonical pixels and PPI. See [Document Setup](document-setup.md).

Image Size uses the same unit conversion with exact current density, plus a source-aware plan for all layers, current/previous pixel selections and raw document masks. `canvas.geometry.plan` provides the corresponding shared frame/permutation plan. Both expose separate logical A8 budgets, effective-cache bounds, contact state and optional sampler capability without allocating outputs or ending contacts. Execution requires idle Brush and Hand contacts. The host stages every raw A8 plane through the cached independent native sampler, validates complete stable-ID bundles and publishes them with RGBA, selections and physical information under one Canvas history edit. Publication and Undo/Redo invalidate derived effects, private contact leases and A8 replay tiles even for same-size permutations. Density is preserved or axis-swapped as appropriate; numeric feather stays fixed in canvas pixels. Literal validation is separate from contextual geometry/density limits so earlier pipeline operations can establish the source. See [Image Size](canvas-editing.md#image-size-and-resampling) and [mask geometry](mask-canvas-geometry.md).

## Stable layer editing

[Adjustment layers](adjustment-layers.md) are bounded non-raster items in a strict
version-3 mixed tree, with distinct IDs and an embedded allocator. The compiler
filters the running backdrop and gates the change through Normal Mix/MaskedMix;
root, Isolated and Pass Through seeds retain their existing scope. Source Layer
Filters remain editable raster branches. Disabling node effects bypasses both
source filters and adjustments while retaining group gates and validating all
definitions. Registered aliases/schemas supply the shared action/UI boundary;
no per-pixel JSON or new native opcode is introduced. Optional adjustment masks
use mask metadata v2 with the unchanged raw A8 codec. Compound metadata/mask
history, monotonic committed floors and exact checkpoint/outcome restoration
keep ownership and old-reader rejection explicit. Active painting stays raster-
or mask-targeted, separate from adjustment inspection. Current runtime validation
is pending CI.

Optional versioned group trees keep raster buffers flat in depth-first order. Isolated defaults retain version-1 bytes; opting into Pass Through promotes the tree to version 2. The linked source graph stores stable raster/filter branches. A cached effective graph seeds isolated children with transparent zero and Pass Through children with the incoming parent result, then applies each group boundary once. A capability-gated native Mix node interpolates the completed before/after change in premultiplied integer form without image intermediates. Group visibility has a metadata-refreshed per-raster cache for input guards; typed MOVE neither walks nor serializes the tree. The Node Editor displays actual composition separately from editable Layer Filters; disabling effects preserves groups, and free compositing cannot coexist with a nonempty hierarchy. Outcome restoration bypasses renderer capabilities and restores verified surfaces. See [Layer Groups](layer-groups.md) and [Pass Through](pass-through.md).

Selected-only merge builds a bounded metadata projection from explicit stable raster IDs. It retains selected filters and intermediate group gates over a transparent base, excluding the lowest common parent and ancestors that remain around the result. A read-only plan reports normalized targets, placement, hidden consumption and topology/output costs without sampling pixels or ending a contact. Execution preflights source/projected/final capabilities and budgets, renders one output from borrowed global-index sources and publishes through the existing structural history helper. Unselected buffers/filter identities and all folders survive. The result uses the top target's identity and one shared Undo/revision/outcome; outside-backdrop/stacking interactions can change by contract. Group public-state schemas also accept version 3 for adjustment-aware stacks; selected baking stays guarded while actual adjustments exist. The adjustment increment changes strict metadata versions, without a new raw-pixel/replay codec or native ABI. See [Selected-only Merge](selected-merge.md).

The generic `layer.merge` captures current selected IDs for a multi-selection and delegates to that operation; a singleton delegates to existing Merge Down. The optional nonmodal review captures explicit IDs, document identity and revision. Opening it queues a presentation effect without a revision increment; stale drafts require explicit refresh and cannot silently retarget. Headless clients use plan/execute and receive explicit unavailability for the review window. Opening or refreshing the review leaves pixels and history intact; its Merge Selected Layers button explicitly commits the shared operation. Editing a workflow never runs it.

Layer organization is bounded host metadata: pixel/position flags and color labels share composition history and omit defaults from stored records. Read-only layer queries expose the same public rows as Session state. The compiled panel caches only filtered indices by metadata/filter identity; painting pixels do not invalidate discovery. Native action access declarations and typed contact permissions gate mutable host loans, while immutable reads and document-wide geometry retain separate contracts. See [Layer editing](layer-editing.md) and [native access](native-plugins.md#layer-pixel-access).

[Owner/linked affine Free Transform](owner-affine.md) captures an explicit bounded raster/mask scope in a small `Copy` recipe. Read planning borrows raw source storage during contacts; Apply and pixel preview require idle admission. Native alpha/raw-neutral bounds yield one union frame and matrix. All target outputs validate before a history group publishes raw child edits plus recipe metadata, preserving unrelated buffers and source filters. Repeat retains captured raster IDs independently of later raster-link membership and revalidates exact linked-mask pairs. Preview has separate composite/effect budgets and never publishes document state. These cold operations add no typed pen-MOVE work; runtime validation of this increment is pending CI.

Optional composition metadata stores document-scoped layer IDs, custom names and the next ID. Legacy projects receive deterministic IDs when opened. IDs persist across save, undo and reorder; committed undo does not reuse allocated IDs. Atomic failure restores the allocator with the document checkpoint. Image graphs retain their index-based wire format. New documents use validated linked stacks: structural edits rebuild branches through stable IDs, preserving per-layer filters; duplication copies filters and deletion removes the corresponding branch. Linked blend modes stay synchronized with layer properties. Legacy/free graphs keep explicit wiring and reject deletion of referenced layers, including disabled sources. See [Image Node Editor](node-editor.md).

Reorder moves existing pixel buffers. Delete stores removed raster/mask buffers in one shared history edit; plain duplication copies only its chosen source layer and owned raw mask. Candidate ownership, target mapping, source-mapped opacity and renderer budgets validate before copy allocation/publication. Committed Undo retains monotonic IDs; atomic failure restores checkpoint allocators. Additive result-ID arrays support workflow/MCP/headless bindings, and live contacts reject before desktop draft or input state is flushed. Group creation/movement, subtree deletion and [subtree duplication](mask-group-duplicate.md) retain or remap complete ownership through their shared contracts; ungrouping keeps child masks and rejects a mask on the removed folder. Batch integration remains separate work. Integer pixel transforms execute in the native painting DLL without an additional image-sized scratch buffer. Host tile snapshots, atomic checkpoints and replay recording retain their existing costs and limits. Typed pen movement is unchanged.

Missing legacy metadata is omitted when serializing old journal records, preserving their hashes. New recordings include layer identities; this release reads old archives, while older hosts are not guaranteed to read new recordings. See [Layer editing](layer-editing.md).

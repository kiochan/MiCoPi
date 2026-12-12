# Multi-layer Liquify delivery design

R1 in [Painting-first Requirements](painting-requirements.md) is the acceptance
baseline. Source now connects the bounded native field and RGBA/A8 region samplers to
captured multi-owner Session actions, private previews, one grouped Undo/outcome
and desktop canvas controls. New runtime/transport/UI tests await CI. Performance
measurements, reviewed native captures and the wider R1 artist matrix remain
open; source integration is not a completed acceptance claim.

## Reuse the owner contract

Capture stable raster IDs once, with reviewed expansion of selected groups or
persistent links. Retain separate raw owners, masks, source filters, hierarchy
and blend context. Use the [owner transform](owner-affine.md) and private
[owner preview](project-structure.md) boundaries as foundations, with one grouped
history/outcome publication rather than using a generic pipeline as grouped Undo.

Every target is validated before a mutable contact/commit, including pixel and
position locks, current ownership and complete composition capabilities. Linked
raw masks follow their raster; unlinked masks remain explicit independent planes.
Group-mask behavior must be represented in captured scope before grouped editing
is exposed. Group selection must not silently truncate unsupported targets.
Planning preserves live Brush/Hand contacts. Preview and Apply require idle,
revision-fenced source ownership, and Cancel preserves the committed document.

## Native inverse field prerequisite

`plugins/painting/src/liquify_field.rs` owns a regular grid of inverse
**displacements** in document-edge pixel coordinates. Zero is identity. Grid
vertices include the exact final canvas edge, so partial final cells interpolate
with their actual extent. Outside the field the displacement is zero.

For a push centered at `c`, radius `r`, forward movement `d`, strength `s`, define:

```text
w(q) = s * max(0, 1 - squared_distance(q,c) / r^2)^2
H(q) = q - w(q) * d
F_new(q) = F_old(H(q))
```

The stored displacement is `F(q) - q`. Compose against the immutable old field;
adding offsets without resampling the old mapping would produce a different
result after multiple pushes. Bilinear field interpolation uses f64 intermediates
and stores finite f32 node displacements. RGBA/A8 interpolation, identity/hidden-RGB behavior and exterior fill are
defined by the sampler contract below.

One update accepts one to four joint arms. Duplicate push records contribute once.
Symmetric corrections can reflect both centers and displacement vectors. Joint
influence sums weighted vectors, divided by `max(1, sum(weights))`, before the
single inverse composition. This bounds overlapping influence and avoids exposing
intermediate asymmetric fields. It is a declared brush rule, not PS pixel parity.

The primitive validates all input before modifying nodes. New node values are
calculated into a reused workspace and published only after successful range
validation. An invalid update leaves the deformation unchanged. Nodes outside the
union of at most four local arm boxes are not scanned; overlapping boxes are
visited once. Dirty output reports up to four separate conservative rectangles
with interpolation halos, rather than forcing a single span between distant arms.

### Bounds and memory

- Canvas dimensions: 1 through 16,384 per axis; integer cell spacing: 1 through 64.
- At most 2,097,152 nodes; the caller's requested buffer budget is capped at 64 MiB.
- The budget covers node payload plus full reusable `(index, displacement)`
  workspace, using checked native element sizes. Allocator/container/OS overhead
  and image/preview/history storage are separate; this is not process peak memory.
- On x64 payload is 24 bytes per node. A 4096-square canvas with 4-pixel spacing
  has 1,050,625 nodes and reserves 25,215,000 payload bytes at creation.
- Each push radius must be at least the grid spacing and at most 2048 pixels;
  strength is finite 0 through 1, and displacement length cannot exceed radius.
  Smaller brush corrections require a finer admitted grid, with visible quality
  and budget feedback in the eventual tool. Do not silently turn them into no-ops.
- Grid/workspace reservation is fallible and happens at creation. Accepted pushes
  reuse these buffers. Clearing resets the field while preserving allocations.

No image, host pointer, document owner, JSON transport or disk state lives in the
field. No dependencies or existing API table layouts change. The sampler adds a separate
optional symbol without changing the tool or affine ABI.
Pointer/capacity assertions cover buffer reuse, not end-to-end latency or allocator
instrumentation. Native benchmarks and real tablet evidence remain pending.

## Optional native sampler contract

`micopi_liquify_v1` exposes a version-1 table: create, destroy, clear, joint push,
RGBA pixels and raw A8 mask sampling. The SDK mirrors Rust/C layouts and the
host negotiates a complete callback prefix once during DLL loading. A cached
handle retains its DLL and owns only the field/workspace. Serialize calls for
one live handle; destroy it exactly once. Callbacks retain no caller pointers.
An absent symbol remains compatible and reports unavailable when requested.

Sources are immutable complete frames; output is a nonempty document-coordinate
ROI with independent stride. Method 0 is nearest, method 1 uses Q16 bilinear
weights with encoded-color premultiplied RGBA arithmetic shared with the existing
affine sampler. Identity pixels copy their raw words, including hidden RGB.
RGBA exterior is transparent zero; raw scalar A8 exterior is reveal (255).
Dense and uniform raw masks share the same coordinates. Sampling applies neither
mask effects nor selection coverage; owner composition remains a host concern.

Validate dimensions, spans, strides, method, ROI and source/output/descriptor/
field-storage aliases before writing. Rejected pushes leave both the field and
update report unchanged. Sampling writes only ROI pixel cells, preserving output
padding. It performs no image allocation, registry lookup or deformation rebuild.
One handle samples every captured owner, preserving identical deformation across
layers. Private outputs must be discarded on callback failure; document publication
belongs to Session. Native DLLs are trusted process code, not a memory sandbox.

Rust/C/C++ layout assertions, host prefix/lifecycle checks, independent Q16 RGBA
and scalar A8 references, raw identity/clear, padding/ROI parity, explicit exterior,
malformed inputs and alias rejection are authored for CI. They have not yet passed
runtime validation; latency, allocation instrumentation and peak memory remain open.

## Shared execution and artist controls

The painting package registers `canvas.liquify.plan` (read-only),
`canvas.liquify.preview` (read-only PNG), `canvas.liquify` (atomic edit) and
`canvas.liquify.open` (desktop-only controls). Generated action nodes, command
search, key bindings, JSONL, MCP and headless clients share their schemas.
The [tiny JSONL example](../examples/automation/liquify.jsonl) demonstrates the flow.
Read `graph.read` for `document_identity` and `revision`; capture these along
with one through sixteen exact `layer_ids`. A request also carries `spacing`
(default 4), `method` (default bilinear) and at most 8192 ordered `steps`, each
containing one through four joint `{x,y,dx,dy,radius,strength}` arms. The PNG
response supplies a revision-guarded Apply action. Inspect plans without finishing
live contacts; preview, Apply and opening controls require idle admission.

Targets are whole visible rasters and their currently linked raw masks, including
disabled linked masks. Preserve unlinked masks, ancestor/group/adjustment masks,
all hierarchy, source filters, selection/Reselect and the active painting layer.
Pixel selection does not clip this explicit whole-owner operation. Reject pixel
or position locks; staged output validation also enforces alpha locks. There is
no implicit link/group expansion, group-mask deformation, mask-only Liquify or
off-canvas retained storage in this first contract. Existing ancestor composition
remains in place. Future group expansion needs a reviewed explicit owner policy.

A draft caches one DLL field and initialized owner outputs. Accepted typed pushes
record compact bounded intent and accumulate up to four dirty unions; a packet
batch updates the field first, partitions the exact rectangle union into disjoint
row bands/runs and samples each covered owner pixel once. Fixed stack storage
handles at most seven bands with four intervals per band, coalescing adjacent
identical runs; distant symmetry arms never force one enclosing image span. Sources stay
immutable. Headless execution likewise accumulates the full requested sequence
before owner sampling. No per-MOVE JSON, DLL instance creation, registry lookup,
file I/O or full-source copying occurs. One through four arms are stored inline
per intent step, preserving the existing JSON array-of-arrays contract. Reserve
8192 inline slots once when opening a draft; accepted points and Reset reuse that
transcript without per-step heap arrays. `transcript_bytes` reports the requested
payload as `8192 * size_of::<Step>()` (819,200 bytes with the current 100-byte
layout), separate from allocator overhead and JSON transport storage. Clearing
or a native no-op never appends an empty step. Reset clears and refills existing buffers;
Cancel drops the private draft. Failed native updates/sampling poison the draft
until reset/cancel; no partial owner set is published.

Composition/display failures are tracked separately from native field/sampling
failure. They retain the cached deformation, bounded transcript and target set;
the failed image is hidden and Apply waits for recovery. **Retry Preview** reuses
that field and sampled owners without recreating the native draft. Idle frames
do not repeat failed composition. A changed typed push may request a new preview;
Reset clears both error kinds and Cancel discards the private draft. Retry remains
idle-only and source-fenced, so it cannot refresh a stale document implicitly.
Renderer-failure regressions cover explicit recovery, retained transcript storage,
texture reuse and unchanged source pixels/history; native and capture evidence
must be recorded for the new commit.

### Failed Apply and bounded recovery

Before desktop Apply, drop the native editing field, staged RGBA/A8 outputs and
CPU preview. Retain the bounded request transcript, original document/revision
fence, captured owner scope and small control values. An already-current GPU
texture can remain visible without retaining its CPU mirror; discard a dirty/
throttled preview so it cannot misrepresent the retained gesture. The registered
`canvas.liquify` action still validates and reconstructs its own candidate; no
alternate cached-pixel publication path is introduced and two large editing
working sets are not retained to protect a draft.

Failed Apply leaves this intent-only draft open with **Retry Apply** and
**Retry Preview**. Retry Apply resubmits the same registered action and expected
revision. Retry Preview explicitly rebuilds the native field/owners from the
original transcript, then restores the ordinary cached editing path. Drawing
is unavailable until that working set is restored. A failed optional preview
recovery does not disable Retry Apply for the already captured intent; it still
uses the registered action's full validation and original revision fence. Drawing
and idle frames never rebuild released resources. Reset explicitly rebuilds an
empty deformation; Cancel drops the retained intent. Recovery validates the
original owner/mask pairing before allocating and rejects changed revisions or
scope without retargeting. No project, recording or ABI format changes are needed.
Each failed registered Apply remains an auditable replay event with identical
before/after state hashes and no changed tiles or Undo entry. Private preview
retries add no document events; successful retry publishes one changed outcome.

### Review the same correction after another edit

When another edit advances the revision, the old preview disappears and the
ordinary Apply and retry controls stay disabled. On the same document and
canvas dimensions, **Refresh Preview Source** explicitly samples the current
artwork on the original layers. It preserves the captured symmetry strokes,
Undo and Redo positions, spacing and interpolation. It never follows the
current layer selection. Return from **Change Layers…** before refreshing.

Refresh requires idle input, no history job, the same raster IDs and the same
linked mask on each owner. It validates locks, visibility, memory limits and
output alpha. A live draft keeps its coordinate field, refills existing owner
buffers and resamples the applied gesture regions. A released draft rebuilds
from its transcript. Failures keep the original intent and revision. Success
invalidates derived coverage and refreshes the entire preview because the
underlying artwork may have changed anywhere. Only a separate **Apply**
publishes the correction. A second open request cannot replace in-progress
strokes, a pending layer review or an available Redo branch.

Before publication, revalidate the source fence, exact owner/mask pairings and
all outputs. Publish changed raw RGBA/A8 owners under one bounded history group,
without replacing the independent affine Repeat recipe. Session owns atomic
checkpoint/rollback, one revision and the verified outcome. Replay restores tiles
and verified surfaces without invoking Liquify or loading its original DLL. No
journal event is emitted per draft pointer point. Intent has a hard step bound;
existing tiled/compressed outcome persistence remains the recording format.

Select rasters in Layers and choose **Multi-layer Liquify…** in the Image menu,
Layers context menu or command palette. The default **Ctrl+Shift+X** binding
yields to other shortcuts and saved overrides, including an explicit empty
binding. Use Keyboard Shortcuts to reset `plugin.canvas.liquify.open`.

The Image menu, palette and shortcut call `canvas.liquify.open` without
arguments to capture the current layer selection. The Layers menu supplies
optional `layer_ids` for exactly the selected rasters when the clicked row is
selected, or just that row otherwise. Explicit lists must contain one to
sixteen distinct existing raster IDs. Opening leaves selection, revision
and document history intact. Targets must be visible with pixels and position
unlocked. The desktop validates linked masks and memory budgets before
opening. Headless callers can use the separate plan, preview and apply actions.

The folder menu also offers **Liquify Entire Group…** for all raster
descendants, including those outside the current filter. **Liquify Linked
Layers…** uses the clicked raster's reciprocal link set when that differs
from the ordinary row action. Both resolve to explicit IDs before dispatch.
Subsequent layer selections, grouping or links cannot silently alter the list.

**Layers → Change Layers…** opens a private checklist. **Add Group** adds
all raster descendants and **Add Linked Layers** expands just the checked
owners. Repeated additions keep each ID once. Hidden or locked members
remain visible for removal. **Back** or the configured Cancel command discards
the list. While it is open, canvas input and draft history are paused.
**Update Preview** validates the source, masks and budgets again. Failed
admission or sampling retains the old list and strokes. Only **Apply**
publishes a document edit. Automation can submit the same `steps` with a
revised `layer_ids` list to `canvas.liquify.preview` and use its apply action.

Review keeps the native field, gesture boundaries, redo branch and retained
RGBA/A8 allocations. The old and proposed owners together must fit the
192 MiB staging cap until the swap is safe. Only new owners are copied and
sampled. Damage is reconstructed on demand from the applied gesture prefix,
with a full-frame fallback for untracked steps. Removing a feathered mask
also invalidates its old halo, including changes awaiting display.

Drag on the ordinary canvas. Controls expose radius, strength, optional
pressure strength, Undo, Redo, Reset, Cancel and Apply. The captured target list shows artist
layer names in a bounded scroll area and explains linked/unlinked mask behavior. The adapter uses native packet pressure,
existing stabilization intent and document/view reflection. Captured symmetry
axes reflect both centers and displacement vectors, with joint native evaluation.
The normal Brush/Eraser path is unchanged. A circular canvas cursor shows radius.
UI spacing derives from appearance metrics and labels have four-language catalogs.

Warm desktop previews collect up to eight changed rectangles across input
batches, including local Undo and Redo. The host expands them by the largest
enabled linked-mask feather radius and compacts nearby work. The current
pointwise color, adjustment, blend and mask nodes then render those rectangles
into a single packed RGBA buffer. Its total pixel count cannot exceed a full
frame. New or lost textures, Reset, unknown node types, outstanding shared
images and headless PNG previews use full composition. Source validation
and full preview memory admission remain in force for every attempt.

The desktop draft can retain effective coverage for its linked raw masks
within the existing 64 MiB effect allowance. A first pass computes the
complete plane. Subsequent passes reuse that storage and evaluate the
expanded regions from immutable raw inputs. The document and draft use
the same native density and feather callback. A failed computation discards
the derived draft planes so a retry starts with complete coverage. Applying
or closing releases them. Unchanged document caches remain borrowed.

Presentation runs synchronously. The next interval is three times the last
successful preparation and texture submission cost, clamped to 16–100 ms.
No-op input, including zero strength, does not schedule another composition.
Reset requests an immediate fresh preview. Actual refresh rate depends on
document complexity and the device.

The desktop retains one converted CPU `ColorImage` with at most 64 MiB of
pixel payload. Initial uploads share its immutable Arc. Checker conversion
uses the global origin of each patch. Unchanged visible pixels skip upload
and each changed patch is trimmed to the exact enclosing visible difference.
Only an exclusively held CPU image is updated in place. Uploads are staged
until the entire batch has succeeded. A conversion failure drops the CPU
baseline and forces the next attempt to repair the whole image.

The retained CPU display image is additional desktop storage, separate from
`preview_cost` (compositor/effective-mask payload), field/transcript and owner
staging. A fresh composed RGBA frame and an upload patch can coexist with it;
each is bounded by a full-frame pixel payload, and the full-size GPU texture plus
driver/framework overhead is separate again. These ceilings are not measured
process peak memory. Warm uniquely owned partial updates reuse CPU frame storage,
but composition, patches and framework uploads are not allocation-free. Exact
comparison and lower upload area do not establish lower end-to-end latency until
measured. Changing the source revision invalidates the draft rather than rebasing edits.
Apply drops the private native/output cache before executing the shared action,
avoiding simultaneous duplicate owner staging. Field/workspace has a 64 MiB cap,
owner outputs a 192 MiB cap; preview uses existing separate composite/effect caps.
These payload ceilings do not describe process peak memory or graphics overhead.

## Correct one stroke inside a draft

The desktop routes the existing Undo and Redo bindings to the open draft.
Each pen or mouse drag groups its accepted joint pushes, including reflected
arms and pressure changes. A tap or a fully ineffective stroke preserves Redo.
The first changed push after an Undo starts a new branch. **Reset** clears both
directions. After **Apply**, ordinary document Undo restores every owner in the
committed operation together. API callers can edit the `steps` array directly
and use `canvas.liquify.preview` before publishing a chosen sequence.

The configured smaller/larger brush keys adjust the correction radius only.
During a gesture, release the pen before changing the radius or using history.
A movement that would require over 64 subdivisions interrupts that drag.
At 8,192 accepted steps the current transcript remains applicable. Undo a
stroke to make room or apply the draft before starting another.

The desktop reserves at most 8,192 stroke records, each with a range and four
dirty unions (96 bytes per record on x64). A redo buffer and one temporary
worker input can each hold at most one 8,192-step transcript. No historical
field, owner planes or display images are saved per stroke. Ordinary painting
and headless drafts skip gesture history. When undoing a gesture, a single
worker takes exclusive ownership of the cached field, clears it and evaluates
the retained prefix. Redo runs just the next gesture. The worker receives
owned steps, no host buffers, and retains the module lease. Closing a draft
requests cancellation between steps. There is no worker join on cancel.

The last rendered preview stays visible while editing is suspended. Once
the job finishes, the UI validates the source and resamples the removed or
restored stroke's regions across the existing owner buffers. Only a successful
refresh changes the accepted transcript. Failure releases temporary resources
and leaves the original sequence available to **Retry Preview**. Sampling,
composition and upload still take place on the UI thread. Large dirty areas
can therefore cost more than a single frame.

## Verification and remaining acceptance

Reset and Apply remain disabled while a local correction gesture or external
Session contact is active. External contacts defer dirty preview composition
without discarding the field, transcript or pending display state. Session input
advances the revision. After that contact ends, explicitly refresh the preview
or cancel the correction. Local correction contacts retain their captured source.
Cancel discards only the
private correction draft and never finishes a Session contact. These guards add
no pixel copies or native calls to pointer MOVE. Contact continuity/staleness and
disabled-control regressions are authored; the new source increment awaits CI.

Desktop feedback uses the draft's captured symmetry axes, not later painting
defaults. Circular radius cursors reflect across those axes, deduplicate on-axis
centers and map through mirrored Canvas views. Ordinary Brush/Eraser feedback is
suppressed while the correction draft is open; stale or failed drafts publish no
Liquify axes/cursors. This presentation does not alter the native joint-push or
pressure/stabilization contract. Four-view and stale/error regressions are authored;
native screenshots and device evidence remain separate acceptance gates.

Liquify and shared adjustment previews now use the same bounded desktop display
cache in `src/desktop/preview_image.rs`. The feature-specific field, sampling,
composition, throttling and source fences remain separate. Existing exact-bound,
pending-image immutability, hidden-RGB and Reset upload regressions continue to
cover Liquify; sharing presentation adds no work to its typed pointer path.

Authored CI gates cover independent native scalar/region/exterior references,
SDK prefix/layout/lifecycle, owner preview/PNG versus Apply, selection/unlinked
mask preservation, unchanged affine recipe, one Undo/Redo, missing capabilities,
late native failure and post-publication renderer rollback. Typed synthetic pen
input covers pressure, mirrored mapping and an idle committed canvas; desktop
controls cover texture reuse, exact changed upload bounds, immutable shared-image
fallback, no-op suppression, immediate Reset and stale-source behavior. Grouped
masked project round-trips and imported DLL-free raw outcomes are authored too. Tiny JSONL/MCP smoke exercises
preview/Apply parity, generated nodes and verified outcomes. The integrated baseline
at `6703685` passed full Windows desktop/headless, native and JSONL/MCP checks in
[run 43882360623](https://github.com/kiochan/MiCoPi/actions/runs/43882360623).
Shared display-cache and Liquify feedback increments passed full Windows CI and
portable verification at `ff44d07` in
[run 43883972758](https://github.com/kiochan/MiCoPi/actions/runs/43883972758).
The contact-control increment passed full Windows CI and portable verification
at `3ab2673` in
[run 43899917324](https://github.com/kiochan/MiCoPi/actions/runs/43899917324).
Retry Preview recovery passed full Windows CI and portable verification at
`efd3b5e` in [run 43985330073](https://github.com/kiochan/MiCoPi/actions/runs/43985330073).
Subsequent failed-Apply recovery requires its own CI result; synthetic input does
not certify devices.

- [x] Connect field, samplers, captured owners, private previews and grouped
  publication in source, with registered contracts and desktop controls.
- [ ] Pass exact-head native, desktop, headless and JSONL/MCP/replay gates.
- [ ] Review actual English/CJK captures, narrow/wide metrics and multiple native
  viewports; no new screenshots have been promoted as evidence.
- [ ] Measure first/warm pushes, sampler/commit cost, full preview composition
  and uploads, staging/history/journal growth and representative owner memory.
- [ ] Verify the required group/mask/adjustment/alpha-lock artist matrix, undo
  after project round-trips and DLL-free replay; add named tablet evidence.

Keep these gates open in ROADMAP until supported by the corresponding evidence.

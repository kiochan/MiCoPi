# Shared targeted adjustments

This source increment adds explicit per-source binding to the existing stable
adjustment controller and shared Session actions. It does not replace ordinary
affect-below adjustment layers. New runtime/transport/UI tests await CI; native
capture review, the broader artist matrix and measured large-document costs
remain open under [R2](painting-requirements.md#r2--shared-targeted-adjustments).

## Two explicit scopes

- **Affect below** retains the existing adjustment stack behavior and serialized
  bytes. Create without binding fields uses this scope.
- **Targets** applies one controller's parameter set independently to each named
  raster source. It never composites the target set first and never applies to
  the backdrop at the controller's stack row.

`adjustment.create` and `adjustment.set` accept `scope` (`affect_below` or
`targets`) and `target_layer_ids` (up to sixteen unique positive existing raster
IDs). Supplying an array implies `targets`. The empty array is an explicitly
unbound shared controller: it affects nothing, rather than falling back to the
backdrop. Omitted Set fields retain the current binding. Explicit
`scope: affect_below` converts to stack behavior and cannot be combined with
`target_layer_ids`. No nullable schema extension is required.

The internal optional `target_layer_ids` is omitted for legacy controllers,
preserving their default data. Existing strict readers reject the new field
instead of silently interpreting a shared controller as affect-below. Current
project, Undo and verified replay metadata retain the exact IDs and mode.

Query/read and create/set/move results expose `scope`, `target_layer_ids` and
`evaluation_order`. Shared controllers use `ascending_controller_id`; legacy
items use `stack_position`. Selection and active painting layer never retarget
an existing controller. Registered action nodes, MCP and headless use the same
schema, parameter validation and execution paths as the inspector.

## Evaluation and ownership

For each raster source, evaluate its editable source-filter chain, then every
bound shared controller in ascending stable controller-ID order, then its own
raw mask/opacity, hierarchy/group gates and ordinary blending. Controller own
visibility, opacity and optional document-space A8 mask mix the effect separately
into each bound source. Existing native Filter, Levels, Curves, HSL and
quantization kernels and prepared slots are reused; pixel algorithms do not move
into the host or UI. Neither raw raster nor raw mask samples are rewritten by
an adjustment change.

Shared controllers must remain at the root in this first contract. Their
presentation row position has no effect on shared evaluation order. Targets may
be noncontiguous, hidden, locked or in different groups: their existing source
visibility, locks, masks and blend context remain intact. Non-destructive binding
does not claim permission to write protected raw pixels. Empty/hidden/disabled
controllers retain parameter/provider validation and conservative generated
instruction budget admission before publication.

A shared controller has several per-source generated outputs, so its singular
`node_id` is absent/null in group rows. Inspect a concrete **Actual Composition**
node to observe one output. Generated composition is a read-only view; never
submit it as the editable source graph.

## Structural policy and limits

Rename, reorder and reparent of target rasters preserve stable bindings. A copied
raster gets a fresh ID and is not implicitly bound. A missing bound target rejects
a deletion/replacement candidate before publication; unbind it first. Moving a
shared controller below a group rejects. Duplicating a subtree containing a
shared controller is guarded rather than applying a copied controller twice to
its original targets. Existing unsupported mixed-stack merge/transfer boundaries
remain guarded. This first slice introduces no adjustment-to-adjustment targets,
implicit link/group expansion or cycles.

Keep the existing controller count (16), raster count and generated graph limit
(64 nodes). Two effect/mix gates per target can reach the graph limit before the
nominal target/controller limits. Full source and hidden declaration preflight
rejects the entire candidate; nothing is silently truncated or disabled. These
are bounded source contracts, not a promise that all combinations of sixteen
controllers and sixteen targets fit the generated graph.

## Reversible preview and UI

Select the raster layers in **Layers**, open **New Adjustment** and check
**Bind Selected Layers**. The count includes selected layers outside the
current filter. Hover to check names. Choose a filter to create one top-level
adjustment, even if a nested folder is open. **Create Mask from Selection**
can capture a pixel selection in the same operation. One Undo removes the
adjustment and its mask together.

Choose **Review Layers** before picking an effect to change the checklist.
Use **Add Group** to include all raster descendants of a folder, or **Add
Linked Layers** to include the link sets of the checked layers. Each raster
appears once. Repeated names include an ID and nested layers show the parent
folder. These additions capture membership once. Later moves and links do
not expand a saved binding. **Restore Selected Layers** restores the original
checklist without changing document selection. This menu requires at least
one checked target for a bound creation. An existing controller can still be
unbound intentionally.

The menu captures the layer IDs and document revision when binding is checked.
After another edit, **Refresh Layer Targets** captures the current selection
again. Effect choices stay disabled until the binding is current or unchecked.
Reopening the menu starts with ordinary stack placement. For automation, pass
`layer.query.matching_layer_ids` to `adjustment.create.target_layer_ids`
to bind a search result, or use `core.layers.selected_layer_ids` for the
current selection. An empty array creates an unbound adjustment.

The inspector uses the same checklist and additions, alongside **Bind explicit
source layers**, **Bind Selected Layers**, **Unbind All Layers**, **Select
Bound Layers** and **Move Controller to Root**. Restoring the original set in
a different click order restores its original order and clears an otherwise
unchanged draft. Selection is a separate explicit action. Normal
Apply publishes one metadata history edit/revision/outcome; Cancel discards local
parameters and bindings. Binding changes use the same ordinary adjustment
operation, not a second editing path.

Shared draft previews borrow immutable source frames and mask caches. They build
and validate a private candidate plan with its own prepared color slots and mask
ownership flags, then render into a bounded temporary output. They do not clone
Session, copy every source frame, change raw samples, warm source caches or
publish history. Desktop preview attempts debounce for 150 ms and reuse the GPU
texture; pending, cancelled, stale and applied drafts do not publish an invalid
cached preview. Preview identity compares borrowed pixel-relevant intent,
including provider, all color families, opacity/visibility and exact bindings;
the controller name is publication metadata. A name-only draft needs no preview
image; renaming an already modified color draft retains its ready texture and
debounce state without composing again. Apply still publishes the rename through
the registered action, with normal revision/history behavior. Renderer-absent
tests cover both metadata cases without relying on timing measurements.
A shared desktop display cache compares checkerboard-composited
pixels, skips identical uploads and sends exact bounding patches for partial
changes. Release the context's old cache snapshot before preparing the next
image, so cloned UI metadata does not force a full-frame copy. Initial images,
size changes and still-pending shared images retain full immutable uploads. The
retained CPU display image has a separate 64 MiB limit. Inspecting a different
controller/document evicts the previous preview image and texture while retaining
its scalar draft; there is one active shared-adjustment display cache per UI
context rather than a full image for each inspected controller. Full composition and
display comparison remain synchronous/full-frame, under the existing separate
preview composite/effect budgets; no end-to-end latency or allocation-free UI
claim is made. Regression gates cover sparse target patches, name-only no-op
uploads, texture identity, source immutability and stale suppression.

`adjustment.preview` exposes the same private candidate as a read-only PNG. Supply
`document_identity`, `document_revision` and `adjustment_id`, plus ordinary Set
patch fields. It requires idle and rejects a stale source fence. Its response
contains exact resolved scope/targets, dimensions, PNG, cost and a guarded
`adjustment.set` Apply action. Apply arguments exclude the preview-only source
fields and carry `expected_revision`. See the
[small JSONL example](../examples/automation/shared-adjustments.jsonl).

## Verification gates

### Failed Apply

A failed registered Apply keeps the exact parameter draft, bindings and original
revision fence in the inspector, shows its error and exposes **Retry Apply**.
Retry dispatches `adjustment.set` again through Session; it neither rebases the
source nor creates another controller. Stale sources and active contacts retain
their existing guards. Before dispatch, release the cached CPU display mirror
while retaining a ready GPU preview; this avoids keeping a full display image
alongside Apply's composition/rollback scratch. A successful Apply clears the
finished draft and preview cache. Output-write failure regressions cover rollback,
retained parameters/texture, unchanged raw owners/history and one successful
Undo/Redo/outcome after explicit retry. Each failed registered Apply remains an
auditable replay event with identical before/after state hashes and no changed
tiles; private preview retries do not add document events.

**Retry Preview** explicitly retries a failed private candidate with the same
parameter draft and source fence. Failed attempts retain their error without
repeated idle composition; the invalid cached image stays hidden. Retry schedules
one new attempt and reuses the display cache/texture where available. Changing
visual parameters starts the ordinary debounced attempt, while metadata-only
changes do not force a retry. Source/contact/parameter guards still apply before
offering Retry. Renderer-failure and real-button recovery regressions verify
unchanged raw owners, committed composite, history and revision.

Apply is disabled during a backend contact, matching the Session idle guard.
Scalar draft editing/cancellation stays local; the inspector does not finish the
contact to enable Apply. Session input advances revision and makes older
drafts stale. When the controller itself is unchanged, it remains at the root
and every proposed layer still exists, **Keep Draft and Refresh** retains
the exact binding and parameters for review against the latest artwork.
It drops the previous preview and updates only the draft revision. A separate
Apply is required. If the controller changed or a target disappeared, reload
the adjustment or cancel. Refresh never retargets by name or current selection.

Authored tests cover independent per-source color composition, noncontiguous and
cross-group targets, controller versus owner mask/opacity order, unchanged raw
owners/allocations, empty/legacy metadata, stable controller order, copy and
missing-target policy, hidden graph budgets, project persistence, candidate
color-family preview parity, one Undo/Redo, atomic rollback, DLL-free verified
outcomes and actual bind/preview/cancel/apply controls, plus private-preview and post-publication compositor failure recovery. Tiny JSONL/MCP smoke checks
explicit mode, PNG/Apply parity, binding Undo/Redo and generated action nodes.

The integrated baseline at `6703685` passed full Windows desktop/headless,
native and JSONL/MCP checks in
[run 43882360623](https://github.com/kiochan/MiCoPi/actions/runs/43882360623),
including shared binding, preview and outcome transport gates. Subsequent
display-cache/eviction regressions passed full Windows CI and extracted-package
verification at `ff44d07` in
[run 43883972758](https://github.com/kiochan/MiCoPi/actions/runs/43883972758).
The contact-control and metadata-preview increments passed full Windows CI and
portable verification at `3ab2673` in
[run 43899917324](https://github.com/kiochan/MiCoPi/actions/runs/43899917324).
Retry Preview recovery passed full Windows CI and portable verification at
`efd3b5e` in [run 43985330073](https://github.com/kiochan/MiCoPi/actions/runs/43985330073).
Subsequent failed-Apply recovery requires its own CI result.
CJK/narrow native captures and representative cold/warm preview/controller costs
remain open before closing R2 artist acceptance. Canvas consumes the valid cached preview;
combined shared-tone/Liquify preview, raw-owner, stale-source and grouped-Undo
regressions are included in that integrated baseline. New source increments run
only light local checks; CI evidence is recorded against its actual commit.

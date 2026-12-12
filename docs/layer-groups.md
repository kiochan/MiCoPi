# Layer groups and composition

Groups are bounded, stable-ID containers over MiCoPi's raster layers. They do not allocate another image buffer. The default Isolated policy composites children independently, applies opacity once and blends the result into its parent. The optional [Pass Through policy](pass-through.md) lets children blend against the current parent backdrop, then mixes the completed change at group opacity. Nested groups repeat their selected policy. This is independently implemented within MiCoPi's document, plugin, action and replay contracts; no PhotoCraft code is imported.

![Nested groups in the Layers panel](screenshots/layer-groups.png)

Two opaque overlapping children inside a 50% isolated group produce approximately 50% alpha over transparency. Applying 50% to each child separately would produce approximately 75% alpha in the overlap and is deliberately not the group model. Isolated groups share all 26 [color blend modes](blend-modes.md) with raster layers and Blend nodes, including burn/dodge, contrast and Hue/Saturation/Color/Luminosity families. The original eight mode IDs and pixel arithmetic are preserved; `add` remains the wire name for Linear Dodge. Pass Through is a separate policy and retains the isolated blend mode for later use.

```mermaid
flowchart LR
    Z[Transparent base] --> I[Isolated child composition]
    A[Ink layer] --> I
    B[Color layer] --> I
    I --> G[Group opacity and blend mode]
    P[Parent backdrop] --> G
    G --> O[Parent composition]
```

## Artist workflow

Drag a row in **Layers** to rearrange the stack. A line marks the insertion
point above or below a row. A framed folder accepts the drop as its top
child and expands on success. Use a folder's top or bottom edge to place an
item alongside the whole folder. Hold near the panel edge to scroll.

Dragging a selected raster moves all selected rasters together, in stack
order. Dragging an unselected raster, a folder or an adjustment moves that
entry alone, including any subtree. Links affect movement on the canvas
and never enlarge a row drag. The eye, disclosure and mask controls keep
their click behavior. Clear filters before reordering. Shared adjustments
stay at the root and a folder cannot move into its own descendants.

Escape, focus loss, a changed source or release outside the list cancels
the drag. Before release, the panel uses a snapshot of IDs and sibling
lists. A valid drop submits one revision-checked `group.move` with a
bottom-to-top index after removal. The common handler checks the resulting
composition and commits one Undo. The drag itself never renders a new image.

Select sibling raster layers and use **Group Selection (Ctrl+G)**. Group headers expand or collapse their children without changing selection. Inspecting a group's properties is separate from the active raster painting target; the inspector names the **Painting Layer**. Clicking a raster returns to its properties. **Select Group Layers** explicitly selects descendant rasters; an empty group has no raster selection.

Group controls provide names, visibility, opacity, compositing policy and blending, plus child creation, duplication, reparenting, ungrouping and explicit **Delete Group and Contents**. **Group Compositing** selects Isolated or Pass Through; **Group Blend Mode** retains its value but is disabled under Pass Through. Unavailable Pass Through support is explained by the disabled choice. **Ungroup Active Layer's Parent (Ctrl+Shift+G)** targets the active raster's parent; a group's context action uses its explicit ID. Shortcuts remain configurable, and older explicit bindings take precedence over new defaults.

On documents with raster masks, [group creation, selected-raster grouping and
hierarchy movement](mask-group-editing.md) retain every existing owner and raw
plane, with one structural Undo/outcome. Properties and mask painting are also
available. [Subtree deletion](mask-group-delete.md) removes every consumed group
and raster mask through one compound Undo/outcome. [Subtree duplication](mask-group-duplicate.md)
copies all descendant owner planes with ordered fresh IDs, independent storage and
explicit target/selection mapping. **Ungroup** lifts children in place,
preserving child masks, links and adjustment bindings. The folder's own
mask blocks ungrouping. Removing a folder can change the visible result.
See [Removing a folder](mask-group-editing.md#removing-a-folder).
Subtree and visible baking retain their separate restrictions. Plain [single-layer copy/delete](mask-owner-editing.md)
preserves an individual child's mask and its existing parent. Multi-layer batch
editing retains its separate guard.

The registered `group.inspect {"group_id":1}` command opens an explicit group's desktop properties without changing the painting target or raster selection. Its queued effect captures document identity. Headless clients receive `ui_unavailable` and can inspect/edit through `group.query` and `group.set`.

Blend selection uses the same family-ordered scrolling menu as Layers and Layer Filters, with a bounded height derived from configured appearance metrics. Unsupported modes stay visible but disabled; the active label remains readable. Runtime availability is exposed through `graph.read.available_blend_modes` and public `compositing.graph` state. Unsupported new-mode edits reject before changing the group.

Dragging group opacity previews the control locally and submits one command on release. A numeric edit commits on Enter or focus loss. External document changes retain the draft and require an explicit reset rather than applying it to changed content.

New layers normally insert beside the active raster in its parent. An explicit parent creates a child of that group or a root layer. Whole-layer duplication and paste insert beside their source/active raster. A duplicated group receives new container and raster IDs while retaining child names, flags and filter branches. Collapse state and property-inspector focus are presentation state; artist names are document content and are not localized.

Filtering uses the registered query and retains ancestor context. Matching a group name without other filters includes its descendants. Other property filters match raster layers and retain their group headers. Active filters temporarily reveal matching descendants; clearing the filter restores the collapse choices. Filtering and collapse never hide artwork, change selection or execute a document edit.

The Layers panel dims names shown solely because their folder matched.
**Select Matches** and **Add Matches** use only direct raster IDs from
`group.query.matching_layer_ids`. Clearing the search keeps the selection.
Group selected siblings with **Group Selected Layers**. A shared adjustment
can also bind matching rasters across separate groups.

The desktop commands `layer.find` (**Ctrl+F**) and `layer.rename.focus`
(**F2**) focus a field in the Layers window. Both accept `{}` and return
`{"queued":true}` without changing the document revision or Undo history.
An active contact rejects the command. A document change before delivery
discards it. Rebind either command under Keyboard Shortcuts. A shortcut
already assigned to another command keeps its assignment.

**Enter** in search visits the first direct match in display order. A raster
match replaces the selection through `layer.selection.set`. A group or
adjustment opens its inspector and preserves the painting target. **Esc**
clears the search text. A double-click on a row name opens the same name
field as **F2**. The editor selects the full name, including non-Latin
characters. An external rename keeps a pending raster draft visible until
the artist dismisses it or reloads the name. Use **Apply** for adjustment
edits. Headless clients get `ui_unavailable` for the two focus requests.
Use `group.query`, `layer.query`, `group.set`, `layer.rename` or
`adjustment.set` to read and edit names directly.

## Shared commands and state

Group and raster ID namespaces are separate. A typed entry reference is `{"kind":"layer","id":1}` or `{"kind":"group","id":1}`. Zero denotes the root only in `parent_id`; it is never an allocated ID. Children and root references are stored from bottom to top. Query rows are displayed from top to bottom with headers before their descendants.

| Action | Arguments and effect |
| --- | --- |
| `group.query` | The same name/property filters as `layer.query`; read-only hierarchy, own/effective visibility, descendant IDs and context rows |
| `group.create` | Required `members` typed references, optional `name` and `parent_id`; siblings form a new group at their lowest sibling position; empty members append an empty group |
| `group.create_selected` | Optional `name`; groups the selected sibling rasters |
| `group.set` | Required `group_id`, optional `name`, `visible`, `opacity` (0–1), `blend_mode`, `compositing` (`isolated` or `pass_through`) |
| `group.inspect` | Required `group_id`; desktop-only group properties, with headless unavailability |
| `group.move` | Required typed `items`, `parent_id` and final sibling `index`; reparent/reorder complete entries |
| `group.ungroup` | Required `group_id`; lift children into the parent and remove the container's appearance |
| `group.ungroup_parent` | No arguments; ungroup the active raster's parent |
| `group.duplicate` | Required `group_id`; copy the complete subtree beside its source |
| `group.merge` | Required `group_id`; replace an isolated subtree with a fresh raster retaining the group's own visibility/opacity/mode; result includes `layer_id`; Pass Through targets reject |
| `group.delete` | Required `group_id`; delete the container and descendants, retaining at least one document raster |
| `group.select_layers` | Required `group_id`; select descendant rasters without creating pixel undo; reject empty groups |
| `layer.add` | Optional `parent_id`, with zero for root; omitted means beside the active raster |

`canvas.state.groups` and public `core.groups` expose the hierarchy, its `pass_through_available` capability and each group's `compositing`, `mergeable` and `merge_error`. Merge eligibility is current semantic feedback; execution still checks contacts, final topology, budgets and rendering. Raster rows separately report local `visible`, inherited `effective_visible` and `parent_id`. `layer.query` can filter either visibility field. Group visibility does not overwrite child flags, and group opacity does not change child opacity or stored pixels. Document commands, schemas and state are available in command search, schema-derived workflow nodes, MCP and headless clients. Presentation-only inspection explicitly requires the desktop. Editing a workflow never executes it.

The [runnable group example](../examples/automation/layer-groups.jsonl) combines pressure strokes, nested groups, explicit reparenting, subtree duplication, inherited visibility and PNG/replay verification.

The model supports 16 raster layers, 16 groups, eight levels of group nesting and a 64-instruction effective composition budget. Names are nonblank, single-line and at most 512 UTF-8 bytes. Creation, duplication, moves, source-filter changes and project loading validate membership, cycles, depth, IDs, storage order, pixel capacity and the actual effective graph. The effective graph budget can be reached before the separate layer/group counts.

Group edits require an idle drawing or non-drawing contact. Inherited visibility is cached when metadata changes; typed pen input reads that cache instead of walking the hierarchy. Pixel algorithms, pressure and stabilization stay in their existing native plugins. Painting and Free Transform still target the active raster, not an entire group.

## Structural and composition boundaries

Flat raster storage remains the depth-first leaf order of the tree. Reordering moves owned pixel buffers rather than cloning images. `group.move` rejects duplicate references, ancestor-plus-descendant targets, cycles and invalid final child slots. Legacy flat layer moves cannot cross parent boundaries or split subtrees; the grouped UI uses explicit sibling operations instead.

Ungroup removes the group's visibility, opacity and compositing boundary; it is not an appearance-preserving bake. Group deletion follows existing structural deletion policy and may remove locked descendants, with undo. On mask-bearing documents it removes every consumed owner plane, including empty nested group masks, while retaining unrelated targets and storage; see [Mask group deletion](mask-group-delete.md). Pixel baking keeps its separate lock guards. Merge Down requires adjacent raster siblings and retains their parent. Stamp Visible adds a root raster from the real composite; Flatten bakes the real composite and removes the hierarchy. Multi-layer transforms, clipping masks and mask-aware ungrouping/baking remain planned; see [raster-mask editing](raster-mask-editing.md) for the available painting and geometry subsets.

[Selected-only merge](selected-merge.md) accepts explicit noncontiguous or cross-parent raster IDs. It bakes selected leaves plus intermediate group gates over transparency, excluding the lowest common parent's gate and all ancestors. The replacement is a direct child of that common parent above the highest original target branch. Every folder and unselected raw buffer remains, including empty groups. This can change interactions with unselected artwork; its plan and optional review expose placement and consumption without promising whole-composite equality.

### Bake groups and visible artwork

![Schema-derived Merge Group command for a current nonempty target](screenshots/group-merge.png)

**Group Actions > Merge Group** sends the inspected isolated group's explicit ID, independently of the active painting layer. It renders only the group's internal child composition, including enabled filters and nested Isolated/Pass Through gates, then replaces the complete subtree in the same sibling slot. The new raster retains the group's name, local visibility, opacity and blend mode, receives a fresh raster ID and becomes the sole selected painting layer. The selected group's own gate and ancestor backdrop are excluded from the baked pixels; retaining its mode at the replacement boundary preserves backdrop-dependent interaction. All consumed descendants, including hidden children, are removed with their filters and recoverable through one Undo. The result starts unlocked and without a color label. Pass Through targets, empty subtrees and pixel/alpha-locked descendants reject the operation; use Merge Visible or switch the target to Isolated when appropriate.

**Merge Visible (Ctrl+Shift+E)** on a grouped document renders the full actual composite and replaces effectively visible rasters with one Normal, full-opacity root raster. It retains the top visible raster's ID, name, color label and position-lock flag. Locally hidden or ancestor-hidden rasters retain their raw buffers, locks, parents and filter identities; all group records remain, including newly empty folders. A single visible raster still needs baking when group effects apply. No effectively visible raster is an error. Visibility here refers to eye flags and inherited visibility, not nonzero alpha or opacity.

The baked root reproduces the current visible image. Later revealing preserved hidden content can interact differently with this baked result; retaining the original raw content does not preserve every hypothetical unmerged appearance. Merge Group instead consumes hidden descendants too, so lock protection covers every raster it removes. Neither operation applies the current pixel selection to its structural bake; both preserve current and Reselect masks.

Both grouped commands require idle drawing and non-drawing contacts. Final identities, locks, tree order and graph budgets are validated before allocating the one required output raster. The existing compositor borrows immutable source descriptors; partial rendering failure only touches staging storage. Publication uses one structural undo, revision and verified outcome, and atomic/journal failure restores the original document. Callback layouts and the typed pen path remain unchanged; Pass Through requires the optional Mix capability. The [group baking example](../examples/automation/group-merge.jsonl) includes nested appearance, locked hidden content, Undo/Redo, three PNG outputs and replay verification.

The stored image graph remains the stable raster/filter branch model. A cached effective graph compiles those branches with the group tree, a shared transparent base and before/after Mix gates for Pass Through. The Node Editor defaults to **Actual Composition**, showing this real topology. **Layer Filters** edits the source branches separately, with hierarchy-conflict guards. Disabling node effects bypasses filters while retaining group compositing policies and appearance. Free compositing cannot be combined with groups; ungroup before switching to that mode.

`graph.read.graph` is the source branch graph; `effective_graph` is the current actual composition. Group records expose `node_id` for their generated Blend or Mix gate. The generated topology is read-only and is rebuilt through group commands. It must not be submitted as a replacement source graph.

![Actual nested composition in the Node Editor](screenshots/group-composition.png)

## Persistence, undo and native compatibility

Composition metadata stores an optional group tree and separate group allocator. Version 1 remains isolated with default `compositing` omitted. First opting into Pass Through promotes the tree to version 2; explicitly returning to Isolated retains version 2, while Undo restores the historical policy and version. Legacy documents omit group defaults, preserving old recording hashes. Stored trees validate versions, policies, unique membership, parent relationships, exact raster leaf order and allocator bounds before restoration. Group IDs are monotonic across committed Undo/Redo; failed transactions restore the allocator.

Shared canvas/group state schemas admit both supported tree versions. Selected-only merging retains existing folder policies and version; it introduces no additional persistence version. Version-1 defaults and version-2 Pass Through state remain distinguishable to schema-driven clients.

A changed structural or property group edit has one structural/composition undo and one verified outcome. Atomic workflows restore pixels, structure, active raster, selected IDs, both allocators and history after failure. Partial journal writes retain the last verified prefix. Replay restores recorded outcomes and composite pixels without calling the compositor or recreating commands. The newest undo entry follows the existing retention policy and may exceed the 64 MiB target while older entries are pruned.

A compositor error is rejected before outcome publication. Rollback copies the existing verified surface tiles into the committed display cache, restores the exact dirty flag and clears pending composition, so restoring or recording the rejected attempt does not call a still-failing renderer. Rendering errors remain distinct from journal storage failures; callers can retry after the renderer recovers.

The compositor's v1 callback prefix is unchanged. A complete optional `CompositorApiFeatures` tail advertises `COMPOSITOR_TRANSPARENT` for kind 4 transparent zero and `COMPOSITOR_MIX` for kind 5 premultiplied mixing. Old prefix-only DLLs retain flat composition; a transparent-capable DLL can retain isolated groups without supporting Pass Through. Unsupported policies and instructions reject before document/project publication, including hidden groups, disabled effects and unused nodes. Old hosts can use the extended DLL for their original plans. Native group composition retains one dirty-region call and a fixed 64-word scratch array, with no full-image intermediates. The optional complete 32-byte `CompositorApiModes` extension advertises a supported-mode bitmap at offset 24; prefix-only or Features-only DLLs retain modes 0–7. Extended masks must preserve those baseline bits and may omit appended modes. See [Pass Through](pass-through.md), [Color Blend Modes](blend-modes.md) and [Native Plugins](native-plugins.md).

## Verification

`scripts/smoke-groups.py` compares JSONL, MCP and desktop outputs, verifies projects and plugin-independent replay, and captures the four supported UI languages. Group integration tests cover nested opacity/blending, inherited visibility, contact rejection, buffer identity, copies, cycles/depth/budgets, grouped source graphs, failed transactions, journal recovery and legacy defaults. Native tests use independent blend references, preserve legacy quantization, and check dirty stride/padding, aliases and invalid instructions before writes. Hardware tablet compatibility remains a separate physical-device check.

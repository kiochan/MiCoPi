# Changelog

## Unreleased

- Add an offline development catalogue packager for the website. It checks the tested Windows ZIP against its commit and SHA-256 sidecar, preserves the original download bytes and leaves any previous bundle intact on validation failure.

- Verify the localized selection button separately from the mask, pressure and error text in the canvas footer, including its absence when no selection is active.

- Initialize the optional layer alpha callback in the A8 sampler and mask effects test plugins so both fixtures compile without advertising selection capabilities.

- Inspect selection coverage with Q, hide or restore edges with Ctrl+H, and use the indicator beside the zoom controls to return to the outline or deselect. Thin marks, holes and faint silhouettes remain visible in reduced previews. Large overlays update on a single worker without changing artwork, brush or Undo.

- Brush and mask Undo, Redo and contact rollback refresh changed areas inside saved tiles, including feathered edges. Unchanged loans and inactive mask coverage skip display work. Applying a staged raster such as a Liquify result now skips unchanged tile areas during composition.

- Selection, layer organization, resolution and workflow edits now undo without redrawing or resnapshotting the painting. Renaming or locking a layer no longer charges the live selection mask to Undo again. Adjustment and folder changes that keep the same raster order reuse recorded raw pixels.

- Select painted pixels from another layer with Ctrl+click on its thumbnail while keeping the current drawing layer or mask. Rebind the four thumbnail gestures for replace, add, subtract and intersect. Layer and folder menus also capture multiple silhouettes. The shared `selection.layer_alpha` action preserves soft edges, guards stale or empty edits and supports Undo, workflow nodes, MCP, headless and outcome replay.

- Corrected the shared adjustment creation regression to check the retained version-3 tree and reserved ID after Undo. It now also compares restored canvas pixels, the entire redone composition and the verified recording.

- Extended the optional native selection table with an allocation-free layer alpha callback. It combines up to 16 immutable raster silhouettes into one soft selection buffer and checks all inputs before writing. Older transfer and clipping layouts stay intact.

- Added rebindable Find Layers and Rename commands for docked and detached panels. Enter visits the first direct result, double-click edits a name, and newly created folders open ready to name. Search keeps other filters on Escape, and an external raster rename can no longer be overwritten by an older local draft.

- Drag selected layers, folders and adjustment rows to reorder or nest them.
  Show insertion points and invalid destinations, scroll near the edges and
  expand the receiving folder. A valid drop submits one guarded move. Include
  adjustment slots in the move schema and avoid copying link sets, adjustment
  definitions and tooltip strings during ordinary panel redraws.

- Ungroup folders in documents with raster masks and adjustment layers.
  Keep child masks, linked rasters, adjustment bindings and the current paint
  target. Protect a folder's own mask with a disabled command and explanation.
  Update the mask guides and cover both commands in shared-client regressions.

- Refresh a Liquify preview after another edit without losing strokes or
  local Undo and Redo, including after failed Apply. Check the original
  layers, linked masks and canvas before refresh. Apply remains separate,
  and a second open request preserves an in-progress correction.

- Review individual, grouped and linked sources before creating or editing
  a shared adjustment. Returning to the original set clears an unchanged
  draft. After an unrelated edit, refresh the draft without losing its
  parameters when the controller is unchanged and all targets still exist.

- Review and change Liquify layers without redrawing the correction. Add a
  folder or the checked layers' links, preview the revised list and keep the
  current Undo and Redo history. Only new owners need sampling. A rejected
  list leaves the previous draft intact. Group and linked-layer menus can
  open Liquify directly without changing the painting layer or selection.

- Fix the shortcut Reset build failure in Settings. Settings and the command
  palette now parse bindings the same way, restore registered plugin defaults
  and protect shortcuts saved for temporarily unloaded plugins.

- Place brush symmetry axes directly on the canvas with a pen or mouse.
  The Brush panel and command palette share a one-gesture preview with
  document coordinates. Release to update the active axes once, or cancel
  without painting. The next stroke can start in the same pen packet batch.

- Reuse isolated density and feather buffers during multi-layer Liquify.
  Warm previews evaluate only affected mask regions. Failed calculations
  discard incomplete coverage before retry and never change document caches.

- Initialize the icon font for stylus Undo and Redo tests and measure the
  Liquify window before checking that Apply survives a large pointer jump
  and the full 8,192-step limit.

- Update warm Liquify previews in up to eight local regions, including
  mirrored strokes, Undo, Redo and the radius of linked mask feathering.
  Small edits can refresh sooner. The next interval adjusts to the previous
  frame's cost and full-frame fallback preserves reset and retry behavior.

- Open Multi-layer Liquify from Image, the Layers menu or Ctrl+Shift+X.
  Right-click a selected row to reshape the selection or another row to
  reshape it alone. The shared desktop command accepts exact layer IDs and
  preserves selection. Saved shortcuts and explicit unbindings take priority.

- Keep the layer search actions inside the visible dock when wider property
  controls precede them. Exercise separate press and release frames within a
  click and distinguish the undoable workflow edit from selection-only runs.

- Undo and redo individual drags inside Multi-layer Liquify with the existing
  shortcuts or the window controls. The background worker rebuilds the field,
  then the host resamples only affected owner regions. Brush size keys adjust
  the draft radius. Large input jumps and the step limit preserve prior work.
  Apply still commits one document edit across all captured layers and masks.

- Check temporary Hand takeover on mouse and pen at both boundaries. The
  regression now checks immediate input release, then waits in the test for
  the replay writer before checking the checkpoint, all five ordered samples
  and preservation of the preceding mask paint.

- Bind an adjustment to selected layers directly in **New Adjustment**.
  Review the count and names, optionally capture a pixel selection as a mask,
  and create the shared adjustment in one Undo step, even across folders.
  A changed document requires refreshing the captured targets.

- Select or add matching layers from a search, then clear the filter without
  losing the selection. Folder context is dimmed and excluded from matches.
  The Layers panel preserves mask focus while the active layer stays selected.
  Workflows can pass `layer.query` match IDs directly to selection or a batch.

- Hold Alt or select the Eyedropper to compare the current foreground with
  the sampled color and hex value beside the pointer. The optional 7 × 7
  magnifier follows view flips and flags transparent pixels. It reads the
  existing composite without creating a texture or recording hover events.

- Keep drawing while the preceding pen-up is still being recorded. Desktop
  tool switches and brush settings now share the bounded stroke queue with
  independent events and rollback points. Replay status counts pending tool
  changes separately from pointer samples. External actions, Undo and Save
  retain their recording boundaries.

- Reuse successful compositor and adjustment checks during rapid Brush and
  Eraser strokes on masked and adjusted artwork. Source edits, provider changes
  and renderer replacement trigger fresh checks. Raw mask storage and live
  capabilities remain guarded on every contact. Drawing diagnostics now show
  contact-start time and how often the two checks reuse earlier results.

- Brush and Eraser now remember separate presets, sampled tips, sizes,
  pressure and dynamics while the app is open. B and E keep the current
  colors and symmetry. Turn off **Separate Brush and Eraser Settings** to
  share one setup. Switching back to Comfortable density preserves tool
  preferences, language and other settings outside spacing and control sizes.
  Scripts can pass a complete preset snapshot to `tool.select` in one
  replayable action without adding a pixel Undo step.

- Capture sparse native output tiles for replay on masked and adjusted
  canvases. Count the same regions toward the pending pixel budget,
  including feather influence and merged native writes across refreshes.
  Keep full-surface capture for recovery from a partial render failure.

- Let Eyedropper, Hand and Zoom use free desktop recording slots between
  strokes. Avoid draining the writer on a pen lift after a pick or zoom.
  Keep provisional color and view changes in rollback order and reject
  sampling a failed composite before it can change the foreground.

- Keep Brush or Eraser highlighted for a registered preset and show its
  localized name in Tool Options. Reuse the ordered Tools list between
  frames and panels, resolve canvas hints on hover and read shortcuts
  without copying the entire pointer event list.

- Share immutable undo and redo pages with rollback checkpoints. Starting a
  stroke no longer copies every previous edit's tile index and metadata.
  Update byte totals as edits enter or leave history and evict old steps
  from the front without shifting the rest. Preserve the existing budget,
  grouped Undo behavior and replay format.

- Hold **Backtick** to erase with the current brush, then release it to
  paint the next stroke with the same preset. A minus marks erasing.
  Keep the tool fixed through release, preserve recent colors and use
  the normal stroke history. Respect the keys held at each mouse press
  even across multiple clicks in one frame. Show current tool and hold
  shortcuts on hover and skip plugin press commands when polling gestures.

- Adjust Brush or Eraser directly on the canvas with **Alt + right drag**
  or **Ctrl+Alt + pen/left drag**. Preview the actual tip outline, size and
  hardness before release. Escape discards the change without painting.
  Remap both holds independently and hover over Size for the current keys.
  Fix Tool Options reverting diameter, opacity or stabilization at frame end.

- Keep long Windows Ink batches in pressure and time order beyond the old
  64-point cutoff. Skip history reads for single moves and reuse bounded
  storage for coalesced ones. Track in-app pen queue delay, unavailable
  packets and input UI time through `workbench.diagnostics`. Send only
  changed brush controls and defer automatic workspace checkpoints until
  a short pause between strokes.

- Convert dirty canvas rows directly into the shared canvas and navigator
  texture. Drop a retained four bytes per document pixel (64 MiB at
  4096 × 4096), keep the last good frame on a renderer error and preserve
  exact checkerboard colors across canvas, Liquify, adjustment and transform
  previews. Inspect non-idle refresh times, upload areas and slow batches
  through `workbench.diagnostics` under `drawing_performance.display`.

- Show pressure strokes on visible brush cards and a larger sample of
  the current brush. Preview the actual tip, grain, spacing and opacity on
  one bounded background worker. Keep cached samples while drawing and
  skip obsolete requests. The read-only `brush.preview` action also lets
  automation try temporary settings without editing the canvas. Older
  DLLs keep the basic card illustration.

- Tune light, medium and firm pressure separately in **Pressure Dynamics**.
  Preview the stroke while dragging, save one change on release, or choose
  **Tapered ink** and **Light hand** as starting points. Keep the curve in
  presets and settings, expose `brush.set` and bindable commands, and share
  the response across cursor, Brush, Eraser and masks. The optional Rust
  and C SDK tail prepares one monotone curve per contact. Legacy prefixes
  keep gamma and old files omit default points.

- Add **Fill Behind** to protect existing paint when expanding neighboring
  colors. Keep soft edges over the new color and reuse the existing fill
  buffers. Expose `layer.fill` with `behind: true`, bindable desktop commands
  and a warning for locked transparency in all four languages.

- Add **New Flats Layer** to Layers and Flood Fill to pin the ink and
  start painting directly underneath it in one step. **New Layer Below**
  leaves the reference alone. Preserve folder placement, links and masks,
  restore the previous paint target on Undo and reuse a single validated
  insertion plan. Expose both placements through `layer.add`.

- Add **Follow Line Ends** to Flood Fill for small offset or angled breaks
  in line art. Pair mutually facing ends in a bounded window, preserve
  parallel channels and leave the source ink untouched. Keep straight
  closing as the default and expose both methods as bindable commands.

- Pin line art from the Layers menu or the sampling picker and paint flats
  across multiple layers. Flood Fill, Magic Wand, Grow and Similar share a
  stable raster reference. Missing references block sampling and the bucket
  protects the pinned ink. Expose fill controls in Tool Options and support
  explicit `sample_layer_id` through the public actions. Borrow raw reference
  pixels without refreshing the composite or copying the source.

- Fix the Windows build of the brush tip loader and two test providers.
  Check the DLL export against the Rust SDK entry type during compilation.

- Add optional adaptive stabilization and reproducible brush variation.
  Natural and Scatter presets vary size, opacity, angle, position and tint
  before mirrored copies are drawn. Keep pressure, centerline spacing and
  swatches intact. Expose both features in localized controls, searchable
  settings, presets and automation through an optional native extension.
  Classic stabilization and unvaried strokes remain the defaults.

- Make a reusable brush tip from the active layer's alpha, dark ink or a
  feathered selection. The new `brush.tip.capture` command preserves art and
  pixel Undo, fits the source proportionally and rejects blank samples.
  Add localized texture controls, cached native swatches, startup preferences
  and bounded cursor outlines that follow reflection and tip orientation.

- Support portable 64 × 64 A8 brush and eraser stamps plus document-aligned
  paper, canvas and dot textures through `brush.set`, settings and presets.
  Expose pattern capabilities to automation and validate bounded Base64
  before pen down. Reuse filtered data across matching contacts, keep the
  untextured path and preserve legacy settings, recordings and DLL prefixes.
  Shared schemas now support Unicode `maxLength` bounds.

- Align the independent stroke reference with pressure onset, lift and
  spacing changes. Check a mid-stroke pressure gap for Brush and Eraser
  and report the first mismatching pixel without dumping entire canvases.

- Edit pressure directly in the Brush panel with a draggable curve, three
  pressure presets and double-click reset. A live pen marker and a stroke
  strip preview the response and the selected size and opacity floors.

- Preserve the first measured pen pressure with stabilization enabled and
  reduce excess width on fast releases. A zero-pressure Move stops ink at
  the last pressed point and resumes without bridging the gap. Brush and
  Eraser share the pressure curve calculation for size and opacity on layers
  and masks.

- Update feather and density coverage around distant mask strokes separately.
  Merge nearby work when the input halos make one pass cheaper and retry the
  full set of pending regions if a coverage callback fails.

- Keep distant brush marks separate through native blending, masked layers,
  adjustments and display uploads. Share prepared descriptors across up to
  eight regions. Stop on the first failure, keep the previous display and
  rebuild on new damage. Native replay capture retains conservative bounds.

- Reduce work during pen input. Read DPI once per Windows Ink batch, skip
  redundant mouse-event copies and avoid per-sample texture queries. Update
  controls on native tool feedback and skip pixel sampling for off-screen
  layer and mask thumbnails.

- Keep long and symmetric strokes sparse during replay capture on plain Normal
  stacks. A reusable 512-byte tile bitmap replaces the 256-rectangle cutoff
  and per-capture tree. Native graphs retain conservative surface capture.

- Let long strokes and rapid pen-downs share the existing four-snapshot,
  32 MiB replay queue. When 1,024 more samples accumulate behind a slow
  append, queue the next segment if it fits. On saturation, wait only until
  there is room. Keep per-stroke Undo and rollback across queued segments.

- Hold Shift at Brush or Eraser touchdown to draw horizontal, vertical or
  diagonal strokes. The desktop keeps the cursor and release on the chosen
  line while retaining pressure, stabilization and normal Undo. Rebind or
  disable the gesture with `hold.straight_stroke` in shortcut settings.

- Preserve the wider mark when pressure rises quickly on short Brush and
  Eraser strokes. Honor a completed interval at the previous tip size once,
  then resume spacing from that mark. Spacing above 50% is unchanged.

- Add **Close Gaps** to contiguous Flood Fill on the active layer and with
  Sample Merged. A 1–8 px limit blocks short straight breaks before expansion
  and feathering. The default stays off. Desktop, nodes and automation share
  the optional `layer.fill` argument `close_gap`.

- Correct two desktop regression fixtures. Load the native paint package for
  the merged bucket gesture and verify the actual Move and Up samples through
  an open transform dialog, including their pressure and timestamps.

- Preserve short Brush and Eraser taps when a tablet reports zero pressure
  on contact. Start spacing at the first positive mark if the movement is
  shorter than one interval. Keep zero-pressure contacts empty and avoid a
  duplicate stamp on release.

- Add editable hex colors and the eight most recent desktop painting colors
  to the Color panel. Click a swatch for the foreground or right-click for
  the background. Swatches wrap to fit narrow panels, and incomplete color
  drafts leave the brush unchanged. Include all four interface languages.

- Add optional Sample Merged to Flood Fill. Keep ink on a separate visible
  layer and fill underneath it using the composite as the boundary reference.
  The desktop and `layer.fill` share selection, expansion, feather, locking,
  Undo and replay behavior. An optional SDK callback borrows the current
  composite without copying another full canvas. Active-layer sampling stays
  the default.

- Send the actual mouse or pen release to the active desktop tool, including
  the last position, timestamp and reported pressure. Avoid an extra pen Move,
  preserve missing-pressure fallback and ignore unrelated mouse buttons during
  a drag. Wake each Windows Ink queue once per batch while retaining all samples
  up to its existing overflow limit.

- Keep distant Brush and Eraser marks separate through plain-layer composition,
  checkerboard conversion and partial texture uploads. Coalesce nearby dabs
  into at most eight regions per refresh and preserve full refreshes on resize
  and verified restore.

- Reduce masked and adjustment composition work per damaged region. Resolve
  blend opacity once, skip instructions outside the output dependency chain,
  and reuse valid effective-mask caches. Keep validation of all ABI inputs,
  exact blend rounding, and the shared histogram evaluator.

- Queue up to four desktop Brush or Eraser tails within a 32 MiB pixel capture
  budget. A new contact waits only for sufficient capacity when saturated.
  Rebase each contact after its predecessor is acknowledged and rewind failed
  and later provisional contacts without reverting completed siblings. Add a
  stalled-writer regression for four contacts, ordered replay and individual Undo.

- Retain bounding-region capture for native composition. Sparse regions apply
  only to plain Normal stacks so masked and graph-rendered outcomes continue to
  snapshot every pixel the owner recomposes.

- Let the desktop start one Brush or Eraser contact while the previous tail is
  already submitted to the replay writer. Rebase its rollback checkpoint after
  acknowledgment and rewind both provisional contacts if the predecessor fails.
  Keep explicit input takeovers synchronous and make transcript test fixtures
  account for submitted work. Project plain Normal layer stacks into replay
  surface tiles on the worker, capture sparse damage, and limit live CPU
  composition to sparse regions when they save work. Preserve archive format
  and per-contact Undo. Full CI and tablet timing remain pending.

- Make the C++17 native ABI fixture independent of the C++ standard library.
  Keep the origin pointer type assertions and all layout checks. Hosted Windows
  images can run this compile-only fixture with Clang 20 even when the installed
  Visual Studio 2026 C++ standard library requires Clang 22.

- Defer desktop pen-up replay encoding and append to the same background writer.
  A released contact can wait behind an earlier segment without blocking input
  release. Settle the previous contact before another stroke, document mutation
  or replay export. Preserve complete-contact rollback on delayed final write
  failure. Add regression coverage for busy-writer release, successive strokes,
  Undo and a failed final append. Immediate edits and queue saturation can still
  wait. Full CI and physical tablet measurements remain pending.

- Move mid-contact desktop replay hashing, compaction, compression and append to
  a background writer. Capture dirty tiles under the Session and publish in order
  after acknowledgment. Bound in-flight work to one snapshot and buffer up to
  1,024 incoming samples while the writer is busy. Preserve all points, verified
  replay and one contact Undo. Rewind the entire contact after a writer failure.
  Add worker and wait timing counters plus ordered replay and failure coverage.
  Contact completion, buffer saturation and explicit journal boundaries can still
  wait. Full regression and physical tablet measurements remain pending.

- Prioritize continuous painting: batch replay tile SHA-256 input, reuse changed-tile
  digests and borrow little-endian pixel bytes instead of allocating another tile
  for encoding. A bounded Debug microprobe on 64 tiles measured hashing at 65.9 ms
  before versus 37.2 ms after; this excludes the rest of the stroke pipeline.
  Preserve existing recording bytes, compression, pressure,
  stabilization and contact rollback. Defer workspace layout JSON/checkpoint saves
  while painting, including detached-canvas contacts. Expose fixed-size transient
  tool/recording timing counters through existing workbench diagnostics, without
  per-MOVE JSON or file logging. Add byte/hash, bounded cost, timing and layout
  deferral regressions and put remaining synchronous recording stalls first in
  the roadmap. Complete CI, optimized-build continuous-stroke measurements and
  physical tablet acceptance remain pending; this does not claim stall-free input.

- Remove native caption/dialog-border and sunken client-edge style bits from desktop viewports, filtering later framework style changes before Windows applies them. Keep resizing/system-command/minimize/maximize flags, the sizing edge Windows synthesizes for resizable windows, DWM shadow/backdrop/corners and framework activation forwarding. Native title/icon updates no longer toggle WS_VISIBLE in the desktop bridge, avoiding a compositor visibility transition while updating metadata. Leave the legacy GDI frontend's suppression path intact. Expose actual root/detached frame flags and framework focus in programmatic diagnostics and extend native style/activation/metadata regression checks. Resource-limited build and app-native checks passed for caption-free main/floating windows, a dirty-title update and native minimize/restore, with framework focus received. Full CI, physical click-frame capture and Snap/device acceptance remain pending.

- Repair the diagnostic recording fixture exposed by CI at `a3ccbbf`: verify a fresh read-only query leaves recording absent, then explicitly establish a replay baseline before checking that desktop diagnostics add no events. Preserve state/revision/history checks and production behavior. After the maintainer authorized enabling Windows transparency, the app-native query reported the enabled preference and accepted material; a bounded native three-pattern compositor probe observed a 36/255 background response, strong fine-stripe attenuation, zero sampled paper response and unchanged document revision. The temporary backdrop was removed and no Computer Use/input injection was used. Full CI, other-theme/DPI and representative performance acceptance remain separate.

- Add programmatic workbench diagnostics through the existing read-only window-state handler, CLI attachment, MCP and discoverable state nodes. Report configured appearance, cached native negotiation, observed Windows transparency preference and explicit fallback reasons; keep observations in a transient Session slot outside recorded UI, projects, revisions and Undo. Re-observe system settings/theme/composition notifications without per-repaint registry reads. Respect a disabled system transparency preference with opaque surfaces and a localized Settings explanation rather than claiming visible Acrylic. Add a pointer-free report/correlated-renderer-capture script and document that framebuffer PNGs exclude DWM/lower windows. Add read-only/headless/material-policy regressions. Resource-limited desktop build, formatting/repository/whitespace/catalog/script checks and an app-native report/correlated PNG capture passed locally with unchanged document revision; the observed fallback was system_transparency_disabled. No Computer Use or local full suites were used for this verification. Exact-head CI and composed-desktop verification with transparency enabled remain pending.

- Suppress the docking library's passive empty-tab outlines in all seven interaction states, including keyboard focus and opaque themes. The custom group row now owns visible tab backgrounds and borders; this removes residual capsule arcs that remained visible through system glass after the flare cleanup. Keep docking hit areas and group/tab actions unchanged, with no extra rendering resources. Add an actual docking paint-output regression for opaque/glass modes in all three themes. Resource-limited desktop build and formatting/repository/whitespace checks passed; the graphite preview was inspected. Exact-head CI and other-theme/DPI visual checks remain pending.

- Remove browser-tab flare cutouts that produced dark circles/blocks on translucent headers; replace them with bounded, single-pass selected/hover chips while retaining tab actions and group dragging. Extend system glass to the canvas surround and zoom strip, skipping the duplicate Canvas body tint; keep the artwork/checkerboard opaque and preserve the fully opaque disabled/unsupported fallback. No pixel, history, texture or native blur changes. Extend fallback invariants and update the design guide. The resource-limited desktop build and light checks passed; the graphite native preview shows clean tab chips and the translucent surround with opaque artwork/checkerboard. Exact-head CI and other-theme/DPI checks remain pending.

- Make the system-glass workbench more translucent: lower new-profile panel tint from 0.8 to 0.55, allow 0.35–1.0, lighten workspace/header tints and share the frosted header surface with the title bar. Remove duplicate docking-header/tab tint passes beneath the custom group row and brighten existing hairline edges. Preserve explicit opacity preferences, opaque artwork/checkerboard/text/widgets/popups and unsupported-system fallback; no new textures, blur passes or dependencies. Update settings/schema/example/design guidance and extend palette invariants. The resource-limited desktop build passed and the graphite native preview was reviewed with an opaque canvas; exact-head CI and other-theme/DPI review remain pending.

- Repair the window-local pen queue fixtures after adding the native material cache: initialize their independent caches without changing pen samples, pressure/cancel ordering or production behavior. CI at `25514c7` identified the missing fields during test compilation. Full verification remains assigned to the repaired head; prepare a resource-limited desktop preview build without running local suites.

- Add configurable system Acrylic to the main workbench and independent panel windows, using the existing DWM bridge and alpha OpenGL presentation without new dependencies or CPU blur. Search Window Blur and Surface Opacity in Settings; default to a frosted 0.55 panel tint with opaque artwork/checkerboard, text, widgets and popups. Negotiate/cache native support per window and restore the original opaque palette when disabled or unsupported; retain native frame geometry, shadows and corners. Add four-language labels, settings validation, palette fallback and native material/frame checks. Complete CI, native screenshot review and representative GPU-cost evidence remain pending; local checks stay light.

- Correct the failed-Apply UI replay assertions exposed by CI at `06af9f7`: verify each failed registered action retains an auditable failure event with identical state hashes and zero tile changes, rather than incorrectly requiring no event. Preserve unchanged document/history checks and require exactly one successful retry outcome after the failed attempts, including private preview recovery. Clarify this existing recording contract in both correction guides; no production recording behavior or format changes. Local validation remains light; full runtime verification awaits CI.

- Repair the Apply-recovery mask-pairing fixture identified by CI at `98253ff`: use `mask_state`/`update_mask_metadata` rather than private Document fields, and keep legitimate metadata-history changes separate from immutable recovery assertions. Preserve all stale/scope/intent checks without widening visibility. Clear only the matching prior Apply status after a successful explicit retry, retaining unrelated newer messages. Extend retry UI assertions; new CI runtime verification remains pending.

- Preserve Liquify intent after failed Apply without retaining a second image working set: release the native field, staged RGBA/A8 outputs and CPU preview before dispatching the existing revision-guarded action, then retain the bounded transcript and captured owner IDs on failure. Keep only an already-current GPU preview; discard dirty/throttled images. Offer explicit Retry Apply or cold Retry Preview reconstruction; never allocate/replay intent on pointer MOVE or idle frames, never rebase stale sources, and keep Reset/Cancel explicit. Shared adjustments retain parameters, source fences and ready GPU previews, release the CPU display mirror before Apply and expose Retry Apply on failure; successful publication clears only the finished draft/cache. Add four-language labels, released-scope and payload invariants, output-write failure injection, actual retry controls, rollback/journal counts, one Undo/Redo, source/ownership and replay checks. New runtime validation and native captures await CI; local checks remain light.

- Add explicit Retry Preview controls to Liquify and shared adjustments. Keep recoverable composition/display errors separate from fatal Liquify field/sampling errors, retain the existing deformation/transcript/parameters and suppress invalid cached images. Failed attempts do not spin on idle frames; Retry reuses admitted native data, Reset clears the error and a new changed Liquify push can request a fresh bounded preview. Disable Liquify Apply until its preview recovers. Add renderer-failure/explicit-retry/unchanged-source/history/transcript/texture regression gates and four-language labels. Full Windows CI and portable verification passed at `efd3b5e` in run `43985330073`; newer failed-Apply recovery requires its own CI and native captures remain open.

- Avoid native composition for shared-adjustment name-only draft changes: compare borrowed visual intent separately from publication metadata, skip preview creation when only the source name differs and retain a ready color preview across renames without restarting its debounce. Preserve full provider/parameter/visibility/opacity/binding invalidation and normal registered rename revision/Undo behavior. Extend renderer-absent UI and metadata-only Apply/Undo regressions; no dependencies or image buffers are added. Full Windows CI and portable verification passed at `3ab2673` in run `43899917324`; later Retry Preview controls require their own CI.

- Keep Liquify Reset/Apply idle-only across local correction contacts and external Session contacts; defer dirty preview composition during backend contacts without discarding captured intent. Disable shared-adjustment Apply during backend contacts while retaining parameter drafts and the existing shared action guard. Preserve source fences after input advances revision: contact end never silently rebases a stale draft. Add/extend actual disabled-control/contact-continuity, explicit reopen and independent action-rejection regressions without new pixel buffers, native callbacks or per-MOVE work. Full Windows CI and portable verification passed at `3ab2673` in run `43899917324`; later Retry Preview controls require their own CI. Local verification remains light.

- Show Liquify's captured symmetry axes and reflected circular radius cursors with axis-center deduplication and canvas-view mirror mapping. Suppress the ordinary Brush/Eraser cursor and axes while a Liquify draft is open so feedback describes the correction actually being edited; hide invalid/stale draft feedback. Share axis drawing without changing native deformation, pressure, stabilization or history. Add captured-axis/four-view/deduplication/stale/error regressions; full Windows CI and portable verification passed at `ff44d07` in run `43883972758`. Native capture/device evidence remains open; later contact controls require their own CI.

- Reuse Liquify's bounded display-image cache for shared adjustment previews: skip identical checkerboard-composited frames, upload exact changed bounds, retain texture identity and avoid a context-held snapshot forcing full copies. Evict the previous controller/document image on inspector changes while retaining scalar drafts, bounding the active shared-adjustment display cache to one image per UI context. Move the common presentation helper into desktop ownership without changing native pixels, contact routing or document history. Add sparse target, metadata-only, immutable-source, eviction and stale-cache regression gates; preserve existing Liquify display/Reset references. Full composition and comparison remain frame-wide. Display/eviction regressions, full Windows CI and portable verification passed at `ff44d07` in run `43883972758`; representative measured costs remain open. New source increments use light local checks.

- Add named workspace layout Save, explicit Update, Switch, Delete and read-only
  inventory through the Workspace menu, command search/shortcuts, nodes and attached
  MCP. Keep current arrangement autosave separate from 16 bounded snapshots in an
  atomic version-2 workspace file; read legacy snapshots and preserve invalid or
  unsupported files. Recheck native/local contacts before switching, retain draft
  values and document revision/history, and publish layout/inventory only after
  successful persistence. Add storage, migration, failure, contact, draft and
  transport gates, four-language entries and English contracts. Keep the broader
  Painting/Layout/Video decomposition and staged asset/video acceptance in the
  roadmap without adding video capabilities or moving source. Repair a baseline
  shared-controller test to unwrap its required optional action schema and validate
  the complete group-query provider against its state schema, retaining adjustment
  parity with the canvas hierarchy. Full Windows CI passed at `6703685`
  ([run 43882360623](https://github.com/kiochan/MiCoPi/actions/runs/43882360623));
  native captures and physical-device evidence remain pending.

- Publish a Windows x64 portable development ZIP and SHA-256 sidecar to Actions for 30 days only after all main CI checks and extracted-package verification succeed. Reuse the same tested executables and native DLLs in clean staging, add app-local x64 MSVC redistributables and commit/run/hash metadata, and retain default plugins, global/owner-scoped catalogs, guides and verified license notices without personal configuration. Fix packaging to admit declared plugin catalogs with owner-relative path validation; add fixture coverage for missing/escaping catalogs and runtime admission. Document downloads in all four READMEs and English development/ownership guides. Full Windows CI, extracted CLI/plugin/catalog/painting/replay checks and ZIP/checksum uploads passed at `6703685` in run `43882360623`; later preview/feedback increments require their own CI results.

- Fix shared-controller public state schemas to admit explicit raster bindings and null generated-node IDs, including unbound controllers. Add a Session/state/workflow regression for the CI failure in shared-adjustment transport checks; correct its optional action-schema and complete group-query inspection. Full desktop/headless and shared-adjustment transport checks passed at `6703685` in run `43882360623`.

Implemented changes since 0.21.0, grouped by their current behavior. Git history retains the individual commits and intermediate design iterations.

### Painting and document editing

- Add source integration for explicit shared adjustment controllers: optional legacy-omitted raster bindings, targeted/unbound versus affect-below scope, stable controller-ID evaluation after each source filter chain and before its owner/group gates. Reuse native color kernels and masks without changing raw owners; preflight root-only placement, missing targets, complete hidden declarations and bounded graph expansion. Share existing create/set/query/state/nodes/MCP/headless, one Undo/revision/outcome and strict project/replay metadata. Add fenced read-only PNG preview with resolved Apply intent and immutable candidate plan/color slots, plus owner-scoped binding controls, cached debounced preview, Cancel/Apply and target selection. Add source/mask/order/persistence/rollback/outcome/UI/JSONL/MCP gates and an example; connect the cached texture to Canvas and register the smoke in CI. Add combined bound-adjustment/Liquify preview, raw-owner, stale-source and one-Undo gates. Runtime CI, native captures and measured end-to-end costs remain pending.

- Bound Liquify desktop preview uploads with one reusable converted CPU image (at most 64 MiB pixel payload), shared immutable full uploads, unchanged-frame suppression and exact changed display rectangles for partial updates. Retain full composed-frame comparison so filters/ancestor effects cannot leave stale pixels; replace rather than mutate a still-shared upload image. Native no-op points do not schedule composition, Reset refreshes immediately and stale sources remain hidden. Add cache/patch/sharing/input invariance, actual texture-delta, protected-owner, grouped project and imported DLL-free raw outcome gates. Full composition remains synchronous; compositor, CPU cache, transient patch and GPU payloads are documented separately and measured latency/peak memory remain pending CI/device evidence.

- Refine Liquify contact costs by partitioning the four admitted dirty unions into exact disjoint row bands/runs before immutable-owner sampling, avoiding repeated pixel work at overlapping/symmetry-axis regions without spanning distant arms. Store each one-to-four-arm intent inline and reserve its bounded transcript once, retaining existing JSON wire arrays and reporting transcript payload through the shared plan/preview schemas; Reset reuses storage. Show the captured artist layer names and four-language linked-mask policy. Add independent rectangle coverage, sparse/overlap/wire, transcript-reuse and batched/incremental preview parity gates. Runtime and measured latency remain pending CI; full preview composition remains full-frame in this stage.

- Seed the Liquify test fixture's directly written raster tiles into its verified journal before rollback/outcome assertions, and assert the baseline replay matches the document. Latest CI passed 1,269 tests but three Liquify cases restored the fixture's stale all-zero journal sources; retain their full raw/history/rollback assertions. The corrected baseline passed full CI at 74726fb (run 42453627144); later feature heads require their own validation.

- Correct the new Liquify smoke step's workflow indentation so GitHub can schedule its runtime validation. The initial integration push failed before creating jobs; no runtime result was produced by that run.

- Connect multi-layer Liquify source integration through registered plan/PNG-preview/atomic Apply actions, generated nodes, MCP/headless and a desktop open command. Capture exact raster IDs and linked raw masks with source revision, lock, renderer and bounded cost admission; preserve selection, unlinked masks, hierarchy and affine Repeat. Cache one native field and initialized outputs, batch typed input into up to four dirty unions, sample immutable owners into reused ROI storage, reset in place and publish one history group/revision/verified outcome with rollback. Add themed four-language canvas controls, native packet pressure/stabilization, reflected view/symmetry displacement, radius feedback, throttled composition with partial-upload texture reuse and Reset/Cancel/Apply. Add owner/history/preview/late-native/post-render rollback, synthetic input/control and JSONL/MCP CI gates. Align optional capability tests with the painting package key and expose sampler discovery. New runtime validation, native captures, group/mask artist matrix and measured large-canvas costs remain pending; synchronous preview composition is still full-frame; bounded display uploads are described above.

- Fix the remaining brush-preset rejection test to use the shared required-key constant after its rename. Latest CI stopped compiling that test before runtime checks; this correction retains the same twelve-key rejection coverage. Runtime revalidation awaits CI.

- Add an internal native inverse-displacement field prerequisite for multi-layer Liquify. Compose local weighted pushes over an immutable old map, accept at most four jointly evaluated arms with duplicate suppression and normalized overlap, interpolate partial edge cells and report separate dirty rectangles with halos. Bound dimensions/node counts and caller-capped field/workspace payload, reserve fallibly once and stage each update before node publication; retain buffers on clear and reject invalid updates without changing the map. Add independent polynomial/compound/symmetry, identity/edge, local-region, budget/rejection and buffer-reuse cases. Add immutable full-source RGBA/raw dense or uniform A8 region sampling through a separate optional versioned DLL table, with startup prefix/callback negotiation and cached handle lifetime. Share existing Q16 premultiplied affine math, preserve raw identity/hidden bytes and output padding, use transparent/reveal exterior, and reject invalid spans/aliases before writes. Add Rust/C/C++ layouts, native independent sampling/ROI/exterior/rejection references and host lifecycle tests. Runtime tests await CI; source integration is described above; its runtime/artist acceptance remains pending. This source prerequisite does not expose a usable Liquify tool. Document exact scope, memory arithmetic and remaining delivery gates.

- Add fenced read-only Threshold/Posterize PNG previews with complete direct-parameter/output schemas, cost metadata and existing revision-guarded Apply actions. Share immutable staging, native capability/lock admission, hidden-byte restoration, once-only selection and graph/mask composition. Add queued desktop open commands and typed cached drafts with shared integer controls, default/reset 128/4, debounced texture reuse, Posterize 256 identity skipping, stale-source/contact guards and Apply/Cancel. Register commands/nodes/MCP/headless discovery and four-language labels. Add masked soft-selection exact PNG/Apply, immutable state/history, default/headless/atomic/capability/contact, actual-click Reset/Undo/Cancel/stale/identity/layout and JSONL/MCP cases; extend the optional capture script and add an example. Runtime validation, native screenshot review and measured costs remain pending.

- Integrate registered Threshold/Posterize source nodes and affect-below adjustment layers with typed quantization intent, native capability preflight for every declaration, stable color-intent slots, linked/free graphs and fenced node histograms. Share local slider/numeric/Reset controls across source and adjustment drafts, derive fitting from appearance metrics and localize four languages. Retain mask/group/Mix boundaries, raw pixels, one Undo/outcome, project compatibility and DLL-free replay; omit the optional quantization tail on older effects. Complete adjustment output schemas for HSL and quantization and typed-provider creation menu entries. Add source/adjustment/mixed-slot/mask/provider/rollback/contact/project/outcome, four-language reset/layout and JSONL/MCP cases, plus an example and aligned guides. Direct cached previews are described above; runtime verification, native captures and end-to-end measurements remain pending.

- Add an independent optional `micopi_quantization_v1` native prerequisite for Threshold/Posterize plan rendering and bounded histograms. Retain the complete HSL-compatible callback layout under a separate negotiated symbol, adding prepared kinds 12/13 while old APIs reject them. Share pure integer kernels between DLLs, prepare bounded stack tables once per callback and retain typed masks/HSL/LUTs, cropped output, complete declaration validation and alias rejection. Cache startup discovery and publish capability-only inventory. Add Rust/C/C++ layout, native reference/ROI/bin/invalid/alias/mixed-order and host prefix/live-callback tests. Typed document nodes/adjustments are described above. Runtime validation, persistent native prepared caches and measured costs remain pending; direct reversible previews are described above.

- Add native `layer.threshold` (integer level 0–255, default 128) and `layer.posterize` (2–256 per-channel levels, default 4). Compare unrounded encoded weighted luminance with integer cutoffs and prepare a cold 256-byte quantization table; preserve alpha/hidden RGB without image allocations, dependencies, ABI or legacy mode changes. Register idle-only atomic pixel permissions and four-language schema discovery across commands, workflows, MCP and headless. Add all-level/all-byte palette references, threshold boundary/lattice tests, selection/lock/mask/contact/Undo/outcome cases, actual post-edit atomic rollback, default workflows and transport bin parity. Document exact arithmetic, bounded costs and ownership. Direct runtime verification passed at `d27f03a`; the subsequent non-destructive integration is described above and awaits CI. Direct cached previews are described above; end-to-end measurements remain pending.

- Correct the tonal desktop regression fixture to create a transparent canvas before its half-alpha fill. Assert the exact source bytes before testing preview, Apply and Undo; retain the independent expected output instead of treating source-over fill as replacement. CI exposed the fixture mismatch; runtime revalidation remains pending.

- Register native `layer.grayscale` with optional 0–100% strength (default 100), idle-only pixel permission and existing encoded weighted-gray arithmetic. Use an exact integer full-strength path and unchanged legacy floating partial interpolation, preserving alpha/hidden RGB without image allocations, dependencies or ABI/format changes. Retain once-only selection clipping, pixel/transparency locks, position-lock permission, separate A8 targets, one changed Undo/revision/outcome and true post-edit rollback. Add bounded RGB/four-alpha integer references, unrounded partial witnesses, source-filter parity, lock/mask/contact/history/replay tests and default workflow/JSONL/MCP bin checks. Add four-language discovery, English contracts and plan/overview/ownership updates. Add fenced `layer.grayscale.preview` PNG/cost/Apply results through the shared immutable color pipeline, plus `layer.grayscale.open` desktop queue admission. Extend the cached color draft with Strength/Reset/Apply/Cancel, default/reset 100%, neutral 0% fast path, stale-source and contact guards. Add masked soft-selection PNG/Apply parity, immutable state/history, default/headless/atomic queue, actual-click reset/Undo/cancel, four-language narrow/large layout and JSONL/MCP preview cases. Extend the optional native capture script; runtime, actual screenshot review and end-to-end measurements remain pending.

- Add fenced read-only `layer.brightness_contrast.preview` with complete parameter/output schemas, native ordered filter staging, PNG/cost metadata and the existing revision-guarded Apply action. Share HSL/tonal source validation, permissions, bounded scratch, hidden-byte restoration, selection mixing and graph/mask composition through one admitted immutable Session loan, preserving the HSL public request/result and capability errors. Keep pixel math in DLLs, query revisions/events unchanged and contacts unfinished; tonal staging requires no new ABI. Add masked soft-selection/lock/PNG/Apply/Undo/fence/contact and JSONL/MCP parity cases, a tiny example and four-language title. Desktop coupled controls are described under Workbench; runtime verification, native capture/review and end-to-end measurements remain pending.

- Register native `layer.brightness_contrast` with optional percent schemas, idle-only pixel access, a cold 256-byte lookup table and existing brightness-then-contrast byte arithmetic. Share the unchanged pure filter function between independently compiled painting/compositor DLLs, retaining mode IDs, legacy results and source/adjustment behavior without dependencies or ABI changes. Preserve alpha/hidden RGB, once-only selection clipping, pixel/transparency locks, position-lock permission, raw masks, one changed Undo/revision/outcome and true post-edit atomic rollback. Add all-byte/four-alpha integer references, coupled-order/malformed inputs, source-filter parity, lock/mask/contact/Undo/replay tests and tiny workflow/JSONL/MCP bin checks in the existing color smoke. Add four-language command discovery, English contracts, all root README summaries and plan/ownership updates. Desktop coupled controls are described under Workbench; runtime, native capture/review and measured end-to-end costs remain pending.

- Correct the HSL failure-injection baseline after CI for `3122ec9`: capture full Session state after installing the intentionally limited renderer, so capability changes caused by the fixture are distinguished from preview mutations. Keep complete state, raw/composed pixels and journal invariance checks, including a private output write followed by render failure. That CI passed 1,204 desktop tests, including the other new read-only preview/Apply/PNG/contact regressions, before this single fixture mismatch. Corrected runtime and downstream native/headless/transport checks remain pending.

- Repair the standalone native HSL legacy-rejection fixture after CI for `d0e77c1`: negotiate the exported histogram API/version/complete tail and invoke its public callback instead of reaching a private sibling function. Retain the exact unsupported-instruction error and untouched result assertion without widening production visibility. That CI passed all 1,200 desktop tests and SDK/native DLL checks before native test compilation stopped; corrected native kernels, cost probes and downstream headless/transport checks remain pending.

- Add registered read-only `layer.hue_saturation.preview` with complete HSL/scope schemas, document/revision/active-raster fences, native HSL and once-only selection mixing, PNG/MCP image output, bounded pixel scratch accounting and a revision-guarded existing Apply command. Share borrowed graph/mask/adjustment composition with owner previews while permitting position-locked color edits and preserving pixel/transparency locks. Keep raw storage, committed composite, caches, history, revision, events and contacts unchanged; do not create a native command instance or add work to pointer MOVE. Add masked/filtered/soft-selection Apply/Undo/replay, PNG/schema/node discovery, stale/lock/target/contact regressions and JSONL/MCP preview parity. Add four-language command titles, an English automation example and ownership/contracts documentation. Runtime checks await CI; desktop draft integration is described under Workbench. Reviewed captures and end-to-end memory/latency evidence remain pending.

- Repair three regression fixtures identified by CI for `3c2dd29`: supply stable pipeline step IDs so the HSL adjustment test reaches a real invalid-layer failure after a successful edit, then verify rollback, unchanged revision and no committed steps; include the registered HSL image definition in exact discovery; and retain native-owned provisional child revisions while checking one outer atomic publication. Align the JSONL/MCP revision smoke with that publication contract and document why forwarded observations can exceed the outer revision. CI passed 1,197 desktop tests and native DLL/SDK layout checks before these failures. Corrected regressions, downstream transport checks and the separate HSL cost probe remain pending CI.

- Extend the ignored Release histogram CI filter with native HSL dirty-region and sampling cost checks on 1024/4096-square sources. Measure padded 32/256-square ROI callbacks and 4,096/65,536 sample grids with opaque exported function pointers, first/nine-warm median/p95 timing and zero callback Rust allocation assertions. Compare every pixel/bin against an independent integer half-turn reference, retain output pointer/capacity/header/padding and full source-integrity checks outside timers, and report only the first bad ROI pixel on failure. Reuse the existing test-only allocator and serial CI path; add no production behavior or dependency. Document source/scratch bounds and callback-only scope. Runtime numbers, host/Session/GPU/physical-device latency and full-frame/process-peak measurements remain unverified.

- Repair two legacy native sampler/mask-effect test constructors after CI for `5d7bb11` by explicitly setting the new optional HSL capability to absent. Preserve all compatibility, failure and pixel assertions. SDK C11/C++17 layouts and native DLL compilation passed; host test compilation stopped before runtime checks. Corrected fixtures and new HSL document integration await CI.

- Add registered non-destructive HSL source nodes and affect-below adjustments with bounded binary64 intent, partial patches, all-declaration capability admission and local four-language controls. Cache independent HSL parameter slots alongside variable-width Levels/Curves tables, including unused declarations; share immutable parameter loans through dirty composition, merge/bake and transform-preview paths, plus fenced source/actual histogram projection. Retain raw pixels, Normal/group/Pass Through/mask strength, idle admission, atomic Undo/rollback, projects and DLL-free verified outcomes; omit absent HSL adjustment intent from legacy metadata. Hoist hue normalization into native parameter preparation without adding dependencies or per-MOVE JSON/discovery. Add mixed-slot/primary-color, cache reuse through drawing/observation, masks/group/patch/persistence/rollback/unsupported/contact and local reset/four-language layout references; extend the tiny JSONL/MCP smoke to source and adjustment paths. Update schemas, examples, all root READMEs, English contracts and plans. New runtime, reviewed captures, Colorize and measured dirty-region/large-image costs remain pending; direct preview contracts and desktop drafts are described separately.

- Correct direct HSL contracts exposed by CI for `75c9a2f`: normalize standalone document-atomic native frames to one outer revision instead of counting host-loan/child revisions twice; retain provider result fields and nested pipeline ownership. Keep the existing explicit Pixels-versus-mask painting target boundary and test rejection before selecting Pixels for a color edit. Preserve failed-action provenance and raw-sample flushing while input remains active, then continue Move/Up and verify replay instead of asserting no journal activity. That CI passed 1,186 desktop tests, including the corrected histogram click fixture, before these three failures. Corrected direct HSL and newer native/document integration runtime checks remain pending.

- Add the independent optional 24-byte HSL plan ABI with mandatory render/histogram callbacks and bounded fixed-stride binary64 parameters. Share pure scalar HSL math between painting/compositor DLLs without adding dependencies, retaining direct-command bytes and existing renderer delegation. Validate all parameters/instructions, capacities and output aliases before writes; integrate kind 11 only in negotiated color-plan evaluation, including masks, master/channel tables, cropped padded output and bounded observation. Keep legacy entry points rejecting kind 11. Cache complete startup negotiation and expose native inventory capabilities as a prerequisite for the typed document paths described above. Add Rust/C/C++ layouts, independent/mixed pixel and histogram references, invalid-unused/alias/null/capacity/legacy tests and host malformed/future/live-DLL discovery checks. Document ownership, work bounds and pending results. Typed source/adjustment and preview integration are described above; complete runtime and measured-cost results remain pending.

- Repair node histogram click-fixture timing after CI for `54225ae`: settle each newly opened source/node/port popup before reading item hit boxes, and identify missing controls in fixture diagnostics. Preserve all actual input/output clicks, expected bins, shared-cache identity and read-only state/history/outcome assertions. That CI passed 1,184 desktop tests before the missing-hit-box fixture failure; corrected UI and downstream native cost/headless/transport checks remain pending.

- Add native `layer.hue_saturation` with bounded hue/saturation/lightness schemas, alpha and hidden-RGB preservation, achromatic handling and encoded-byte HSL rounding. Share command forms, configurable bindings, workflow nodes, pipelines, JSONL and MCP through the registered action. Retain host selection clipping, pixel/transparency locks, position-lock permission, tiled Undo, atomic rollback and verified outcomes. Add optional native `requires_idle` contribution metadata: reject contacts before instance dispatch and propagate shared frontend admission through declared wrappers while preserving legacy defaults. Add independent primary/gray/512-color references, Session selection/lock/contact/history/rollback checks and a tiny JSONL/MCP/workflow smoke. Run native-paint kernel tests in CI alongside other SDK/plugins. Update four-language titles, root READMEs, English contracts and plans. The non-destructive HSL and direct preview paths are described above; complete runtime validation and measured large-image costs remain pending.

- Add a complete optional 24-byte histogram plan tail over the compatible raw-sampling prefix. Observe immutable prepared graphs at bounded centered-grid points with fixed result/instruction buffers and one private validation pixel, avoiding image/row copies. Share unchanged instruction arithmetic in an inlined evaluator while retaining legacy renderer delegation; validate all declarations, typed coverage, loans and output disjointness before publication. Cache capability negotiation, expose inventory and validate exact deterministic grids/counts for both raw and plan results. Add SDK/C layouts, independent invert/thin-grid references, masked/LUT render agreement, failure/alias/future-prefix and host compatibility/corruption/DLL fixtures. Document native bounds and pending measurements honestly. Extend `histogram.query` with explicit source/actual node image ports, captured document/revision fences and scope metadata. Discover both view graphs atomically through `graph.read`; materialize disabled flat-filter bypass without changing editable source IDs. Redirect only a private output, retain color-table storage indices and borrow matching caches plus effective masks with once-only opacity. Preserve document pixels, graphs, history, revisions and outcomes; reject coverage, missing/stale selectors and live contacts. Add source/actual, mask/Pass Through, mixed-LUT cache, pipeline/workflow and JSONL/MCP references, four-language command titles and an English example. Explicit node chart controls are described under Workbench; complete runtime/cost checks and reviewed captures remain pending.

- Repair histogram transport smoke after CI for `4d9e048`: keep success-only JSONL parity batches separate from intentional rejections, check each JSONL failure/unchanged revision and stop boundary independently, and retain both MCP error-code plus before/after-state assertions. Preserve exact/sampled bins, locked raw scope, workflow and replay checks. That CI passed 1,157 desktop, 852 headless, 55 compositor, 99 painting and 11 SDK tests plus runtime/adjustment transport before the fixture incorrectly treated the expected first JSONL rejection as a suite failure. CI for `4ffa90d` subsequently passed the corrected histogram and channel Levels transport checks; specialized picker/cost increments retain separate pending validation.

- Add an optional complete 40-byte channel Levels native API tail over unchanged 16/24-byte prefixes. Compile master-then-R/G/B tables with existing native Levels math, fixed stack buffers and three-table rendering; retain scalar callback rejection of channel instructions. Cache explicit preparation/render callbacks and expose inventory capability, preflight every range/header/capacity/alias before writes, and withhold failed adapter output. Add Rust/C/C++ layouts, independent all-byte/order references, late-invalid-channel/output-preservation/alpha/legacy tests and host decoder/adapter/DLL fixtures. Integrate optional typed R/G/B ranges after the five legacy master parameters, retaining old bytes and one-table rendering for identity channels. Share complete provider/partial action/output schemas, source/adjustment controls and channel-aware cached histogram charts, explicit reset patches, hidden/disabled capability admission and variable-width cache offsets. Preserve raw pixels, masks, typed contact reuse, atomic rollback, compound Undo, projects and DLL-free verified outcomes. Add independent Session, cold-cache, source/adjustment pointer-reuse, real reset/Apply and layout references; extend JSONL/MCP/project/replay smoke to eight tiny cases. Correct the hand-written input-128 red witness to 91, matching two-stage byte rounding and the independent all-byte reference. New runtime, reviewed screenshots and performance measurements remain pending; per-node/input queries and chart controls now share the explicit published-scope contract. Local lightweight and pending CI runtime checks are reported separately.

- Add read-only `histogram.query` through Session, command search, schema-derived nodes, JSONL and MCP. Use an independently negotiated cached native histogram API, immutable pixel loans and at most 65,536 centered-grid samples with exact/approximate metadata, nonzero-alpha RGB counts and an explicit aggregate. Require stable IDs for raw raster scope; retain composite scope, locks, active-contact rejection and unchanged revision/history/events. Validate headers, capacities, aliasing and output count relationships before publication. Add Rust/C/C++ layouts, independent native/host/Session references, a tiny JSONL/MCP smoke wired to CI, four-language command labels, examples and English contracts. Runtime validation awaits complete CI; shared manual chart overlays are described under Workbench. Complete delivery validation remains pending.

- Fix Curves compilation found by CI for `a5d72b5`: format generated-view channel labels with owner-aware translated strings and match the explicit table-budget error without requiring `Debug` on C ABI instructions. Retain the exact rejection assertion and existing SDK layouts; runtime Curves checks remain pending CI.

- Preserve `renderer_missing` admission when opening a project that requires composition in a core/replay-only profile. Check the existing renderer requirement before provider-node lookup or cache preparation, retaining the original Session on failure and DLL-free replay inspection. Add a minimal-profile project/replay regression without weakening the transport smoke expectation. CI for `e2f6715` passed 1,121 desktop and 826 headless tests, native kernels/probes and Levels adjustment transport before exposing the error-order regression in mask playback; this repair and newer Curves code await CI.

- Register typed master/R/G/B Curves source nodes with bounded allocation-free native preparation, ordered byte-point schemas, linear/smooth interpolation and explicit master-then-channel mapping. Extend the optional Curves API with complete channel rendering while retaining preparation-only compatibility and rejecting partial tails; legacy/Levels callbacks keep rejecting the new instruction. Share bounded variable-width Levels/Curves caches with transactional rebuild, source-storage table indices, all-declaration capability/budget checks, linked/free graphs, structural projections, masks, contacts, Undo, projects and DLL-free outcomes. Add independent native/Session/cache references and mixed transport smoke, four-language labels and English contracts. Add true affect-below Curves adjustments through shared commands/state and a strict optional intent tail, rejecting mixed effects while preserving scalar/Levels metadata. Merge nested channel patches, replace point arrays, reset providers and retain Normal opacity/owned masks, root/Isolated/Pass Through scope, painting targets and compound outcomes. Extend Session/pointer-cache and independent seven-case adjustment transport/replay references. Node-aware chart controls, visual validation and measurements remain pending; runtime verification awaits complete CI.

- Track the exact registered image definitions, including Levels and Curves, and measure Levels layout from its child editor scope rather than CentralPanel's viewport-sized minimum. Retain narrow/wide, four-language and large-metric width/height assertions with explicit failure diagnostics. CI for `ce25b7f` passed 1,113 desktop tests including all seven new Levels source-node Session references and found these two stale fixture expectations; corrected UI/discovery and the newer adjustment integration remain pending CI.

- Add real affect-below Levels adjustments through the existing catalog/create/set/get/state contracts, with partial nested parameter merging, provider switching, dedicated local draft controls and root/Isolated/Pass Through scope. Reuse native cached LUTs with once-only Normal opacity/A8 mixing, keep the active painting raster and source pixels unchanged, and validate hidden/bypassed capability declarations before publication. Extend version-3 adjustment records with an optional strict Levels intent tail and neutral legacy anchors; omit the tail for scalar records to retain their bytes and reject ambiguous definitions. Accept integral numeric byte endpoints consistently with schemas. Preserve compound Undo, atomic/cache rollback, project loading and DLL-free verified outcomes. Add six Session regressions, broaden independent adjustment transport/replay smoke to six cases and update three conditional public parameter schemas, English guides, ownership, roadmap and four READMEs. Local lightweight checks and new runtime verification are reported separately; Channel/node-observation integration awaits full validation; broader adjustment blending/clipping remains planned.

- Correct the adjustment transport fixture's stored multi-selection to the empty canonical single-active-layer form. A singleton ID array is rejected by project validation; preserve all raster/reference, ownership and outcome checks. CI for `88b7a48` passed 1,106 desktop and 813 headless tests, native kernels/probes and basic JSONL/MCP parity before reaching this malformed fixture. Corrected adjustment transport and the newer Levels integration remain pending CI.

- Add dedicated source Levels controls grouped into Input/Output sections with grayscale ramps, drag-editable numbers, local validation feedback and Reset Levels. Keep edits in the draft, retain schema editors for custom aliases, localize owner-aware labels in four languages and derive node fitting from configured appearance metrics. Add actual-click reset and narrow/wide default/large-metric layout regressions. Share the controls between source nodes and adjustment drafts; runtime and screenshot checks remain pending CI.

- Correct the analytic-tip native rejection fixture to pass the 80-byte options prefix at the proper nesting depth. CI for `80bcc11` passed 1,104 desktop tests with nine ignored, then found this test-only compiler error before native runtime checks; corrected native and complete runtime verification remain pending.

- Add registered Levels source nodes to linked Layer Filters and free image graphs, with typed byte endpoints/gamma, shared schemas, four-language labels and read-only Actual Composition feedback. Compile stable declared LUT indices, preflight every parameter/provider including disconnected or disabled definitions, and install bounded shared native tables with document plans. Reuse unchanged caches, retain exact cache/provider state across rollback, rebuild on project attachment and preserve raw pixels through Undo/projects/verified DLL-free outcomes. Normal painting, mask composition, previews and supported merges borrow prepared tables without per-MOVE preparation or per-pixel powers. Preserve legacy scalar IDs/arithmetic and old metadata; retain the optional 16/24-byte native API and explicit old-provider rejection. Source drafts remain local, Levels edits preserve active contacts and automatic preview pauses during contacts. Add seven Session regressions and extend linked-graph JSONL/MCP/GUI parity/structural/persistence smoke coverage, alongside native/ABI/cache references. Local lightweight checks pass; full runtime validation remains pending CI. Channel/node-observation integration is implemented in source with validation pending; adjustment integration is described above.

- Expose the brush-tip schema module within the host crate so shared action validation can compile. CI for the analytic-tip increment passed native compilation and ABI checks, then stopped at this host visibility error before runtime tests; corrected runtime verification remains pending.

- Add analytic Brush/Eraser tips: round or square shape, 25–100% short-axis ratio and a fixed clockwise angle, shared by RGBA and raw A8 contacts. Preserve pressure, stabilization, Flow, stroke-opacity limits, selection and alpha-lock behavior; retain exact default circular arithmetic and omit default geometry from old recording and preset bytes. Negotiate an optional 80-byte native options tail, reject unsupported geometry before contact writes or intentional tool transitions, cache trigonometry at contact setup and bound spacing by the short axis with a 0.5-pixel minimum. Add metric-driven four-language controls, nominal pressure/zoom-aware cursor contours, preset badges, searchable defaults and configurable angle commands/macros. Extend scalar presets with three optional fields while keeping twelve-field bundles readable and resetting their geometry to circular defaults. Expose resolved state/capabilities and schema-derived nodes to MCP/headless; preserve atomic parameter rollback and DLL-free outcome replay. Add SDK/C layout, independent native pixels/coverage, Session/storage/UI/transport regressions and a bounded synthetic cost probe in CI. Lightweight local checks are reported with the commit; full runtime, measurements and physical-tablet/screenshot checks remain pending.

- Settle deferred typed-ink composition before comparing preset contact-rejection snapshots. Preserve the full raw pixel, composed surface, history, parameter and transcript assertions; a rejected action may materialize the same already-painted surface at its replay boundary. CI passed 1,073 desktop tests and exposed these two stale fixture baselines; corrected execution remains pending.

- Add a bounded versioned user Brush/Eraser preset library in settings.json, separate from immutable plugin tools. Capture all twelve scalar/dynamics fields while preserving both artist swatches; bind exact contribution owner/tool IDs and resolve native fallback/capabilities before one checked tool transition. Share cached query, save/update/delete/apply, merge-import, selected-export and explicit reload actions/state across UI, nodes, MCP and headless. Preserve contacts by rejecting file effects until idle; keep Apply atomic without adding document Undo or replay metadata. Validate complete data-only bundles and fresh import IDs before atomic profile replacement/cache publication, retain unknown settings fields, guard stale library tokens and protect profile aliases from export. Add virtualized searchable four-language cards, JSON pickers/prefilled commands, library-only settings synchronization, bounded storage/Session/UI/transport regressions and DLL/profile-free outcome replay. Tests are authored; full runtime verification remains pending CI. Sampled/textured tips and broader brush dynamics remain planned.

- Add explicit-ID raster alignment, center distribution and equal edge spacing through contact-safe plans and one idle shared action. Use native raw-alpha bounds, six edge/center modes, Targets/Canvas alignment and deterministic signed integer center/gap distribution; carry only each target's owned linked masks, including disabled masks, without expanding links or changing painting selection, adjustments or transform recipes. Preflight all targets and conservative 192 MiB staging, publish changed owners under one raw Undo/revision/outcome, and record captured source boxes/offsets without rescanning moved pixels. Add a four-language metric-driven Layers menu with stale-source fencing, corrected linked-transform feedback, typed node/MCP/headless outputs, independent numeric/ownership/rollback/contact/UI references and tiny transport/replay checks. Add horizontal/vertical equal edge spacing with fixed endpoints, leading-edge/stable-ID ordering, independent half-away rounding and documented negative-gap overlap. Extend unequal-size/tie/permutation, linked-mask/Undo/replay, guarded contact/failure, actual menu-click and rational JSONL/MCP cases. Runtime verification remains pending CI; key-layer references remain planned.

- Add real non-raster adjustment stack items using registered Invert, Grayscale, Brightness, Contrast and Saturation filters, Normal premultiplied affect-below mixing and optional owned A8 masks. Preserve raster storage, painting selection, partial alpha, isolated/Pass Through boundaries and source Layer Filters; global filter bypass retains group gates. Add bounded version-3 mixed-tree metadata and version-2 mask owners with monotonic committed identity floors and exact atomic/replay restoration, retaining old recording hashes and the raw A8 codec. Share catalog/query/get/create/set/move/delete/inspect contracts with schema-derived nodes, MCP and headless; validate provider schemas and complete hidden/disabled renderer plans before publication, with no per-MOVE lookup. Support one reversible edit per adjustment operation plus group copy/delete and raster insertion/reordering; guard unresolved bake, ungroup, transfer, batch and copy-transform domains. Add four-language stack controls, explicit local drafts and mask snapshots, independent engine/Session/UI references and bounded JSONL/MCP/DLL-free replay smoke coverage. Tests are authored; full runtime validation remains pending CI. Clipping, other adjustment blend modes and broader editing integration remain planned; Levels/Curves integration is described above.

- Add whole-owner and exact-set linked affine Free Transform through the existing actions, plans, schema-derived nodes, MCP and headless clients. Resolve explicit stable raster/mask IDs without implicit link expansion; use one union of RGBA alpha and raw A8 support, one pivot/matrix, transparent RGBA and revealing-white raw-mask exterior. Carry disabled linked companions while preserving unrelated/unlinked/group masks, filters, flags, selections and painting targets. Preflight all owners, locks, callbacks and a 192 MiB output ceiling before staging; publish raw planes and a bounded captured repeat recipe under one Undo/revision/outcome with rollback and DLL-free replay. Retain legacy recipe bytes and unmasked perspective, validate captured mask pairings on Repeat, and guard owner Copy Repeat/perspective plus remaining masked selection/outline and group-mask domains. Add contact-preserving four-language drafts, exact queued source fences, known local view rebasing and cached union bounds; isolate preview composites/effects under separate 64+64 MiB limits without cloning the document or changing its caches. Extend the optional raw-A8 table with neutral-support bounds while retaining its sampling prefix. Add engine/Session/UI/native/transport references, old-guard alignment, English contracts and aligned READMEs; tests are authored and runtime validation remains pending CI. Manual screenshot/tablet checks and broader mask integration remain separate.

- Add independent brush/eraser Flow and an opt-in per-stroke opacity limit for RGBA and raw A8 painting, retaining the default per-dab arithmetic, pressure curves, stabilization, frozen selection clipping and existing contact finish behavior. Accumulate sparse 16-bit influence and recompose live against immutable host Undo originals; apply fractional selection once and preserve alpha-lock/eraser rules. Negotiate the optional SDK 1.3 tool-options/origin-loan tails without changing ABI 1, reject unsupported modes before contact writes, and keep original-tile loans synchronous and cached. Bound active coverage to 32 MiB and retained coverage to 512 KiB per cached instance, plus indexing/descriptor metadata; reuse touched tiles without a second original frame or per-MOVE JSON. Expose validated settings, complete public tool state/capabilities, shared action schemas, a Glazing Marker preset and four-language controls. Add Rust/C/C++ ABI fixtures, native, host, Session, actual-input, transport and DLL-free replay regressions, an independent pixel reference and a bounded synthetic native-contact measurement in CI. Desktop/headless/native checks and the bounded native probe passed CI; corrected stroke transport verification remains pending. Physical-tablet and screenshot checks remain separate.

- Add persistent, strict versioned raster layer links with Link/Unlink controls, canonical public state and schema-derived action/state nodes. Keep painting and multi-selection independent; preserve relationships through stable-ID structural projection while copies/fresh replacements start unlinked and consumed singleton sets disappear. Extend existing Move/nudge with exact explicit layer arrays, all-owner lock/visibility/mask/idle/capability admission and a checked 192 MiB output ceiling before native allocation. Capture linked desktop targets at Down, stage all RGBA/owned-linked-A8 outputs before one raw history group/outcome, preserve unrelated data and contact streams, and retain default single-owner APIs/legacy metadata bytes. Add engine, Session and actual-input regressions, four-language feedback and English contracts; linked Free Transform is described above and align/distribute remain planned. Complete runtime results are tracked in CI, separately from authored tests and pending manual/tablet checks.

- Support whole raster-owner integer Move with linked raw masks, independent stable-ID mask Move/nudge and selection-outline movement through the existing shared commands. Auto prioritizes the selected painting mask; explicit mask IDs override preferences without changing active/selected layers or painting targets. Reuse native RGBA/A8 samplers with transparent/neutral-white clipping, complete source/capability/lock/idle admission, one raw-only compound Undo/outcome and exact rollback. Preserve unrelated buffers, filters, selections and repeat recipes; retain generic opaque geometry guards and legacy unmasked event context. Keep drag MOVE outline-only, protect later external contacts on cancel/release, commit their paint before deliberate temporary-tool takeover, and show localized owner/link feedback. Add independent engine/Session/UI/transport references, an automation example and English contracts; group masks, selected-pixel transfers and Free Transform remain pending.

- Support mask-bearing `group.duplicate` through the existing shared command, copying nested Isolated/Pass Through and empty/hidden descendants with exact independent raster/A8 storage, source opacity/filter semantics and local flags. Preflight source ownership/capabilities and complete candidate tree/selection/identity/logical/graph budgets before intentional image copies. Allocate groups root-first/breadth-first, rasters depth-first and masks in original mask-ID order; expose the copied root/source and guaranteed ordered ID arrays through schemas for nodes/MCP/headless. Remap copied owner-mask targets, retain unrelated targets and explicit empty/nonempty selection rules, and publish one compound Undo/revision/outcome. Reuse shared immutable structural history for monotonic committed IDs, exact atomic/render/journal recovery and pinned Redo restoration without changing ABI/project/replay formats or typed MOVE. Record fresh A8 planes without repeating unchanged source planes. Preserve active Brush/Hand contacts and pending drafts on rejected UI dispatch. Add private/Session/UI/transport/reference fixtures, an automation example, English contracts and aligned four READMEs; keep ungrouping, batches, remaining owner geometry, baking/transfers, group-mask Apply and clipping masks pending.

- Support mask-bearing `group.delete`, including nested Isolated/Pass Through trees and empty masked groups. Validate complete source/candidate ownership, native capabilities and source-mapped opacity before publication; remove only consumed group/raster masks and preserve unrelated raw buffers, filter semantics and group skeletons. Retain explicit paint targets unless their mask is removed, apply stable active/selection fallbacks, and return required original-order deleted group/layer/mask ID arrays through existing schemas for nodes/MCP/headless. Store several removed mask slots in one shared immutable structural history record, preserving one Undo/revision/outcome, monotonic committed allocators and exact atomic/render/journal rollback even after Undo resurrects content for editing. Keep deletion A8 outcomes compact with no unchanged-plane tile writes, retain DLL-free outcome restoration and preserve live Brush/Hand contacts through guarded UI commands. Add engine/Session/UI/transport fixtures, a runnable example and aligned English guides/four READMEs. Keep native/project/replay formats and typed MOVE unchanged; ungrouping, batches, owner transforms, baking/transfers and group-mask Apply remain guarded.

- Support mask-bearing `group.create`, `group.create_selected` and `group.move` through the existing shared handlers. Retain all owner/mask IDs, raw A8 samples, targets, active/selected raster identities, local flags and filter semantics while reusing existing RGBA buffers; preflight source and candidate storage, renderer capabilities, effective budgets and source-mapped opacity. Keep one structural Undo/revision/outcome, monotonic committed group IDs, exact failed-atomic allocators and renderer/journal rollback, with zero A8 changes and DLL-free outcome restoration. Accept bounded integral numeric group/parent/index/typed-entry selectors without weakening strict entry validation, and guarantee create-result `group_id` schemas for typed node/pipeline bindings. Preserve live Brush/Hand contacts and pending UI drafts across rejected edits. Keep Commands palette open/cancel and guarded group dispatch contact-preserving, while retaining existing cleanup for unrelated execution and Bindings mode; include the palette in canvas modal checks. Add Session/UI/transport regressions, an executable example and aligned English contracts/four READMEs. Linked-stack node layout may arrange after raster permutations; filter identity/effects remain unchanged. Keep project/replay/native formats and the typed MOVE path unchanged; ungrouping, batches, owner transforms, merges/transfers and group-mask Apply remain guarded.

- Make plain single-layer duplicate/delete carry owned dense/uniform raster masks, including hidden owners and disabled/unlinked masks, through one compound raster/mask/composition Undo and verified outcome. Preflight candidate ownership, logical budgets, renderer modes/effects and source-mapped opacity before copying; retain source pixels, filters, flags, unrelated buffers and all folders. Copy under fresh layer/mask IDs, select the new raster and retarget only a selected source mask; preserve unrelated targets, and fall back to Pixels only when deleting the selected mask owner. Retain monotonic IDs on committed Undo and exact allocators/history on atomic failure. Extend existing result schemas with guaranteed copied/deleted ID arrays for nodes, MCP and headless. Honor integral JSON numeric layer/index/selection/move/parent selectors instead of falling back to a different active target or failing a validated move. Reject active Brush/Hand contacts before local input or pending name drafts are flushed, including panel, static and dynamic command routes. Add ownership/reference, contact, schema-binding, failure and transport/UI fixtures, an automation example and aligned English guides/four READMEs. Keep native/project/replay formats and typed MOVE unchanged; ungrouping and batch edits, Layer via Copy/Cut, owner transforms, merges/clipboard and group-mask Apply remain guarded.

- Add a first public raster-mask editing subset for stable-ID layer/group owners. Register eleven shared actions, metadata state, bounded raw snapshots and guaranteed workflow result ports for desktop, nodes, MCP and headless. Route Brush/Eraser through cached typed A8 contacts with pressure, stabilization, frozen grayscale and fractional selection clipping; Eraser reveals toward white, while Fill/Invert edit the whole raw plane. Add non-destructive feather-first density through a size/capability-checked 72-byte compositor tail, retaining the 40-byte mask prefix. Reuse native ROI/halo scratch and column sums, separate raw/effective budgets, and capacity-only reservation at uniform-mask DOWN. Add raw mask/pixel target thumbnails, owner feedback and revision-guarded four-language property controls. Apply effective coverage only to raster owners' raw alpha, retaining filters/opacity/blend mode and documenting quantization differences; group Apply remains unavailable. Preserve separate A8 byte-tile Undo/rollback, non-reused private contact nonces after rollback, MICOPI04 raw persistence, legacy default project/recording bytes and DLL-free MCRPLY02 outcome replay. Keep generated layer/Isolated/Pass Through coverage distinct from editable filters. Add native/reference/ABI, host/contact/workflow/failure and transport/UI fixtures, transport-only Windows CI, an automation example, English contracts and scoped paired DLL measurements. Owner linked/unlinked Free Transform, group-mask movement, selected-pixel transfers, ungrouping and batch owner edits, mask-aware merge/clipboard paths and clipping masks remain planned and guarded before contacts or storage change; keep the full raster-mask roadmap item unchecked.

- Make canvas framing/crop, document rotations/flips, Image Size and Trim transform all raw layer/group masks, including hidden, disabled and unlinked planes. Stage borrowed native A8 outputs with RGBA, pixel selections and physical information, validate complete stable-ID bundles and independent logical budgets, then publish one Canvas Undo/outcome. Retain revealing-white expansion, identity no-ops and fixed canvas-pixel feather with explicit rounding semantics; invalidate effective caches, contact leases and all A8 replay tiles on publication and Undo/Redo, including same-size permutations. Register read-only `canvas.geometry.plan` and extend Image Size plans with separate raw/effective costs, sampler capability and Brush/Hand contact state for command search, nodes, MCP and headless. Preserve contacts when geometry dialogs/forms open or cancel, reject mutations while contacts are active, and prevent unrelated mouse releases from ending external contacts. Reconcile local pen/hand flags after successful legacy owner turns while preserving them on protected rejection. Keep configurable four-language controls and fixed Apply/Cancel visible after short/narrow resizing. Add independent raw/selection/RGBA references, native/render/journal rollback fixtures, cross-client smoke checks and transport-only CI, an automation example and aligned English contracts/four READMEs; owner Free Transform, group-mask movement and remaining selected-pixel/ungroup/batch/merge/transfer completion remain guarded.

- Add selected-only merge for 2–16 explicit stable raster IDs, including noncontiguous and cross-parent targets. Project selected content and intermediate filters/group gates over transparency, retain the common parent/ancestor gates, and place the result above the highest targeted branch while preserving unselected buffers, filters, folders and selection masks. Preflight locks, native capabilities and source/projected/final graph budgets; publish one structural Undo/Redo entry, revision and verified outcome with atomic/render/journal rollback. Add read-only plans, contextual Ctrl+E and an optional nonmodal, revision-guarded four-language review without changing explicit older Merge Down bindings. Expose the same execution/result-ID contracts through nodes, MCP and headless, and accept existing group state versions 1 and 2 in public schemas. Document deliberate backdrop/stacking changes, the 64-instruction projection limit and a runnable example; add engine, workflow, presentation and transport regressions, strict narrow/short CJK footer checks, agent conventions, a reviewed Release capture and measured command/binary costs. Verify new outcomes with the preceding host and DLL-free old/new readers. Mask-aware selected merging and clipping masks remain planned.

- Add opt-in Pass Through groups with a versioned policy separate from color blending. Seed children with the incoming parent backdrop and apply group opacity once using an exact integer premultiplied Mix instruction, retaining isolated defaults, legacy pixels and recording hashes. Advertise Mix through the existing native capability tail, preflight hidden/disabled/disconnected metadata and preserve renderer-independent outcome restoration. Expose real before/after graph gates, shared merge eligibility and explicit backdrop-dependent baking restrictions. Add four-language policy controls with retained isolated modes, guarded opacity drafts, native Mix editing, and a registered document-bound desktop group inspector that preserves live contacts and reports headless unavailability. Cover nested alpha/opacity, versions, schemas, undo, failure rollback and replay with independent native/session/UI/transport checks; update English contracts, feature plans, agent guidance, four READMEs and a runnable example.

- Expand layer, isolated-group and image-node color blending from 8 to 26 modes through the shared action/state/node/MCP/headless contracts. Preserve legacy IDs and pixel hashes; independently implement encoded-RGB equations, exact rational half-up rounding and component luminance/gamut handling in the compositor DLL. Isolate the extended floating kernel to avoid register-save costs on legacy calls. Advertise appended modes through a size-checked optional bitmap, preflight hidden/disabled/staged content before mutation and retain DLL-independent outcome playback. Add bounded, family-ordered four-language menus with unavailable-mode feedback, independent high-precision references, pressure/contact continuity and bake/undo/rollback regressions, transport/old-host checks, measured kernel/binary costs, an English guide, agent conventions, a reviewed Release capture and a runnable example. Spatial Dissolve remains planned.

- Add shared Group Merge and group-aware Merge Visible with staged native baking and one structural Undo/Redo outcome. Merge Group targets an explicit subtree, retains its outer name/visibility/opacity/mode and selects a fresh raster; visible-stack baking moves the result to root while preserving hidden buffers, filters, identities and group skeletons. Preflight consumed locks, contacts and final topology before allocation, and retain atomic/render/journal rollback and plugin-independent replay. Keep local group menus/shortcuts from ending contacts before shared idle rejection, and retain every recorded pressure sample. Add an empty-aware four-language group menu, effective-visibility merge eligibility, schema-derived commands/nodes, English contracts/agent guidance, a reviewed Release capture, measured cold-command costs, a runnable example and regression/transport coverage. Mask-aware subtree and visible baking remain planned.

- Add versioned stable-ID nested layer groups with isolated visibility/opacity/blending, typed hierarchy edits, subtree copy/delete and buffer-preserving reparent/order operations. Keep active raster painting and local flags separate from group inspection, cache inherited visibility and actual composition, and expose shared queries/state/nodes/MCP/headless commands with undo and verified replay. Reject failed composition before publication and restore verified surfaces and clean dirty state without rerunning a failing renderer. Add a size/capability-checked transparent compositor tail, retain legacy prefixes/default hashes and bounded per-pixel scratch, and show actual grouped topology separately from editable Layer Filters. Add configurable grouping shortcuts, four-language hierarchy/property controls with one opacity command per drag, English contracts, reviewed Release captures and regression/automation coverage. Mask-aware ungrouping/baking and whole-group transforms remain planned.

- Add stable-ID layer multi-selection, Ctrl/Shift row gestures and selected public state/query filters while retaining the active painting layer. Persist sparse selection metadata without changing legacy singleton hashes. Add explicit validated property, duplicate, delete, block-order and exact pixel batches through shared handlers, with one bounded undo group/revision/outcome and rollback, including structured plugin failures. Preserve mixed properties, pending active-layer names, pressure/stabilization, lock guards and native contracts; add four-language controls, English documentation, a reviewed Release capture, examples and regression/transport coverage. Mask-aware batches, clipping masks and multi-layer Free Transform remain planned.

- Add persistent pixel/position locks and seven color labels plus the unlabeled state with combined single-entry properties, default-omitted metadata and inherited copy/merge semantics. Expose read-only Unicode layer search and AND filters through shared commands, public state, schema-derived nodes, MCP and headless; filtering leaves artwork and selection untouched. Gate protected writes before input completion, native work or clipboard publication, and enforce cached typed-tool permissions at mutable loans while preserving read tools, mask-only edits and document-wide geometry. Add registry-owned native pixel-access declarations and package overlays without changing DLL tables, plus calm layer markers, responsive controls, covered Google lock/filter glyphs with minimum hit areas, four-language presentation, English contracts, a reviewed Release capture and regression/automation coverage. Remaining mask-aware owner geometry and clipping masks stay planned.

- Add pixel/millimeter/inch Image Size input and shared read-only all-layer/pixel-selection plans across commands, schema-derived nodes, MCP and headless. Reuse exact-axis unit conversion and existing native samplers; preserve raw density, pixel-aspect locking, structural identities, pixel selections, one atomic undo and verified outcomes. Separate literal preflight from evolving source limits, retain identity bypass and expose bounded target-buffer estimates. Require idle drawing and non-drawing contacts for mutation so later sampling failures cannot implicitly end a contact. Add revision/density-guarded Canvas controls, fixed Apply/Cancel, configurable spacing and four-language labels; keep cancellation inert. Update English contracts, examples, a reviewed Release capture and the feature plan.

- Add New Canvas plans that validate before allocating pixels and pixel/millimeter/inch creation through shared commands, schema-derived nodes, MCP and headless. Reuse bounded half-up unit conversion with PNG export; retain legacy pixel defaults, fresh explicit physical density, canonical pixel presets and creation journal rollback. Preflight literal unit-dependent parameters before earlier pipeline steps execute. Add appearance-derived draft controls with resolved pixel/memory feedback, revision guards and four-language labels; keep cancellation inert and Create/Cancel visible after resizing and CJK wrapping. Update English contracts, examples, a reviewed Release capture and the feature plan.

- Add shared PNG export plans and native composed-frame sizing in pixels, millimeters, inches or percent with aspect locking, area/bilinear/nearest methods and output-only density overrides. Keep previews read-only and source layers, masks, metadata, file targets and undo intact; identity output bypasses sampling. Add Canvas-owned, revision-guarded options with configurable spacing and explicit cached previews before the save dialog. Publish PNGs through unique temporary siblings, protect native projects and bind successful artifact hashes to compact external-effect events without replaying writes. Distinguish post-publication recording failures, extend snapshot/node/MCP/headless contracts and add four-language controls, English guides, a reviewed Release capture, examples and regressions. Additional export formats remain planned.

- Preserve exact PNG physical/aspect density through bounded full-stream validation, document metadata, projects and shared live/recorded-state PNG output. Keep zero/unspecified axes explicit, expose known per-axis PPI/physical sizes through shared schemas/state/nodes, and let resolution commands replace raw density without resampling. Swap raw axes with document quarter turns under one undo, including unchanged square pixels. Preserve legacy default encoding/hashes and fast compression (only a 21-byte density chunk changes), support deliberate 72 PPI output, reuse cached dependencies and keep pen MOVE unchanged. Add translated import warnings, English contracts, a reviewed Release capture, measured cold costs and density/rollback/transport regressions.

- Add configurable illustration/square/A4/B5 creation presets, editable initial background pixels and bounded physical-resolution metadata. Move New Canvas into the Canvas UI package with appearance-derived spacing, scrolling controls, a visible footer and identity/revision guards; keep drafts and cancellation inert. Share document-properties actions/state/nodes with MCP and headless, preserve metadata through project/undo/atomic outcome replay, omit legacy defaults and restore a failed new-document journal append. Keep preset collections in validated searchable settings and retain user names/unknown root fields. Add four-language presentation, English contracts, a reviewed Release capture, automation and regression checks.

- Add bounded four-corner perspective through an independent optional projective DLL table and shared Free Transform actions/plans. Preserve the current frame when converting affine controls to corner editing; support provisional mouse/pen corners, edges, axis-constrained moves, numeric coordinates and reset without per-MOVE rasterization. Require idle contacts for corner-mode mutation/projective repeat, and validate convexity, determinant, coefficient limits and source horizons before staging; reuse native alpha/coverage loops with no affine ABI prefix change. Persist an optional denominator row for repeat/copy, projects, one undo/outcome and plugin-independent replay while retaining default-row recording hashes. Add header/callback/partial-output rejection checks, analytic pixel/mask references, GUI/transport regressions, four-language presentation, English contracts, a reviewed Release capture and an automation example. Frame clipping, bilinear minification and physical-device validation boundaries remain explicit.

- Extend Free Transform with ordered local X/Y skew angles, numeric controls and reversible mouse/pen edge diamonds with 5° Shift snapping. Unskew corner coordinates before scale drags, preserve pivots and validate combined coefficients before plans/sampling. Reuse the unchanged affine DLL/recipe contracts for selected pixels/masks, repeat/copy, undo, atomic rollback and verified replay; omit zero skew fields when serializing old-style drafts. Keep Apply/Cancel below a separately scrolling controls region. Add native lattice-shear references, core/UI failure and gesture checks, transport/replay/four-language smokes, English contracts, a reviewed Release capture and an example.

- Add document-owned, validated last-transform recipes with exact matrix repeat and whole-layer/selected copy-repeat. Share PS-style configurable commands, Edit menu entries, four-language titles, public state and schemas across nodes, MCP and headless. Stage copies with one structural undo/outcome, preserve source pixels and duplicate filter mapping, and restore recipes through project loading, undo/redo, atomic rollback and verified replay. Clear stale recipes on changed whole-canvas geometry; identity transforms retain the prior recipe. Reuse existing native samplers/transfer kernels without an ABI or dependency change; keep absent recipe metadata out of legacy hashes. Add regression, transport smoke and automation coverage plus English contracts.

- Add independently implemented affine Free Transform through native pixel/mask callbacks, typed actions, nodes, MCP and headless. Support bounded translation, positive scale factors, flips, clockwise rotation, content-aware layer bounds, explicit/centered pivots and nearest/bilinear sampling with transparent outer edges. Preserve raw words on aligned permutations, selected cut/source-over semantics, previous Reselect masks, stable graph/layer identities and one atomic tiled undo/outcome; stage before lock checks and restore journal/batch failures. Add a registered Ctrl+T preview with mouse/pen corner/rotation/move handles, numeric controls, revision guards and cancel/apply. Cache idle raster previews using borrowed source layers and the existing compositor, with no provisional document/history mutation or per-MOVE pixel work; share cached mask contours. Expose read-only geometry plans and desktop-only open/configure requests explicitly, preserve older shortcut preferences and add four-language controls, English contracts/examples, parity/rollback/replay regressions and reviewed captures. Frame clipping remains explicit; off-canvas storage remains planned.

- Add a V-activated Move tool, integer drag and configurable arrow/Shift-arrow nudges for active layers, selected pixels and selection outlines. Cache source bounds and preview only the offset outline during dragging; release submits one shared atomic action and Escape, lost focus, modal changes or stale sources cancel. Stage immutable-source native pixel/mask outputs before one tiled undo/outcome; retain fractional cut/source-over semantics, transparency locks, stable layer/graph IDs and the previous Reselect mask. Expose schemas and effective/default movement state to workflows, MCP and headless clients; persist validated target/step settings with searchable preview/cancel/save controls and preserve older explicit shortcuts. Add four-language controls, transport/rollback/replay/UI regressions, English contracts and an automation example. Off-frame pixels are clipped and recoverable through undo; live pixel previews and off-canvas storage remain planned.

- Add transparent/top-left/bottom-right color Trim with alpha/RGBA tolerance and selectable sides. Analyze visible merged artwork through an allocation-free DLL extension; expose read-only bounds and atomic trimming as typed actions/nodes for MCP/headless and a draggable four-language Image menu dialog placed beside the central artwork. Cache previews until parameters change, reject stale revisions, retain all-matching/full-frame no-ops and crop all raw layers plus current/Reselect masks in one undo/outcome event. Preserve hidden/locked layer and graph identities, validate native bounds before publication and restore atomic/journal failures. Add independent edge/reference checks, UI preview/cancel/apply regressions, English contracts and an automation example. Reveal All remains planned pending off-canvas storage.

- Add Image Size with aspect-locked dimensions, native nearest/bilinear/area sampling and a configurable Ctrl+Alt+I dialog. Resample all raw layers and current/Reselect masks; interpolate premultiplied alpha to avoid transparent-color fringes. Area integrates exact shrinking footprints with two cached source rows and one accumulator, retaining fine-line coverage without a full intermediate image; enlarging axes use bilinear. Stage outputs before one structural undo/event, retain identities and restore atomic/journal failures. Share schemas with nodes and MCP/headless, preserve older shortcuts and require a complete optional area-capability tail before dispatch. Add reference/rejection tests, four-language controls, English contracts/examples, reviewed captures and measured kernel costs; default sampling remains bilinear. Make the shared texture cache detect unsynchronized dimension changes before partial uploads, preventing resize-undo bounds failures while retaining ordinary stroke updates.

- Add independently implemented DLL document quarter/half turns and flips plus centered active-layer quarter turns. Share seven schema-described actions across menus, configurable commands, nodes, MCP and headless; retain layer/node identities, fractional current/Reselect masks, one undo entry and verified outcomes. Stage bounded outputs before publication and restore atomic/journal failures; retain optional-ABI compatibility. Layer turns explicitly clip to the current canvas and honor destination selection/alpha lock. Add four-language titles, intrinsic menu label/keycap spacing, contract/reference tests and a runnable example. Off-canvas storage remains planned.

- Implement an explicit Windows image clipboard adapter and registered Copy/Merged/Cut/Paste/In-Place commands, public format state and configurable PS bindings. Reuse native selection extraction/placement, keep headless Session transfers separate, prepare movable buffers before publication and preserve local state on busy/codec/journal failures. Add bounded PNG and packed DIB codecs, checked origin hints, partial-publication status feedback and compact external-effect audit context; exclude system mutations from atomic groups and replay. Add safe codec/failure tests and an opt-in private-window-station fixture. Native write/read and cross-application verification remain pending: the current host denies private station creation with Access Denied; status-only desktop checks do not prove roundtrip interoperability.

- Add Layer via Copy/Cut through shared actions, Edit/Layers menus, workflow nodes and MCP/headless. Extract selected raw pixels with the existing native transfer ABI; preserve clipboards and source filter identities, deselect with Reselect support, and combine source clearing plus layer insertion into one tiled structural undo entry. Keep whole-layer duplication when no selection is active, reject locked cuts/empty masks/unsupported free graphs, and roll back atomic/journal failures. Default Ctrl+J/Ctrl+Shift+J bindings yield to explicit older preferences. Update the plan, four-language titles/overviews and English contracts/examples with a reviewed application capture.

- Add bounded Session clipboard copy, merged copy, cut, centered paste and paste-in-place through shared schemas, command search, configurable bindings, workflow nodes and MCP/headless. Native extraction/placement preserves selected alpha; paste inserts above the active layer and deselects in one undo entry. Share clipboard payloads for atomic rollback, publish public digest summaries, and record compact transfer context plus verified document outcomes without replaying DLLs or replacing the live clipboard. Preserve old ABI prefixes and recording hashes; reconcile new core public resources into portable packages while retaining custom definitions. The Windows adapter is implemented; native interoperability verification remains pending.
- Add DLL selection Expand/Contract with exact disk coverage, fixed-point Gaussian-approximate Feather and binary Smooth, bounded radius/edge policies and constant-mask fast paths. Expose four-language menu/parameter commands and schemas to workflows/MCP/headless; retain fractional morphology, source pixels, undo, atomic rollback and one verified event per operation. Size-check the optional edge tail and reject unsupported/oversized outcomes. Retain external revision guards and make Cancel close command forms. Add typed desktop-only workspace capture that records the observation request without changing state/revision or invalidating a parameter form.
- Add native Wand, Grow and Similar color-selection commands with bounded tolerance, connected/global matching, active/merged sampling and exact original-palette semantics. Expose schemas to command forms, workflows and MCP/headless clients; preserve fractional coverage, source pixels, undo, atomic rollback and recorded outcomes. Size-check the optional DLL color tail, reject unavailable capabilities and retain old selection prefixes. Add a W-activated canvas Wand, size-bounded vector icon and session-local sampling controls with a Grow/Similar menu; publish effective controls to public state and reject desktop-only controls in headless mode. Preserve older explicit W bindings. Tool Options wraps and scrolls vertically instead of hiding controls off the horizontal edge. Persist tolerance/connectivity/source defaults under validated `settings.json` selection fields, with searchable reset/preview/cancel/save controls. Expose defaults separately from temporary controls; load profiles in desktop/CLI, honor omitted action arguments and preserve explicit arguments, older workflow literals and unrelated custom settings. Reject invalid values/write failures before changing runtime defaults, and keep other-profile writes inactive.
- Add mouse/pen rectangle and ellipse marquees plus freehand and polygonal lassos, with bounded reversible previews, Shift/Alt combination modes, square/circle constraints and configurable M/L shortcuts. Put selection options in the independent Tool Options bar; submit one shared selection action on completion and discard stale/cancelled previews. Preserve existing custom M/L bindings and append missing portable Toolbox commands without overwriting custom definitions. GUI activation commands explicitly reject headless execution, where geometry actions remain available.
- Restrict native connected fill traversal to selected coverage, including expanded/feathered fills, so excluded pixels cannot bridge independent selected islands. Add a size-checked immutable action-entry selection snapshot to the host ABI, preserve the unselected fast path and apply fractional selection coverage once at commit.
- Add DLL-generated rectangle/ellipse/polygon selection commands, combine modes and configurable PS selection shortcuts. Clip typed pressure/stabilized brushes, erasers, clear and native pixel actions; show a cached outline and expose masks to MCP/headless/workflow clients. Persist shared compressed masks with undo, atomic rollback and verified replay. Reject oversized project metadata before replacing saved files.
- Add compositor-backed Merge Down, Merge Visible, transparent-canvas flattening and Stamp Visible, with stable target IDs, hidden-layer preservation, single-entry undo, atomic rollback and verified outcomes. Expose four-language menus, configurable PS shortcuts and shared headless/workflow actions; explicitly reject unsupported free-graph/backdrop-dependent merges and locked destructive targets.
- Add stable layer identities, names, duplication, reordering and deletion, plus native flips, 180° rotation and integer offsets. Structural edits retain undo and graph references.
- Add persistent, undoable transparency locking and foreground/background fills, including Alt+Backspace and Ctrl+Backspace shortcuts. Keep draft layer names when toggling the lock.
- Extend connected fill with whole-layer color matching, tolerance, expansion/contraction and feathering. Correct repeated translucent fills so source-over alpha accumulates.
- Add linear/radial gradient gestures with repeat/reflection, reversed endpoints, transparent endpoints and Shift constraints.
- Add anchored canvas resizing and exact all-layer crop with Edit dialogs and an on-canvas guide. Preserve layer/node identities, dimension-aware history, atomic rollback and verified replay.
- Expose pressure dynamics with a curve preview, dab spacing and minimum opacity in the Brush panel and Painting settings. Freeze typed options at contact start and preserve the default painting pixels.
- Make new documents use linked layer compositing: layer insertion, duplication, reorder and deletion keep per-layer filters and blend nodes synchronized. Retain explicit free graphs for advanced and legacy documents.

- Add an ignored Release histogram callback cost probe to CI for 1024/4096-square sources and 4,096/65,536 samples. Check raw, two/64-instruction and dense-mask master/RGB-table plans against independent bins; count test-thread Rust allocation/zeroed/reallocation attempts during first/warm callbacks and report cold plus nine-call median/p95 timings without machine-specific thresholds. Keep input preparation, references and full source-integrity checks outside timings; production allocation behavior is unchanged. Document input memory, callback-only scope and pending results. Record successful CI for `4ffa90d`: 1,181 desktop, 874 headless, 64 compositor, 99 painting and 11 SDK tests, native probes, SDK layouts and every configured transport smoke. That baseline predates node-picker `694e5c7` and this probe; their runtime, reviewed capture and end-to-end performance gates remain open.

- Initialize production fonts in the Navigator mirror-click fixture after CI for `4d0e7c6` failed before coordinate assertions because its bare egui Context lacked the Material icon family. Retain actual click/viewport assertions for all four view orientations. That head passed 1,250 desktop tests, including hidden HSL/quantization admission and horizontal mirror Session/Canvas/pressure cases, with one failure and nine ignored tests; subsequent native/headless/transport stages did not run. Vertical/combined mirrors, equal-spacing arrangement and the fixture repair still await their exact-head CI results.

- Add native and shared-host Brush/Eraser symmetry through a size/capability-gated 96-byte SDK/C options tail, preserving previous prefixes and omitted off/center wire data. Reflect at most four local dabs after one pressure/stabilization/spacing pass, deduplicate equivalent axis stamps and share selection, alpha locks, RGBA/A8, Flow and capped influence. Add schema-described scalar intent, public capability/state, searchable settings and mode/Center commands, validated presets, idle four-language controls and view-aware axis/cursor feedback. Reuse contact admission, one stroke Undo/outcome, atomic rollback, projects and DLL-free replay. Extend SDK/native exact/pressure/selection/cap/failure cases, Session compatibility/ownership cases, real menu controls, four-view synthetic pen parity and eight tiny JSONL/MCP/project/archive cases. Runtime/UI/transport and end-to-end cost checks await CI; native captures and physical devices remain separate gates. Radial/angled/dragged axes and broader assisted strokes remain planned.

### Workbench and windows

- Add independently registered horizontal/vertical Canvas view mirroring with searchable/configurable command discovery, explicit `view.set` flags and four-language status feedback. Reflect texture UVs, pointer coordinates, selection/crop/Move/transform overlays and nominal rotated tip feedback without flipping document surfaces or adding an Undo entry. Preserve zoom anchors and reject mirror changes during native contacts or in headless Sessions before partial view patches. Default/omit false View flags for existing recording metadata. Add unchanged pixels/PNG/history/replay, legacy serialization, coordinate/UV/zoom/cursor and synthetic pressure/stabilizer input cases across all four orientations; extend optional native capture coverage and Navigator click checks. Combined mirrors share the coordinate adapter and preserve rotated tip feedback without allocating reflected raster buffers. Runtime/UI validation, actual multi-monitor/device checks, native captures and measured costs remain pending.

- Add coupled Brightness/Contrast sliders and numeric percent controls, Reset, cached Preview and guarded Apply/Cancel through the registered native command. Share the typed HSL/tonal desktop draft lifecycle, immutable preview adapters, texture reuse, neutral fast path, failure throttling, captured source and queued delivery instead of introducing another writable document. Register desktop-only `layer.brightness_contrast.open`, retaining headless/atomic restrictions and contact/revision guards. Add actual Reset/Apply/Cancel/stale-delivery cases, shared four-language footer and narrow/wide/large-metric control tests. Extend the interactive localization script with tonal captures and unchanged committed pixels/revision. Runtime checks await CI; standard CI does not run native GUI capture smokes, so actual screenshot production/review remains pending separately.

- Repair HSL draft name capture after CI for `6338d8d`: read display names through the document's layer metadata API instead of the pixel-only raster structure. Preserve frozen names, stable-ID/revision fences and explicit refresh behavior. That CI passed formatting, repository and C11/C++17 SDK checks before desktop compilation stopped on these two accesses; corrected desktop/runtime/native/capture checks remain pending.

- Register `layer.hue_saturation.open` for parameterized desktop control requests from command search, workflows and attached MCP/JSONL clients. Normalize optional HSL parameters, capture document/revision/raster scope, retain a bounded presentation queue and shared contact guards, reject stale delivery and report headless unavailability explicitly. Opening does not execute pixels or increment revision; atomic document groups reject the presentation effect. Route command search directly to the feature-owned controls and add queue/headless/atomic/fenced-delivery tests. Extend the native localization capture sweep with four HSL draft captures and committed PNG/revision invariance checks. Add four-language titles/status and document queued-versus-rendered behavior. Runtime/capture production and manual screenshot review remain pending CI.

- Give the registered direct Hue/Saturation command a feature-owned desktop draft using shared four-language HSL controls and configured spacing. Debounce previews for 150 ms, reuse a private Canvas texture, avoid neutral-draft rendering and per-frame retry/PNG encoding, and keep Navigator/automation on committed pixels. Preserve captured document/revision/raster/name fences; hide stale previews and require explicit source refresh. Cancel/close/Escape discard drafts, active contacts remain unfinished, and Apply invokes the existing guarded native edit once. Add actual Apply/Cancel/source-refresh clicks, texture reuse/toggle/failure throttling, pen continuity and four-language narrow/wide/large-metric footer regressions. Update ownership, root READMEs and preview contracts. Runtime and reviewed screenshot validation remain pending; no default Ctrl+U or measured latency/peak-memory claim is added.

- Share visual Curves controls between built-in source nodes and adjustment properties: channel/interpolation selection, click/drag/right-click points, bounded numeric input/output, remove and per-channel/all-channel reset. Keep drafts and alias schema editing separate from document publication. Derive layout/hit sizes from appearance metrics and account for editor height in node fitting. Cache selected-channel native LUT previews in a 96-entry LRU, pause preparation during contacts and skip hidden plots without adding document sampling or drawing-path serialization. Add real mouse-event, strict-order/count, cache/contact/provider and four-language layout regressions; runtime verification and reviewed captures remain pending. Add shared manual histogram inspection and Levels/Curves charts with explicit published composite/raw scope, exactness, counts and revision. Reuse one bounded Arc snapshot, invalidate on document/revision/request/active-raster changes, disable refresh and hide overlays during contacts, and never sample on idle frames or curve drags. Dispatch the registered Session query; preserve drafts, typed input, Undo and replay. Add actual-click/read-only/cache/invalidation/contact and four-language layout tests, catalogs and English contracts. Fix the narrow large-font Curves fit failure found by CI for `4c8800a` (1,151 desktop tests passed, one layout test failed): measure current font/catalog wrapping during graph Fit rather than assuming a fixed label height. Preserve all width/height assertions. Add explicit Published Graph Node chart selection for Source/Actual views, image input/output ports and connected input indices. Cache graph metadata per revision, retain artist-owned names and owner-aware plugin titles, and require reselection after structural/owner/view/document changes. Dispatch fenced shared queries and validate echoed scope before publishing snapshots; keep Source/Actual and Input/Output captions visible with appearance-aware wrapping. Add actual node input/output clicks, metadata reuse/reselection, generated-owner/coverage exclusion and malformed-scope references; extend all four-language layout checks with long node IDs. New UI runtime and reviewed visual checks remain pending CI.

- Keep Adjustment/Arrange menus open while editing mask/reference controls, and bound the Adjustment trigger before child layout so CJK labels cannot widen narrow inspectors. Constrain linked-layer feedback with clipped, word-breaking text while retaining theme metrics and reusable accessibility labels. Use direct wrapped alignment-reference choices instead of a nested dropdown, and settle deferred typed-ink composition before inspection invariants. Make actual-input fixtures use Windows Ctrl/Command modifiers, centered pressure dabs, provider-specific menu choices, the real command button and final sizing-frame output; retain clipping, ownership and contact assertions. Correct canonical float and primary-viewport fixture expectations. Shared adjustment/arrangement Session tests passed CI; updated UI and complete runtime verification remain pending.

- Reserve configured scroll/footer height in the Free Transform window so owner hints, stale-source feedback and Apply/Cancel remain inside egui's auto-sized viewport. Keep natural Brush/Hand contact routing and all editing guards. Account for only the registered opener's intentional UI flag/revision when establishing owner-window test baselines; retain full subsequent document/contact/state assertions and the shared Snapshot helper. Load native-paint for the one contextual workflow fixture that invokes its color-fill action. CI reported 991 desktop tests passing and eight failing before these layout/fixture corrections; corrected execution remains pending.

- Format the owner-transform mask label and target count from translated text before creating widgets. Keep rich-text helpers out of string formatting/replacement, resolving the two desktop compile errors caught by the first owner-affine CI build. Layout, catalogs and editing contracts are unchanged; the corrected build/runtime run remains pending.

- Keep layer-link controls compact and within narrow English/CJK panels, choose row/stack layout before child scopes and retain full accessible action names/tooltips. Hide raster-only controls while inspecting a group so group properties/actions retain their space. Extend strict layout coverage to 176 pixels and correct linked-movement regression fixtures to follow stable raster IDs and reversed grouped Undo order, retaining exact pixel and pinned-plane assertions.

- Preserve Brush/Hand contacts and local previews through observation commands, declared macros and guarded runtime forms. Cache frontend admission without changing public capabilities; let Session decide conditional edits and runtime ordering. Fence automatic painting/view writes during preserving drafts and discard stale values before closing or switching modes, retaining name drafts. Keep observations free of automatic mutation revision guards. Compare original contact checkpoints when reconciling local ownership so a replacement external contact retains its input and pressure; refresh immediate macro results even after partial failures. Avoid per-frame action-definition copies and production-headless cache work. Add actual command/form/palette regressions and the [command admission guide](docs/command-contact-admission.md).

- Correlate workspace and native-window screenshots with explicit viewport/request identities and per-target FIFO acknowledgement, retaining native requests through discarded egui layout passes. Use actual framebuffer pixels for floating readback and keep PNG encoding, flushing and atomic replacement on a lazy bounded worker instead of the paint/IPC thread. Add shared capture IDs, bounded pending/recent diagnostics and typed action/state schemas; capture admission and completion preserve document revision/state while retaining external-effect audit events and headless unavailability. Wake the root request loop explicitly, retain unique viewport bootstrap titles until native binding succeeds, and report closed/docked targets, invalid images, file failures and timeouts without silently overwriting accepted work. Add failure/multipass/FIFO/purity regressions, independent request-correlated PNG/dimension checks and capture-aware localization diagnostics; document queue, pixel and lifecycle limits separately from artwork replay.

- Give anime and manga illustrators a configurable workbench with plum, paper and ivory palettes, lavender accents, tapered brush previews and aligned property controls. Panels use rounded cards, hairline outlines and soft shadows around a recessed canvas stage.
- Split Tools into an icon strip and an independent Tool Options window; reconcile the new panel into existing workspaces once. Configure icon visibility and order through Settings, `ui.tool_order` and `ui.hidden_tools`.
- Use browser-style tabs on a tinted group row with a group grip, maximize/restore and close-group controls. Keep the active tab visible; support tab ordering, detachment and leaf-scoped group commands.
- Float Canvas, Tools and property groups as native windows across monitors. Shared themes, textures and per-window Windows Ink queues retain pressure and stabilization; owned palettes stay above the application without system-wide topmost flags.
- Dock native groups by dragging onto split/tab guides, with previews and Escape cancellation. Preserve active tabs and nested split topology; expose the same targeting through `window.drop` and registered window commands.
- Separate requested placement from observed geometry to avoid resize/DPI feedback. Add splitter grab handles and persist normal geometry without restoring obsolete sizes during a live resize.
- Move zoom, document status, pen pressure and history memory into a thin strip beneath the canvas, with a logarithmic slider and editable percentage; remove the separate workspace status bar.
- Tighten default spacing to 4 pt item gaps, 8 pt panel padding, 6 pt workspace edges, 26 pt controls and 30 pt tabs, with a denser Compact preset. Preserve explicit user settings.

### Plugins and localization

- Declare and route a read-only adjustment-preview operation through the existing adjustment handler as a coordinated integration prerequisite for shared layer bindings. Keep public command registration and the concrete preview implementation in the feature increment. Reuse adjustment schema delegation and atomic read-only classification without adding a second mutation path or ABI; unregistered commands remain unavailable until the package contribution lands.

- Add an independent optional 32-byte raw-A8 sampler table for reframe, orthogonal geometry and nearest/bilinear/area sampling. Borrow immutable dense or uniform sources without compressed-selection adapters or full-source materialization; retain legacy geometry/resampling layouts and arithmetic. Validate metadata, options, strided bounds and output aliases before writes, preserve padding and expose allocation-free host wrappers with strict table negotiation. Add independent byte references, real-DLL and preserved-old-DLL checks, Rust/C/C++ layouts and English contracts. The document-wide geometry increment uses this capability; owner-specific geometry remains separate. Record sequential, below-normal-priority local verification limits with at most two logical CPUs to keep the maintainer's desktop responsive; no new dependency or large timing benchmark is introduced.

- Add native A8 painting and typed coverage composition primitives used by document raster masks. Extend unchanged C ABI prefixes with explicit capability/size-checked tool loans and a separate masked compositor, uniform/strided byte descriptors and bounded typed source/apply/before-after gates. Reuse pressure/stabilization/spacing, grayscale Brush and reveal-white Eraser; preserve the RGBA raster kernel and old compositor callback. Reject malformed spans, metadata/selection aliases and incomplete tables before writes, and propagate UP/CANCEL final-tail loan failures to standalone tool clients. Add Rust/C/C++ layout checks, independent byte/rational references, actual-DLL conformance and native CI checks; verify four old/new host/DLL combinations and DLL-free outcome archives, record scoped kernel/binary costs, and document storage/history/replay/geometry integration gates. The public raster-mask subset now uses these primitives; complete owner-geometry/structural integration and clipping masks remain planned.

- Unify package version/author/host compatibility metadata, path-based lifecycle inventory, contribution ownership and dependency-aware enable/disable plans. Settings and the read-only `plugins.plan` action share the planner; activation and DLL changes require restart.
- Embed only English and load Chinese, Japanese and Korean from external JSON catalogs, with profile overrides and bounded background hot reload. Keep the last valid translations after malformed edits and keep locale I/O off the drawing thread.
- Add owner-scoped plugin catalogs and translated command search, including a multilingual Quick tools example. A package's translations cannot replace another owner's labels.
- Keep feature UI source in plugin packages compiled into the desktop host, with shared window lifecycle commands and searchable, configurable actions. Keep workflow and image-composition editors separate.

### Reliability, performance and compatibility

- Restore the twelve-required-value preset action contract after symmetry integration accidentally made the three new defaultable fields mandatory. Share the required-key list with the strict data decoder, retain complete public tool state, and add explicit schema compatibility checks. Build the legacy preset regression from its actual twelve keys and bind the new symmetry persistence fixture to an isolated saved profile. CI for `b5678ca` compiled and passed 1,254 desktop tests before exposing these seven preset/fixture failures; native/headless/transport validation did not complete. Preserve UI, rollback/project/replay assertions and await exact-head revalidation.

- Fix the symmetry settings regression fixture to use `Settings::defaults(path)` and the production `Settings::encode`/`decode` persistence contract. `Settings` intentionally implements neither `Default` nor direct Serde serialization. CI for `625970b` stopped at the invalid constructor during test compilation; keep the complete preset/project/rollback assertions and await fresh runtime validation. The preceding `40b9124` workflow passed; it predates painting symmetry.

- Reject unsupported HSL and quantization adjustment declarations before building the visible composition cache, including hidden and zero-opacity items. Match existing Levels/Curves admission instead of relying on an effective graph that omits inactive effects. Preserve renderer-free outcome restore through the existing optional preflight flag. Retain the failing quantization rejection assertion and extend it to both families across hidden, zero-opacity and visible candidates, checking exact metadata/history/revision preservation. CI `83f54a2` exposed hidden quantization admission after 1,244 passing desktop tests; runtime revalidation remains pending.

- Add an ignored Release quantization callback cost matrix for Threshold 54 and Posterize 4/7/256 on 1024/4096-square sources, padded 32/256-square ROIs and bounded 4096/65536 histogram grids. Reuse HSL timing/allocation instrumentation while retaining its case labels/references; verify independent RGBA/bins, source immutability, padding/descriptors and output allocation reuse with zero counted callback allocations. The existing single-threaded CI measurement filter includes the new probe without changing jobs/profiles or dependencies. Document included per-call table preparation and exclusions from Session/PNG/GPU/device/process-peak claims; actual results await CI and no probe ran locally.

- Extend the exact workflow image-node discovery expectation with Threshold/Posterize. Correct the missing-capability fixture to permit legacy canvas composition during checkpoint/rollback while explicitly panicking on any quantization rendering attempt. Retain hidden/disabled/unused rejection and exact composition/history/revision assertions; runtime revalidation awaits CI.

- Initialize the optional quantization capability to absent in the existing A8 sampler and mask-effect fake plugins. Restore test compilation after the native loader extension while retaining their old-capability behavior; runtime revalidation awaits CI.

- Record green CI `d27f03a` ([run 42435215434](https://github.com/kiochan/MiCoPi/actions/runs/42435215434)): 1,232 desktop, 908 headless, 72 compositor, 25 native-paint, 99 painting and 12 SDK tests passed, together with the configured ABI, bounded cost and transport checks. This validates prior grayscale/tonal UI, the transparent tonal fixture correction and direct Threshold/Posterize commands; later native quantization-plan and typed document/UI integration are excluded and await their own CI. No native-window capture or physical-tablet validation ran in this CI.

- Retain running CI validation across new same-workflow/ref pushes by disabling in-progress cancellation. Document the latest-pending policy and exact-head evidence so authorized feature pushes can continue without restarting an almost-complete build. Record the first verified HSL callback/observation timing and zero-allocation baseline from green CI `4c8f19d`, with exact test counts, excluded costs and explicit lack of native GUI capture execution. New tonal/shared-draft behavior keeps its separate pending CI status; no local heavy workload or end-to-end latency/process-memory claim is introduced.

- Fix the channel Levels independent reference helper's integer inference exposed by CI for `7d5d63f`: explicitly type the shift and byte mask as `u32`, retaining all expected-pixel assertions. C11/C++17 SDK layout checks passed, but the host test compiler stopped before runtime verification. Corrected Levels and histogram-plan runtime/cost checks remain pending CI.

- Update owner-movement smoke to reflect supported whole-layer affine editing: retain negative selected-pixel affine checks on masked documents and add positive explicit-Layer planning scope/matrix checks while preserving all unchanged-state/PNG assertions. CI for `ad97889` passed 1,139 desktop, 844 headless, 50 compositor, 99 painting and 10 SDK tests plus Curves adjustment, mask editing and geometry transport before exposing the stale negative expectation. Later smoke phases and the newer curve controls/histogram query remain pending CI.

- Register the public preset query/state with the painting package before dependent Brush commands load, preserving state namespaces. Project editor-schema constants/string annotations into the supported registry schema subset while retaining strict typed limits. Extend the fresh-bootstrap lifecycle regression to report diagnostics and require preset action/state registration.

- Reject complete encoded settings documents above the existing 1 MiB read limit before replacing the file, preventing a bounded preset import plus preserved unknown fields from creating an unreadable profile.

- Write unmasked stroke-opacity transport fixtures without a journal using the strict MICOPI02 envelope and no recording suffix; retain MICOPI04 only for cases with actual raw-mask planes. MICOPI03 requires a real archive, including when its declared length is zero; do not forge an empty embedded recording. Preserve all numeric references and project validation. CI for `927702b` passed 963 desktop, 707 headless, 88 native painting and six SDK tests, the bounded native probe, and preceding native/runtime/mask/owner/linked smokes before this fixture-format mismatch stopped the new stroke transport smoke. The next run exposed the empty MICOPI03 recording as a second fixture mismatch; corrected MICOPI02 transport verification remains pending.

- Correct the native stroke-options rejection fixture to distinguish a valid 16-byte legacy prefix from a flag-bearing incomplete stroke tail. Retain explicit old-prefix reset assertions and all malformed 20–63-byte rejection cases; do not make production read beyond an advertised prefix. CI passed 963 desktop tests with nine ignored before exposing this contradictory native test expectation; the corrected native fixture passed in the following CI run; transport continuation is tracked separately.

- Canonicalize only the stored 1% brush-spacing boundary when serializing parameters, settings, public state and the Brush control patch. Avoid widening its `f32` representation below the strict decimal schema minimum, which previously rejected recording and settings round trips. Validate raw painting preferences before conversion so truly sub-minimum external inputs still reject; retain all other/default wire encodings and the existing pixel arithmetic. Keep the original minimum-spacing drawing fixtures and add focused persistence/state/settings/replay regression coverage. CI exposed the boundary after 945 desktop tests passed and ten new contact fixtures failed; the repaired desktop/headless regressions passed in the following CI run; transport verification is tracked separately.

- Add an independent optional raw-A8 affine sampler as a prerequisite for owner-aware linked Free Transform. Preserve all existing ABI tables and RGBA/selection arithmetic; borrow dense or uniform sources, inverse-sample nearest or Q16 bilinear scalar coverage with explicit exterior bytes, validate finite bounded matrices and disjoint spans before writing, and retain output padding without kernel scratch. Cache the optional DLL table and expose provider availability through native inventory; the thin host adapter borrows caller-owned output and adds no hidden allocation. Add Rust/C/C++ layout/signature, native/host/reference/rejection and ctypes fixtures with English contracts. These are sampling primitives only: document mask/linked Free Transform publication, previews, Undo and repeat scope remain planned and guarded. Runtime validation is pending CI.

- Keep the compile-only native SDK fixture's C-linkage callback checks separate from the C++ `main` entry point. Retain strict compiler warnings and all layout/signature assertions while allowing newer Clang to run the C11/C++17 CI gate. The corrected gate and native lifecycle build passed CI; subsequent runtime results are tracked separately.

- Align existing top-level Session revisions in built-in state-bearing results and direct PNG export results after successful publication, so the returned version can guard the next edit. Preserve compact field-free payloads, native/provider/settings JSON, historical nested reports, rollback and existing pointer/batch revision counts. Use an explicit operation contract without rebuilding state or adding work to typed MOVE. Add Session and JSONL/MCP/GUI-attachment regressions, an executable revision-binding example and English result/publication guidance; retain broader recovery and provisional-state work as planned. Correct the replay guide's obsolete claim that public raster-mask painting/actions are pending.

- Make portable license staging offline, deterministic and bound to Cargo.lock. Verify registry archive checksums, retain nested notices including all four embedded-font licenses, and supplement incomplete crate archives with pinned official upstream texts. Record package coverage, provenance and file hashes in LICENSES.json; reject missing, changed or tampered notices before publishing the license tree or creating a ZIP. Validate relative Markdown links against the actual archive entries before writing, and keep source-only tooling paths explicit in portable guides. Add archive, coverage, rollback and package-verification fixtures, and preserve the existing runtime binaries while correcting the portable distribution.

- Share provisional contact recording and storage-failure rollback between GUI input and `canvas.pointer`; preserve revisions after failed atomic native results and refresh replay textures when an external client replaces an archive.
- Make layer creation undoable, restore the previous active layer and invalidate stale redo branches. Recognize project headers independently of filename extensions and retain the opened save path.
- Bound GUI pipe reads/writes and acknowledge complete responses without an unbounded flush. Coalesce settled workspace gestures into layout commands and preserve fractional metadata for replay verification.
- Optimize brush dab distance checks and reuse a capped byte-distance buffer for fill edges. Keep zero-edge fill kernels, dirty-region updates, cached tool instances and the normal-layer composition fast path.
- Extend optional typed stroke options with size/capability checks for pressure settings and alpha lock. Retain old v1 prefixes, unlocked legacy DLL compatibility, project readers and recorded hashes; explicitly reject unsupported options.
- Pin configured themes before applying styles and preserve native activation handling. Make resize checks honor effective client bounds and desktop tracking limits; synthetic checks do not establish physical tablet compatibility.

### Documentation and contribution workflow

- Define parallel agent development with independent worktrees and `codex/<feature>` branches, explicit base commits, file ownership and shared-contract assignments. Assign one integrator to review and merge coherent features into `main`, preserve commit history and reconcile shared registration/docs deliberately. Require exact-head handoff and combined CI evidence, isolated generated outputs and one locally limited build/test worker across all worktrees. Align the contribution guide with this workflow while retaining maintainer-directed solo maintenance, existing push authorization and protected unmerged work.

- Classify the former P1–P8/M1–M6 backlog in ROADMAP as retained, deferred or cancelled from the current painting scope, preserving implemented code and compatibility. Make CI repair, multi-layer Liquify, explicitly bound shared adjustments, grouping/search and symmetry correction the staged delivery sequence; retain reliability and shared plugin/action/MCP/headless/replay contracts. Align requirements and agent instructions with authorized commit/push increments without resuming the cancelled parity goal. This planning change does not claim the tools are delivered or CI is green.

- Replace exhaustive PS-common parity as the product acceptance baseline with maintainer-defined painting requirements: multi-layer Liquify, shared adjustments bound to explicit layers, convenient groups, layer search and symmetry editing. Preserve the prior comparison checklist as reference and existing implementations/compatibility. Define target/operator/preview/Undo/replay and performance evidence gates, align the roadmap, four READMEs and agent/ownership guides, and keep replacement autonomous execution inactive pending explicit direction. This is planning, not implementation or runtime validation of the requested tools.

- Prefer CI-backed continuous development: author tests with complete feature increments, keep local checks focused, commit/push reviewable changes and continue independent work while full CI runs. Track exact-commit failures and repair them without presenting pending checks as passed; retain separate screenshot/tablet evidence. Document the maintainer's standing push authorization and preserve running validation while GitHub may replace an older pending head under its concurrency policy.

- Prioritize illustration workflows in the roadmap and Photoshop-common plan: reliable blending/masks, linked multi-layer movement/transforms, ordered adjustment layers, brush quality and bounded native Liquify. Retain text, complex photography and layered interchange as later backlog work; specify shared execution, undo/replay and performance gates without marking planned features available.

- Require concise completed/in-progress/next plan checklists in milestone reports, with actual validation and commit details when available; record this maintainer convention in the agent guide.

- Add the phased Photoshop-common editing plan and current capability/gap matrix, using PhotoCraft's public feature documentation as a functional reference while retaining MiCoPi's architecture and independent implementations.
- Refresh all four READMEs, architecture/development guides, feature references and roadmap progress. Include repository agent instructions in portable documentation.
- Consolidate Unreleased notes by current behavior while retaining released-version history. Expand the agent guide with product direction, directory ownership and implementation conventions; require a matching changelog summary, explanatory commit body and validation report for every authored commit.

## 0.21.0

- Add document action rollback, atomic pipeline/workflow groups and a default-enabled atomic workflow UI control.
- Add opt-in document_atomic native action capability and validate effects before executing atomic pipelines.
- Keep pen segments provisional until contact completion; rewind the whole contact on journal storage failure.
- Publish journal heads only after complete writes; reserve log records before replacing projects and roll reservations back on save failure.
- Compress MCRPLY02 events with metadata deltas, tile references and sparse XOR blocks; retain MCRPLY01 decoding.
- Cover partial-write failures, nested/output-schema rollback, redo restoration, old recordings and bounded event growth.

## 0.20.0

- Add a host-owned append-only document outcome journal with SHA-256 event/state chains and sealed archive verification.
- Preserve pressure/stabilization and typed DLL painting; batch raw pointer recording at stroke or 256-sample boundaries.
- Add a four-language time-lapse viewer, stepping/seeking, replay archives and bounded PNG frame export.
- Persist verified history in MICOPI03 projects; retain MICOPI01/02 reading and independent undo history.
- Expose replay actions/state through plugin schemas, workflow nodes, MCP and headless execution; never reexecute DLLs or file writes during playback.

## 0.19.0

- Organize examples by purpose, separate current screenshots from historical captures, and group reference schemas.
- Add an illustrated English design philosophy, documentation/directory indexes and Chinese, Japanese and Korean README editions.
- Establish Git source history, artifact boundaries, repository checks and local portable packaging.

- Default to English, with Simplified Chinese, Japanese and Korean display languages.
- Embed translation catalogs for workbench, settings, commands, shortcuts, tooltips and node controls; preserve protocol IDs and painting behavior.
- Add searchable ui.language with immediate preview, validated persistence and cancellation; support localized command/setting/node search.
- Select installed Windows CJK font fallbacks without bundling font packs. Recognize earlier bundled Chinese manifest titles.
- Rewrite project documentation, contribution guidance and issue templates in English; add localization tests and GUI captures.

## 0.18.0

- Register nodes through manifests or DLL descriptors; adapt all actions and public state using parameter/input/output schemas.
- Add a searchable plugin workflow editor, typed data/order connections and atomic graph edits.
- Expose node.catalog and workflow read/set/patch/validate/run/state/open through GUI, MCP and headless; compile to the existing pipeline.
- Persist graphs with undo, enforce types/cycles/revision/output checks and report partial execution. Editing never runs actions.
- Preserve pressure/stabilization and incremental image compositing; cache history metadata size.

## 0.17.0

- Add a dockable image node editor for layer sources, five filters, eight blend modes and a unique canvas output.
- Move compositing into an independent DLL using the optional SDK 1.2 typed region interface.
- Preserve source pixels, dirty-region rendering and the ordinary normal-layer fast path.
- Persist graph metadata and positions in MICOPI02 projects, retain MICOPI01 reading, and expose graph actions/resources for automation.

## 0.16.0

- Add app.describe, context.read and pipeline.run as a unified discovery/state/execution contract.
- Register schema-checked public state; enforce read-only scopes and isolate provider failures.
- Support cross-DLL calls, bounded depth/call budgets, typed JSON Pointer references, dry runs, revision guards and partial failure propagation.
- Publish MCP state resources and an independent AI-assistant DLL example; retain the typed pen hot path.

## 0.15.0

- Move brush, eraser, eyedropper, hand and zoom into an independent painting DLL.
- Add SDK 1.1 typed tool API, freezing stroke parameters and retaining pressure, stabilization, interpolation and rasterization.
- Lend strided pixels with tile history instead of per-point JSON or region copies; cache instances/contact state.
- Roll back the current stroke on tool failure. Add actual-DLL pixel/history parity and reproducible release benchmarks.

## 0.14.0

- Add Windows DLL loading, versioned C ABI, independent instances and balanced lifecycle handling.
- Provide a dependency-free Rust SDK/C header and native painting action examples.
- Support atomic pixel-region callbacks, action dispatch, plugin diagnostics and atomic contribution registration.
- Stage DLLs through build scripts and verify actual loading, invalid ABI rejection and JSONL/MCP/GUI parity.

## 0.13.1

- Fix real-window drag painting by forwarding activation to winit while suppressing native title repaint with WM_NCACTIVATE lParam=-1.
- Add native message-chain regression coverage and real mouse-drag verification.

## 0.13.0

- Consolidate appearance, layout, pen, shortcuts and plugins into searchable settings with modified filtering.
- Add resizable categories, JSON validation/editing, live preview, reset, persistence and cancellation.
- Store painting defaults and plugin preferences in settings.json; add shared --config-dir and settings UI effects.

## 0.12.0

- Share a window-free Session/Action core across GUI, JSONL and MCP.
- Load declarative presets, macros and panels at startup; separate host handlers and typed pointer routing.
- Add CLI, local GUI attachment, PNG snapshots, bounded events and revision guards.
- Reconcile plugin panels without reopening intentionally closed panels. Remove the alternate legacy execution entry point.

## 0.11.0

- Move the production workbench to egui/egui_dock and Glow/OpenGL.
- Add configurable appearance metrics, JSON settings and independent dock layout persistence.
- Preserve native pen history samples, partial textures, themes and command/shortcut behavior.
- Raise MSRV to 1.88 and provide project-local build tools and dependency license staging.

## 0.10.1

- Correct maximized work-area bounds, support negative monitor coordinates and add DPI-scaled outer padding.
- Align mouse/pen, cursor, panels and menus with the corrected client geometry.

## 0.10.0

- Adopt a small embedded Google Material Symbols Rounded subset for tools, menus and shortcut keycaps.
- Add configured shortcut tooltips, glyph/DPI checks and third-party notices.

## 0.9.0

- Add docking on all four sides and tab grouping, ordering, tear-off and group movement.
- Improve floating headers, shadows, borders and resize grips; persist groups and sizes.
- Add grouping commands and regression checks across docking, visibility and DPI.

## 0.8.0

- Separate Color, Brush, Navigator and Layers into dockable/floating panels.
- Add target previews, resizing, cancellation, persistence and input isolation from the canvas.

## 0.7.2

- Suppress native non-client title/frame flashes while retaining title metadata, DWM shadows and window visibility.
- Avoid redundant title updates and add hidden-window metadata/activation regressions.

## 0.7.1

- Restore DWM composition and native shadows for custom chrome.
- Request small Windows 11 corners when restored and square corners when maximized; match theme borders.

## 0.7.0

- Adopt an editor-style activity bar, sidebars, document toolbar, command center and status bar.
- Preserve configurable sidebar visibility, sizing, swapping, focus mode and themes.

## 0.6.2

- Theme dropdown menus and submenus, align shortcut columns and preserve keyboard navigation.
- Own menu drawing resources and handle synchronous native callbacks without reentrant state borrowing.

## 0.6.1

- Replace native title chrome with themed custom controls, drag/maximize behavior and dirty document titles.
- Retain resize borders, system cursors, save confirmation and monitor work-area bounds.

## 0.6.0

- Add a unified configurable command registry for keyboard, hold gestures and wheel combinations.
- Add command search and shortcut editing/recording with conflict validation and atomic settings.json persistence.
- Support Chinese/English/pinyin search, IME input and DPI-aware native controls.

## 0.5.0

- Adopt Photoshop-style bindings, hand/zoom gestures, opacity digits, hardness steps and foreground/background color operations.
- Generate shortcut references and hints from the command registry.

## 0.4.1

- Fix continuous resize layout updates and fit/manual view behavior.
- Add appropriate resize/move cursors and consistent monitor-DPI coordinates.

## 0.4.0

- Improve themes, hierarchy, rounded controls, sliders, spacing and small-window clipping.
- Reduce transparency checker contrast and add visual regression captures.

## 0.3.0

- Add compact painting workbench, HSV/RGB controls, six presets, navigator and layer thumbnails.
- Add menus, project tabs and three themes.

## 0.2.1

- Add brush outline cursor responsive to size, zoom and pressure, with an independent clipped overlay.

## 0.2.0

- Add Windows Ink pressure/coalesced samples/eraser support, stabilization and pressure interpolation.
- Add workspace preferences, resizable/swappable sidebars and themes.

## 0.1.0

- Initial native Rust Windows painting application with brush, eraser, picker, layers and history.
- Add zoom, pan, project files and PNG import/export, initially without third-party Rust dependencies.

# User Brush and Eraser Presets

User presets are bounded profile data, separate from registered plugin tools and
document history. They save a complete Brush or Eraser setup without
changing either color swatch. This source increment is awaiting CI validation;
physical tablet testing and reviewed screenshots remain separate evidence.

## Using the library

The Brush panel's **My Brushes** section offers **Save Current Brush**, search,
Rename, **Update from Current Brush** and Delete. Its library menu imports,
exports or explicitly reloads saved brushes. User names remain untranslated.
Unavailable providers stay visible with a reason instead of being silently
replaced. JSON file pickers use the existing native dialog path; environments
without it open a prefilled command form.

Built-in presets remain immutable registered tool contributions. Selecting one
continues to apply its existing partial `tool.select` parameters. A user preset
instead stores twelve required scalar/dynamics values:

`radius`, `opacity`, `hardness`, `stabilizer`, `pressure_size`,
`pressure_opacity`, `pressure_gamma`, `minimum_radius`, `spacing`,
`minimum_opacity`, `flow` and `opacity_mode`.

[Analytic tip geometry](brush-tips.md) adds optional `tip_shape`, `tip_roundness`
and `tip_angle` fields. Missing fields mean Round/1/0, and applying a legacy
twelve-field record explicitly restores those defaults. [Brush symmetry](native-brush-symmetry.md) similarly adds optional
`symmetry`, `symmetry_x` and `symmetry_y`; legacy records restore off/center.
The action schema and data decoder share the same twelve required keys. Complete
public `painting.tool` state still includes all geometry/symmetry defaults. Nondefault geometry is
retained through Save/Update/Apply and bundle import/export. Default geometry
stays omitted, preserving the older twelve-field representation; strict older
preset readers may reject records with the new fields.

Both `color` and `background_color` are excluded. Applying a preset preserves
the artist's foreground and background swatches. Optional [sampled tips and
grain](brush-tips.md#sampled-nibs-and-grain) use `tip_bitmap`, `texture`,
`texture_scale` and `texture_depth`. The 64 × 64 A8 stamp is embedded directly
in the preset and bundle. Older presets reset to an empty stamp, no texture,
scale 1 and full depth. Availability checks include the DLL pattern capability.

Presets also retain [brush variation and adaptive stabilization](brush-tips.md#brush-variation-and-adaptive-stabilization).
Older user records restore zero variation and classic stabilization. Built-in
painting presets reset variation while retaining the current adaptive setting.
The variation seed travels with the brush. The background swatch for color
variation comes from the current drawing session.

The optional [custom pressure curve](brush-tips.md#custom-pressure-curves)
travels with the preset alongside its gamma. Applying an older user preset
clears the current control points and restores the preset's gamma. Saving
without custom points omits the optional field.

## Brush stroke previews

The Brush panel shows a miniature pressure stroke for each visible built-in
and saved brush. The larger strip under **Brush Tip** follows the current
settings. Release a slider to refresh the samples. A blank sample with
zero Flow or Opacity shows which control needs adjustment.

The desktop queues up to eight jobs on one worker. Changing a brush or
library replaces the matching cache entry. Discarded cards cannot receive
late images. Drawing and slider drags reuse prior textures, and uploads
resume after release. Providers with the earlier brush source table keep
the basic card illustration. No additional image files are saved.

Use the read-only `brush.preview` action to compare tools without switching
the active brush, changing the document, recording an edit or ending a stroke.
Check `painting.tool.capabilities.stroke_preview` for current tool support.

```json
{"action":"brush.preview","args":{}}
{"action":"brush.preview","args":{"tool_id":"ink","overrides":{"pressure_curve":[12,45,87]}}}
{"action":"brush.preview","args":{"preset_id":1,"expected_library_token":2}}
```

Omit both selectors to preview the current parameters. A `tool_id` previews
selecting that tool, including its built-in parameter patch. A `preset_id`
uses the saved parameters. The optional library token rejects stale reads.
Use one selector at most. The optional `overrides` object accepts the same
fields as `brush.set` and applies only to this request.

The result includes `tool_id`, preview `radius`, `width` 192, `height` 48,
`format` `a8` and `data`, a Base64-encoded array of 9,216 coverage bytes in
row order. A value of 255 means full paint or full erasure. The host scales
radius to twice the square root of the brush radius, clamped to 1.5–12 px.
The bundled DLL draws a fixed pressure sweep using the real tip, spacing,
texture, variation, stabilizer, Flow and opacity controls. This sample shows
the coverage of a single stroke. Color, selection, layer effects, masks,
locks and symmetry are outside the preview.

## Shared commands and state

Desktop [Brush and Eraser switching](painting-tools.md#switch-between-brush-and-eraser)
keeps two temporary setups. Scripts can reproduce a switch with one
`tool.select` request. Supply the registered Brush or Eraser `tool` ID
and an optional complete `parameters` object in the same format as a user
preset. Copy `canvas.state.parameters` and remove `color` and
`background_color` before sending it. The action keeps both live swatches.
The desktop also copies live symmetry settings into its request.

With `parameters` present the snapshot replaces the registered defaults.
Omitted optional fields take their baseline values. An incomplete snapshot,
an unexpected field or a different tool kind fails validation. A successful
switch advances one revision and adds no pixel Undo step. Replay stores
the resolved tool and parameters. Omitting `parameters` keeps the usual
registered tool behavior in every client.

| Action | Arguments and effect |
| --- | --- |
| `brush.presets.query` | Contact-safe cached library, built-in/user availability and matching information; no file I/O |
| `brush.presets.upsert` | Complete `name`, `owner`, `tool_id`, `parameters`; omit `preset_id` to create, include it to replace an existing record |
| `brush.presets.delete` | Remove one explicit `preset_id` without recycling its identity |
| `brush.presets.apply` | Resolve one `preset_id`, finish an accepted contact through the checked pointer boundary, then select its real tool and apply the complete resolved setup |
| `brush.presets.import` | Read a bounded bundle from `path` and assign fresh local IDs in file order |
| `brush.presets.export` | Write explicit `preset_ids` to `path`; report selected IDs, byte count and SHA-256 |
| `brush.presets.reload` | Explicitly reload the active profile's library without resetting painting defaults |

The read-only public state is `painting.presets`. Its query action and state are registered by the painting package; the Brush package owns the library mutation commands and compiled controls. Query returns `version`,
`library_token`, `library`, `user`, `builtin`, `matching_preset_ids` and
`profile_path`. Each user row includes its preset, availability, reason and
matching status. Other actions accept optional `expected_library_token` for
stale-library protection; this token is Session-local and is not a persisted ID
or document revision. Schemas describe the complete arguments for command
forms, workflow nodes, MCP and headless clients.

File and library edits require idle Brush/Hand contacts and reject through the
shared admission path. Apply checks the exact tool owner, Brush/Eraser kind,
native provider and required parameter capabilities before sending one checked
UP for an active contact. Invalid or unavailable presets leave that contact
untouched. Failures while committing an already accepted contact propagate;
there is no promise to resurrect physical pen input after an I/O failure.

CRUD, import, export and reload are external profile effects: they create no
canvas Undo and are rejected inside document-atomic execution. Apply uses the
existing tool/parameter transaction contract; idle atomic failure restores its
painting state. Do not confuse the library token with canvas Undo or a durable
contact-completion guarantee.

## Storage and interchange

The active `settings.json` owns an optional `brush_presets` object:

```json
{"version":1,"next_id":1,"items":[]}
```

At most 128 user records are stored. IDs are positive 32-bit values, stored in
ascending order; `next_id` can reach the exhausted sentinel 4294967296. Normal
library mutations never recycle deleted IDs; same-Session reload/settings updates
also reject a regressed counter. Loading a manually reset/replaced identity space
with a lower counter requires a restart or new Session; library tokens do not carry across
Sessions. A never-used default library stays omitted
unless the root field was explicit. Unknown supported settings root fields and
explicit preferences survive saves. Library changes validate and atomically
replace the profile before publishing the new cache. If another editor changed
the profile library, reload explicitly before retrying.

Each record contains only `id`, `name`, `owner`, `tool_id` and `parameters`.
Names must be nonblank, control-free and at most 512 UTF-8 bytes. Owner/tool IDs
use the registered contribution identifier syntax. Parameters are complete and
use the same raw numeric validation as ordinary painting settings, including
the canonical `spacing` boundary. Missing or differently owned providers may
be stored, but Apply reports them unavailable. The native fallback is the same
Brush/Eraser provider resolution used by painting, not a new preset engine.

Interchange is strict data-only JSON:

```json
{"format":"micopi.brush-presets","version":1,"items":[]}
```

Bundles are limited to 1 MiB and 128 records. Future versions, unknown fields,
duplicate source IDs, incomplete parameters and invalid values reject the
whole import. All records validate before publication; successful imports map
source IDs to fresh local IDs in input order. No actions, handlers, code or
assets are accepted. Exports accept explicit user IDs only and protect the
active settings file, including canonical path aliases. Import/export results
include the source/output byte count and SHA-256 digest.

## Ownership, replay and performance

The Session loads a typed library cache for both desktop and CLI. Only explicit
file operations read disk. A dedicated desktop cache-sync effect updates the
settings model without applying painting defaults; later settings saves retain
the latest library and supported unknown root fields. Cached UI cards rebuild
when the library token changes; matching compares the resolved scalar and tip
values directly. Preset storage introduces no registry injection, new dependency
or per-MOVE file/JSON work. Tip geometry uses the separately negotiated optional
native options tail described in its [guide](brush-tips.md).

Existing replay metadata records the resolved tool and painting parameters,
not a dependency on the preset file. Verified outcome playback therefore needs
neither the library nor its DLL. Successful preset source context records the
handler result; import/export context retains the reported digests. Replay does
not repeat profile writes or other external effects.

Storage/codec, Session, actual UI and tiny CLI/MCP regressions are authored and
wired for CI. They cover raw numeric boundaries, identity allocation, both
swatches, provider failures, contacts, cache synchronization, external effects,
atomic Apply and DLL-free replay. No throughput or hardware claim follows from
those synthetic fixtures.

See [Painting tools](painting-tools.md), [Stroke opacity](stroke-opacity.md),
[Command admission](command-contact-admission.md) and
[Settings schema](reference/settings.schema.json).

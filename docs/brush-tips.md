# Brush and Eraser Tips

Brush and Eraser contacts support round/elliptical and square/rectangular tips
with a fixed document-space angle. The Brush panel, searchable Painting settings,
presets, action nodes, MCP and headless clients share the same scalar parameters.
The same contacts can use a sampled nib, document-aligned texture, seeded
variation and adaptive stabilization. Tilt, barrel rotation and automatic
alignment with the direction of travel remain planned.

## Shape, size and angle

| Parameter | Values | Default |
| --- | --- | --- |
| `tip_shape` | `round` or `square` | `round` |
| `tip_roundness` | 0.25–1; minor/major diameter ratio | 1 |
| `tip_angle` | -180–180 degrees, clockwise in document coordinates | 0 |

The existing radius defines the major semiaxis. A round tip with a ratio below
1 is an ellipse; a square tip with a ratio below 1 is a rectangle. Positive
angles rotate the major axis clockwise, with document X pointing right and Y
pointing down. The base angle stays fixed throughout a contact. Pressure size scales
both axes, and pressure opacity, hardness and stabilization keep their existing
contracts. [Flow and stroke opacity](stroke-opacity.md) apply to both shapes on
RGBA and raw A8 painting targets. Fill and gradient actions keep their own shape
and opacity semantics.

The canvas outline and Brush-panel preview show the nominal rotated tip contour.
The outline follows the existing size/pressure feedback; it is not a prediction
of antialiased coverage, accumulated Flow, selection clipping or feather effects.
The circular default retains the existing circle outline. Noncircular contours
use cached bounded geometry, with no change to the native tool ABI's UI boundary.

## Sampled nibs and grain

1. Draw a shape on a transparent layer, or select a region of line art.
2. Select Brush or Eraser. Open **Sample tip** beside the brush swatch.
3. Choose **Layer Alpha** for transparent artwork, **Dark Ink** for dark lines
   on light paper, or **Selection Shape** for the selected area alone.
4. Choose **Smooth**, **Paper**, **Weave** or **Dots**. Adjust **Grain Scale**
   and **Grain Depth** when a texture is active. Increase **Dab Spacing** to
   separate individual stamps.
5. Use **Save Current Brush** to keep the result. **Clear Sampled Tip** restores
   the round shape without clearing the surface texture. Choosing **Smooth**
   removes grain and resets scale and depth.

The swatch shows a 64-pixel dab at full pressure, before Flow and opacity.
It is cached across pointer movements, size and color changes. The cursor
traces the sampled silhouette including holes, rotation, view reflections
and symmetry. A relative threshold and a budget of 320 vertices across 20
paths simplify very noisy silhouettes. This does not reduce painting detail.

### Capturing a sample

```json
{"action":"brush.tip.capture","args":{"source":"ink"}}
{"action":"brush.tip.clear","args":{}}
```

`brush.tip.capture` defaults to `alpha`. It reads the active raster before
layer effects and masks. The `ink` mode weights opacity by inverse grayscale.
The `selection` mode needs an active selection and reads its coverage alone.
An active selection frames and clips the raster, including feathered edges.
Without a selection, the tight bounds of the sampled marks are used.
The painting DLL fits the frame inside a centered 64 × 64 square using area
averaging. The source layer, selection, brush colors and pixel Undo are
unchanged. The result uses a hard square, full roundness and zero rotation.
The action publishes one revision with `source`, `tip_bitmap` and `revision`.
Empty samples, unsupported providers or an active contact leave the previous
tip intact. Check `painting.tool.capabilities.tip_sources` before capture.

### Pattern fields

| Parameter | Values | Default |
| --- | --- | --- |
| `tip_bitmap` | Standard padded Base64 with 4,096 nonblank row-major A8 bytes, or an empty string | Empty |
| `texture` | `none`, `paper`, `canvas`, `dots` | `none` |
| `texture_scale` | 1–8 whole document pixels per texture sample | 1 |
| `texture_depth` | 0–1, from no grain to full strength | 1 |

```json
{"action":"brush.set","args":{"texture":"paper","texture_scale":2,"texture_depth":0.65}}
{"action":"brush.set","args":{"tip_bitmap":"","texture":"none","texture_scale":1,"texture_depth":1}}
```

The 64 × 64 bitmap travels with the brush. Zero means no coverage and 255
means full coverage. Its origin is the upper left. Use a hard square with
roundness 1 to preserve the entire stamp. A round tip clips its corners.
The bitmap follows the contact's angle, size and reflections. A prefiltered
pyramid softens aliasing as pressure shrinks the nib. Texture stays at the
same document pixels across the whole stroke, including reflected marks.
Both multiply the dab's coverage before the existing selection, flow,
opacity and alpha-lock rules. Texture does not change canvas resolution.

`painting.tool.capabilities.pattern` reports provider support. Nondefault
pattern settings require that support at preset application and pen down.
Public state reports all four fields. Defaults are omitted from persisted
data, and applying a legacy brush or a built-in painting preset clears a
previous stamp and grain. Base Brush and Eraser keep the current pattern.
Projects and verified recordings retain the result without a bitmap file.

## Custom pressure curves

Open **Brush → Pressure Dynamics → Custom**. Three handles set output at
25%, 50% and 75% pen pressure. Each handle stays between its neighbors. The
endpoints stay at 0% and 100%. The editor samples the current gamma to place
the initial handles. Drag vertically and release once to update the Session.
Escape, focus loss or a change to the source document or revision cancels
the drag. **Tapered ink** gives a fine start and a stronger finish. **Light
hand** reaches the same width with less force. Both are starting points.

To keep a response across sessions, save a user brush or search Settings for
**Custom Pressure Points** and select **Use Current Curve**. The settings
editor accepts precise output percentages. A custom curve overrides gamma
until disabled.

```json
{"action":"brush.set","args":{"pressure_curve":[12,45,87],"pressure_size":true,"pressure_opacity":true,"minimum_opacity":0.2}}
{"action":"brush.set","args":{"pressure_curve":[]}}
```

`pressure_curve` accepts three nondecreasing integers from 0 to 100. An
empty array restores the retained gamma. Setting `pressure_gamma` alone
also clears the custom curve. In a patch with both fields, the points win.
Settings use `painting.pressure_curve`. Bind or search for
`brush.pressure.taper`, `brush.pressure.light` and `brush.pressure.gamma`.
Check `painting.tool.capabilities.pressure_curve` before using a custom curve.
A missing provider capability rejects the contact before painting.

The painting DLL prepares a monotone cubic response once per contact and
samples it after stabilization, before size and opacity minimums. The same
mapping applies to Brush, Eraser and mask contacts. A real pressure of zero
still deposits no ink. Mouse input bypasses pressure. The native
`TOOL_OPTION_PRESSURE_CURVE` bit requests a 176-byte x64 structure with a
160-byte dynamics prefix, three output percentages and a zero reserved word.
Legacy prefixes reset the response to gamma. Default persisted settings,
projects and recordings omit the empty curve.

## Brush variation and adaptive stabilization

Open **Brush Variation** in the Brush panel and choose **Natural** for subtle
line work. For leaves, flecks or fabric, choose **Scatter**, increase **Dab
Spacing** and choose a background swatch for a second shade. **Next Pattern**
changes the seed. **Off** clears the variation group and keeps the nib and
texture. The cursor and swatch show the base shape before variation.

Enable **Adaptive Stabilizer** to smooth slow strokes while following quick
sweeps more closely. The existing Stabilizer slider controls its strength.
Zero keeps direct positioning. Classic stabilization remains the default.
Adaptive mode starts at the first positive-pressure sample, tracks signed
velocity and limits the trailing distance in document pixels. It keeps the
pressure filter, flushes to the final contact sample on release and adds no
timer, future-sample queue or extra stroke.

```json
{"action":"brush.set","args":{"adaptive_stabilizer":true,"stabilizer":0.35,"variation":{"size":0.3,"opacity":0.1,"angle":22,"scatter":0.25,"color":0.2,"seed":923}}}
{"action":"brush.set","args":{"variation":{}}}
```

Omitting `variation` preserves it. Supplying an object replaces the group,
with zero for each omitted member. The panel displays fractions as percentages.

| Member | Range | Effect |
| --- | --- | --- |
| `size` | 0–1 | Maximum fractional reduction after pressure sizing |
| `opacity` | 0–1 | Maximum fractional reduction in mark opacity |
| `angle` | 0–180 | Maximum rotation in either direction, in degrees |
| `scatter` | 0–2 | Disk radius in pressure-adjusted brush radii |
| `color` | 0–1 | Maximum mix toward the background color for RGBA Brush |
| `seed` | 0–4294967295 | Unsigned integer selecting the pattern |

Channels use independent hashes of the seed, the first source mark position
rounded to 1/16 pixel and the spaced mark index. Changing tint leaves mark
placement alone. Each positive source mark is varied once before reflection.
Spacing follows the original centerline. Dab mode colors individual marks.
Stroke opacity mode picks one tint per contact to keep repeated passes
consistent. Eraser and raw A8 targets ignore color. Swatches remain unchanged.

Search or bind `brush.variation.off`, `brush.variation.soft`,
`brush.variation.scatter`, `brush.stabilizer.adaptive` and
`brush.stabilizer.classic`. Settings use `painting.variation.*` and
`painting.adaptive_stabilizer`. Check `painting.tool.capabilities.dynamics`
before using nondefaults. Projects and user presets store nondefaults.
Replay consumes verified pixel outcomes without running the brush DLL.

### Measuring response

The native `adaptive_response` tests feed 96 samples at 18 px/s with alternating
vertical noise of ±0.55 px, then 96 samples at 1,200 px/s. Measurements cover
the last 64 samples of each segment. The test exercises 1, 4, 8 and 16 ms input
intervals, clock wrap, pauses, pressure changes and corners. At 8 ms the
local synthetic run produced these distances in document pixels.

| Strength | Slow vertical RMS, classic | Adaptive | Fast mean trailing, classic | Adaptive |
| --- | ---: | ---: | ---: | ---: |
| 35% | 0.1631 | 0.1370 | 4.323 | 2.030 |
| 75% | 0.0933 | 0.0721 | 7.835 | 4.350 |

These are filter measurements. End-to-end tablet and display latency still
requires physical testing.

## Shared commands and defaults

```json
{"action":"brush.set","args":{"tip_shape":"square","tip_roundness":0.5,"tip_angle":30}}
{"action":"brush.angle.adjust","args":{"delta_degrees":15}}
```

`brush.angle.adjust` accepts a finite delta from -180 to 180 and wraps the result
to `[-180,180)`. Its result contains resolved `parameters` and the published
Session `revision`. It changes painting intent rather than document pixels and
adds no canvas Undo record. Idle document-atomic failure restores the parameters;
the existing revision and outcome-recording contracts still apply.

These searchable, bindable macros are deliberately unbound by default:

| Action | Clockwise delta |
| --- | --- |
| `brush.angle.clockwise` | +1 degree |
| `brush.angle.counterclockwise` | -1 degree |
| `brush.angle.clockwise_coarse` | +15 degrees |
| `brush.angle.counterclockwise_coarse` | -15 degrees |

The angle action validates the selected Brush/Eraser provider and new parameters
before intentionally finishing an accepted contact through the checked pointer
UP boundary. A missing tip capability rejects without ending that contact.
`brush.set` retains its existing tool-parameter admission semantics. Setting an
angle is not an instruction to alter an already frozen native contact in place.

Searchable startup defaults use `painting.tip_shape`, `painting.tip_roundness`
and `painting.tip_angle` in `settings.json`. Public `canvas.state.parameters` and
`painting.tool.parameters` always report all three resolved values. Persistence
omits Round/1/0 defaults, retaining older parameter bytes and recording hashes.
Explicit nondefaults require a reader that understands these fields.

[User brush presets](brush-presets.md) retain twelve required scalar/dynamics
fields and add these three optional geometry fields with Round/1/0 defaults.
Applying a legacy twelve-field record resets current geometry to those defaults;
nondefault geometry survives save, update, export, import and Apply. Foreground
and background swatches remain excluded. Built-in round presets reset geometry;
base Brush/Eraser tools retain current geometry. Strict older preset readers may
reject records containing the new fields.

## Native coverage and compatibility

The optional `micopi_tool_options_v1` feature bit
`TOOL_OPTION_TIP_GEOMETRY` (`0x10`) negotiates an 80-byte `ToolOptionsTip` tail
without changing existing v1 tables or `ToolParameters`. Its unchanged 64-byte
`ToolOptionsStroke` prefix is followed by shape at offset 64, roundness at 68,
angle at 72 and a zero reserved word at 76. Shape IDs are Round 0 and Square 1.
Native code validates the complete requested tail, finite ranges, flags and
reserved values before freezing the contact. Prefix-only options reset geometry
to Round/1/0. See [Native Plugins](native-plugins.md#analytic-tip-geometry).

Any nondefault geometry field requires the capability, including a nonzero
angle on a circular tip. Unsupported contacts reject before DOWN exposes pixels
or materializes a uniform A8 plane. Older DLLs continue to support default round
contacts; older hosts continue through the old prefixes. Discovery reports
`painting.tool.capabilities.tip_geometry` for the selected painting tool and
`plugins.registry.native[].tool_options.tip_geometry` for each provider.

Round/1 retains the previous radial raster arithmetic exactly, regardless of
angle. Nondefault tips use physical-distance antialiasing and normalized hardness
falloff: the rectangle uses an exact signed distance, while the ellipse uses a
first-order normal-distance estimate. This is a defined native approximation,
not an exact closest-point solve or a Photoshop pixel-parity claim. Selection,
alpha lock, grayscale A8 targets and per-stroke origin recomposition retain
their existing blending rules. Nondefault spacing uses the minor diameter and
the existing half-pixel minimum interval.

## Bounds and verification status

The DLL caches base angle trigonometry before DOWN and resolves geometry per
dab. Only angle variation and scatter require per-mark trigonometry.
Conservative rotated bounds enclose antialiased coverage; row-span culling skips
pixels outside a wider safe enclosure. Painting remains scoped to host region
loans, dirty rectangles and tiled Undo. No sampled asset, new dependency,
per-MOVE JSON, file access, registry lookup or whole-frame geometry buffer is
introduced. Stroke influence keeps its existing sparse coverage bounds.

Authored native, Session and actual-control/cursor regressions cover independent
hard-rectangle stencils, exact quarter turns, pressure/stabilization, RGBA and
A8 blending, capability rejection, presets, rollback, chunk continuity and
outcome replay. The transport smoke checks small fixtures across JSONL/MCP,
projects, Undo/Redo and playback without DLLs:

```powershell
python scripts/smoke-brush-tips.py --cli <built-cli>
```

CI also selects the ignored Release `bounded_tip_cost` probe. It uses synthetic
64x64 RGBA/A8 frames, 41 samples per contact and nine measured contacts after a
warm-up for four shapes in Dab/Stroke modes. It reports timing, candidate/positive
pixel visits, region-loan work and retained coverage separately. Its scope
excludes frame setup, Undo capture, Session validation, journaling, GUI and tablet
input. Results remain pending; no latency, throughput, screenshot or physical
device compatibility claim follows from authored tests. See
[Development](development.md) for actual verification records and resource limits.

## Ownership

`src/application/brush_tip.rs` owns the scalar enum/defaults, while
`src/plugins/brush_tip.rs` owns the angle action's shared admission. The SDK and
host negotiate the optional tail; `plugins/painting/src/tip.rs` owns geometry and
native raster coverage. `plugins/brush/tip_geometry.rs` owns cached presentation
contours, and Brush/Canvas feature UI adapters present those contours. Session,
native and UI regression files plus `scripts/smoke-brush-tips.py` exercise these
boundaries without introducing a separate editing path.

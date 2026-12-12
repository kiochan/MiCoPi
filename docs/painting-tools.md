# Painting dynamics, fill and gradients

## Choosing colors

Hold **Alt** while painting or press **I** to select the Eyedropper.
Hover with the mouse or pen to magnify a 7 × 7 patch of document pixels.
The outlined square marks the sample. The strip below compares the current
foreground on the left with the new color on the right. Click or touch
down to pick that color. Release Alt to return to the current tool.

The magnifier follows view mirroring and shows the composited artwork.
The swatch and hex value use the exact RGB that the picker returns, even
on translucent edges. A fully transparent sample leaves the foreground
unchanged. The preview shrinks or disappears when space is tight. Disable
**Eyedropper Preview** in Painting settings (`ui.eyedropper_preview`)
to keep just the crosshair. Hovering creates no edit or recording event.

Enter a three- or six-digit hexadecimal color in the Color panel, with or
without `#`. Press Enter or leave the field to apply a valid color. Escape
discards the draft. A partial or invalid entry keeps the original color.

Recent Colors remembers eight distinct colors from desktop brush contacts,
fills and gradients for the current session. Moving around the wheel,
erasing and painting a mask with the brush leave the row unchanged. Click
any recent or built-in swatch for the foreground, or right-click it for
the background. Recent colors stay outside project files and Undo.

The Brush panel places **Opacity** and **Flow** together. **Limit opacity per
stroke** keeps one continuous stroke within its opacity limit while Flow controls
how quickly it builds; lift the pen for another coat. **Glazing Marker** selects
40% Opacity, 25% Flow and this mode. Default **Build Up** with Flow 100% preserves
the existing per-dab pixels. See [Brush opacity and Flow](stroke-opacity.md) for
pressure, selection, storage bounds and compatibility. These controls apply to
Brush/Eraser contacts; fill and gradients retain their own opacity semantics.

Open **Brush → Pressure Dynamics** and enable pressure for size, opacity or
both. Choose **Light touch** (0.65), **Linear** (1.00) or **Firm touch** (1.70).
Drag the curve up to reach a stronger response with less pressure, or down
to keep fine lines longer. Double-click to return to linear. The numeric
control accepts gamma from 0.25 to 4.00.

Choose **Custom** to tune light, medium and firm pressure separately. Start
with **Tapered ink** for fine starts and strong accents or **Light hand** for
an earlier response. Drag any of the three points vertically. The strip
previews the result while you drag. Release to keep it or press Escape to
cancel. A preset change during a drag takes priority. Choose **Custom** again
to return to the previous gamma. Double-clicking the graph sets Linear.
See [Custom pressure curves](brush-tips.md#custom-pressure-curves).

The horizontal axis shows input pressure and the vertical axis shows its
response before minimums. A marker follows the pen while drawing. The strip
below illustrates the relative width and opacity from light to firm pressure,
including Minimum Size, Minimum Opacity and the selected opacity. It omits
spacing, Flow, tip shape and layer blending. The graph stops accepting edits
during a drawing contact.

The three gamma buttons use the same commands as `pressure.soft`, `pressure.linear`
and `pressure.firm`. Changes use `brush.set` in the current Session. Save a
brush preset or use Painting settings to keep a response across sessions.
Mouse input ignores pressure. Zero-pressure pen samples deposit no paint.

Some pens report a zero-pressure contact before the first positive sample.
The first positive pressure enters the curve at its measured value even with
stabilization enabled. Position filtering still follows the Stabilizer control.
When the tip moves less than one dab interval during that transition, Brush
and Eraser start spacing at the first positive mark. This keeps small dots
and short taps visible without stamping again on a stationary release.

On a quick lift, the pressure filter limits excess pressure to the smaller
of 0.06 and half the current pressure. This helps the tip narrow while keeping
small input fluctuations smooth. A zero-pressure Move ends the trail at the
last pressed position. Renewed pressure starts a new mark without drawing
across the gap. Both marks share the same stroke opacity limit and Undo step.
A zero-pressure Up still uses the preceding pressure to reach the release
position when the pen was drawing. These rules apply to Brush and Eraser
on raster layers and masks. Mouse input keeps its fixed pressure behavior.

With pressure size enabled and spacing at or below 50%, a quick increase
in pressure can widen the tip before the next mark. If the pen already
traveled the previous interval but falls short of the wider interval,
the brush places one mark at the new size and measures spacing from there.
Stationary samples and larger spacing settings keep their usual behavior.

### Recognize the active preset

Selecting a preset such as **Pencil** keeps **Brush** highlighted in Tools.
Tool Options shows the preset name alongside the controls. An eraser preset
highlights **Eraser**. Reordering or hiding icons in Settings changes the
strip independently of the current selection.

### Switch between Brush and Eraser

Select **Pencil** and tune it for line work. Press **E**, choose an eraser
tip and make it larger. Press **B** to return to the same pencil, then **E**
to get the large eraser back. The two Tools buttons work the same way.
Pressing the shortcut for the tool already in use keeps the current settings.

The first switch to a tool uses its usual defaults. Each subsequent switch
restores its last preset, tip, texture, dimensions, opacity, pressure response
and stabilization, even after using the Hand or Eyedropper. Foreground and
background colors and symmetry axes stay shared. Choosing a preset explicitly
always applies that preset.

The two setups last until you close the app. Save a favorite in
[My Brushes](brush-presets.md) for future sessions. To use one setup for
both tools, turn off **Separate Brush and Eraser Settings** in Settings
under Painting, or set `ui.remember_brush_eraser` to `false`.

### Erase with the current brush

Hold **Backtick** (the grave accent key) before starting a brush stroke
to erase with that tip, size, texture, pressure response and stabilizer.
A small minus beside the cursor marks erasing. Release the key to paint
again on the next stroke. Each stroke keeps its starting tool through
release, so lifting the key midway never leaves a stripe of paint.

The selected preset, foreground color and recent colors stay in place.
On a mask, erasing restores coverage. Unlock transparency before erasing
layer pixels. Press **E** to switch to the Eraser until you switch back.
Hover over Eraser for both shortcuts, or search for **Temporary Eraser**
in Keyboard Shortcuts. Set `keybindings.hold.erase` to `[]` to disable it.

Automation can request the same single-stroke override without changing
the selected tool. Send the following arguments to `canvas.stroke`.

```json
{"points":[{"x":12,"y":20,"tool_override":"eraser"},{"x":48,"y":20}]}
```

### Adjust the brush on the canvas

With Brush or Eraser selected, hold **Alt** and drag the **right mouse
button**. For a pen or the left mouse button, hold **Ctrl+Alt** when
you start the drag. Move right to enlarge the tip, left to shrink it,
up for a harder edge or down for a softer one. A small motion threshold
on each axis helps you adjust one value at a time.

The outline stays at the starting point. It uses the current tip geometry,
view zoom and symmetry, with the nominal diameter in document pixels.
The adjustment ignores contact pressure. The readout shows diameter and
hardness. Release to keep both values, or press **Esc** to discard them.
Losing focus or changing the tool or document cancels the draft. The
gesture never applies paint or creates an Undo entry.

Hover over **Size** to see your bindings. In Keyboard Shortcuts, search for
**Adjust Brush** to change the two holds independently. A custom modifier
does not change the mouse button. Existing bindings for temporary picking
and zooming still work. For example, the following setting moves the pen
gesture to **Ctrl+Shift** and disables the right-drag gesture.

```json
{"keybindings":{"hold.brush_adjust":["Ctrl+Shift"],"hold.brush_adjust_secondary":[]}}
```

Only the desktop handles the drag. A changed release issues one `brush.set`
with `radius` and `hardness`. Automation can use the same action directly.
A 24 px diameter and 70% hardness correspond to `{"radius":12,"hardness":0.7}`.

### Straight strokes

Hold **Shift** before touching down with Brush or Eraser, then drag horizontally,
vertically or diagonally. After the first small movement the desktop locks to
the closest 45° direction through the starting point. You can release Shift
and reverse along that line until you lift the pen or mouse button. The cursor
and final release follow the same line, including in a mirrored view.
Pressure, stabilization, symmetry and Undo use the normal painting contact.

Search for **Straight Stroke (Hold)** in shortcut settings to change or disable
the gesture. In `settings.json`, set `keybindings.hold.straight_stroke` using
the literal command ID as shown below. An existing explicit Shift binding
takes priority over this new default.

```json
{"keybindings":{"hold.straight_stroke":["Ctrl+Shift"]}}
```

This is a desktop gesture. Automation can submit collinear points through
`canvas.stroke`. Recorded contacts already contain the constrained coordinates.

### Brush tips and spacing

[Analytic tips](brush-tips.md) add Round/Square shape, 25–100% roundness and a
fixed clockwise angle shared by Brush/Eraser, the nominal cursor/preview,
searchable defaults and user presets. A narrowed round tip forms an ellipse;
a narrowed square forms a rectangle. Pressure scales both axes. This source
increment and its synthetic cost probe are pending CI; sampled/textured tips
and tilt/rotation dynamics remain planned.

**Dab Spacing** controls stamp distance as a fraction of brush diameter: 0.01–2 (1–200%), with the original 0.11 (11%) default. Larger spacing creates separated marks and reduces stamp callbacks, trading continuous coverage for a different brush appearance. **Minimum Opacity** under Pressure Dynamics retains a fraction of brush opacity at light pressure when pressure opacity is enabled. The response becomes `minimum + (1 - minimum) × pressure^gamma`; zero pressure still deposits nothing. Mouse strokes ignore this floor. Both controls support `brush.set`, project replay metadata and startup settings as `painting.spacing` and `painting.minimum_opacity`.

```json
{"action":"brush.set","args":{"spacing":0.25,"pressure_opacity":true,"minimum_opacity":0.2}}
```

Options are copied into the native contact at DOWN, without extra configuration calls or JSON on MOVE. The optional `micopi_tool_options_v1` extension leaves existing tool tables and parameter sizes unchanged. Older DLLs accept default settings; unsupported custom values fail explicitly. New DLLs use legacy defaults with an older host. Default spacing, minimum opacity, Flow and mode fields are omitted from replay parameter metadata to preserve old recording hashes; public `canvas.state.parameters` and `painting.tool.parameters` report them explicitly. Nondefault recordings require a host that understands the new parameters. Settings stores the new startup defaults as `painting.flow` and `painting.opacity_mode` (`dab` / `stroke`).

Choose **Flood Fill** in the Brush panel, set **Fill Tolerance** and click a pixel. The operation fills the four-connected region on the current visible layer, using the foreground color and brush opacity with source-over blending. Clear **Contiguous Fill** to fill every seed-matching pixel across the current layer, including disconnected regions. The default remains four-connected fill. By default the bucket samples the active layer. Enable **Sample Merged** to trace boundaries on the visible composite while painting only the active layer. Tolerance is 0–255, compared with the seed in premultiplied 8-bit RGB and alpha; transparent pixels with different hidden RGB therefore belong to the same region at tolerance zero. Higher tolerance compares every candidate with the original seed, rather than accumulating differences along a path.

### Coloring under a line art reference

1. Right-click the ink in Layers and choose **New Flats Layer**. MiCoPi
   pins that raster for Flood Fill and Magic Wand, inserts a transparent
   sibling directly underneath and selects its pixels for painting.
   **Start Flats Under Active Layer** does the same from the command palette.
2. Select Flood Fill and click inside a shape. Try **Fill Expansion** at
   1 px to cover antialiased edges. For separate skin, clothing and hair
   layers, click **New Flats Layer** again in Fill's panel or its compact
   source menu. That button uses the pin if present, or the active raster
   otherwise. A deleted pin must be cleared or replaced first.
3. For an existing paint layer, use **Use as Line Art** on the ink, then
   select your paint layer. You can also pick a reference by name and ID
   in Flood Fill or Magic Wand. A brush badge marks the reference.
4. Choose **Active Layer**, **Sample Merged** or **Clear Line Art Reference**
   to release the pin. The merged source includes all visible artwork.
   It excludes hidden layers, UI previews and the transparency checkerboard.

Adding a layer is one Undo step. Undo returns to the previous paint target
and keeps the sampling preference, so a second attempt can use the same ink.
The shortcut needs a visible parent hierarchy and a linked or disabled
image graph. It does not change ink locks, switch tools or add the new layer
to a link set or an explicitly bound adjustment.
The pinned source uses raw pixels, even if hidden or locked. Opacity, masks,
blend modes, filters and other layers do not change its boundary. To include
those effects, use **Sample Merged**. Only the active paint layer is edited.
Selection coverage and destination locks apply. Each fill is one Undo step.
Filling directly into the pinned line art is blocked. Renaming or reordering
keeps the reference. Deleting it blocks sampling until you undo the deletion,
clear the pin or choose a replacement. A new or opened document clears the pin.

### Filling behind existing paint

Turn on **Fill Behind** when expanding adjacent colors on one layer. The
bucket puts the new color under the current pixels. Opaque paint stays
unchanged, transparent areas receive the fill and soft edges keep their
foreground color over the new background. The same setting works when
painting under ink on the active layer. A 1 px expansion can cover its
antialiased edge.

The setting changes how color is applied after matching, expansion and
feathering. It does not turn existing colors into additional barriers for a
pinned or merged source. Selection coverage still applies once. Unlock
layer transparency first. Turn off the checkbox or run **Fill Over Existing
Paint** to return to the default. The two commands are bindable as
`painting.fill.behind` and `painting.fill.over`.

Actions from workflows, JSONL or MCP use an explicit `behind` flag. Its
default is false regardless of the desktop switch.

```json
{"action":"layer.fill","args":{"x":12,"y":18,"color":"#f2b798","expand":1,"behind":true}}
```

### Closing small breaks

Start with **Contiguous Fill** and **Close Gaps** at 1 or 2 px. Click away
from the opening. The default scans horizontal, vertical and 45° lines
with two consecutive boundary pixels on each side.

Enable **Follow Line Ends** when the ends are offset, slightly curved or
meet at a corner. The bucket searches for two nearby tips pointing toward
each other. Each must choose the other as its nearest compatible neighbor.
The distance is the number of missing pixels along the longer axis.
Wide, ambiguous ends, isolated dots, branches and irregular openings can
still leak. Lower the distance if a deliberate opening closes, or switch
back to the straight scan for broad, flat edges.

The temporary boundary affects only region discovery. Clicking directly on
it leaves the layer unchanged. Expansion or feathering may cover the opening
afterward. The original ink remains intact on a separate line art layer.

**Fill Expansion** accepts -32 to 32 pixels. Positive values grow the selected region into neighboring pixels; negative values shrink it. **Fill Feather** accepts 0–32 pixels and softens the resulting boundary with a linear alpha ramp on both sides. Expansion/contraction is applied first, then feathering uses the final region, so merged regions have no internal feather seam and fully contracted regions remain empty. Both defaults are zero. Bounds use eight-neighbor pixel steps (square neighborhoods); the outside of the canvas is unselected, so contraction and feathering also affect canvas edges. Expansion may recolor adjacent linework on the current layer. These controls shape the selected region; tolerance and connected-region discovery still use the original layer pixels.

Choose **Gradient** and drag on the canvas. Release commits one edit across the current visible layer. Foreground/background colors define its ends; brush opacity scales both alphas. **Radial Gradient** uses the start as its center and drag length as its radius. Linear gradients project onto the drag direction. Both blend in premultiplied alpha to avoid transparent color fringes; interpolation uses encoded RGB, without a linear-light color-management conversion. A line previews the drag direction. Escape, focus loss, pen cancellation or switching tools cancels the preview. A changed document, active layer or revision during a drag also prevents committing. Undo restores the previous pixels.

**Extend End Colors** retains the default clamping outside the drag endpoints. **Repeat Gradient** repeats once per drag length, including negative linear projections; its exact period boundary restarts at the first color. **Reflect Gradient** alternates direction on each period. For radial gradients these produce repeated or mirrored rings. **Transparent Gradient End** sets the original background endpoint alpha to zero; **Reverse Gradient** then swaps both endpoint colors and alphas. Hold **Shift** while dragging or releasing to snap direction to 45° increments while preserving drag length. A zero-length gesture remains a no-op.

Selecting a normal tool returns to its regular input behavior; temporary hand, picker and zoom modifiers remain available. These GUI modes adapt gestures into public plugin actions and do not change the tool ABI. Attached clients can select their GUI mode using `ui.dispatch` with `id: "painting.mode"` and `value: "brush"`, `"fill"` or `"gradient"`.

## Preserve painted transparency and fill colors

Enable **Lock Layer Transparency** in the Layers panel to recolor existing marks while retaining each pixel's alpha. Brush, connected/global fill, feathered fill and gradients use source-atop color blending while locked. Fully transparent pixels retain their stored values. Layer opacity, visibility and blending controls continue to work. Erasing and clearing reject a locked layer; plugin edits and transforms that change its per-pixel alpha also fail without committing pixels.

The layer menu provides **Fill with Foreground** and **Fill with Background**. **Alt+Backspace** fills the current layer with the foreground color; **Ctrl+Backspace** uses the background color. Both use current brush opacity. In an unlocked layer this fills across the canvas; in a locked layer it recolors only existing coverage. Global shortcuts remain inactive while editing text. The public `layer.fill_color` action requires `color` (`#RRGGBB` or `#RRGGBBAA`) and accepts `opacity` from 0 to 1, defaulting to 1.

```json
{"action":"layer.set","args":{"alpha_locked":true}}
{"action":"layer.fill_color","args":{"color":"#ee7744","opacity":0.7}}
```

Lock state is part of the layer's document metadata, follows its stable ID through reorder/duplicate and supports undo, atomic groups, projects and verified replay. `canvas.state.layers` always reports `alpha_locked`. False values are omitted from recorded layer metadata, preserving older recording hashes. Locked painting requires a tool DLL advertising the optional alpha-lock capability; older DLLs continue to paint unlocked layers and fail explicitly for locked painting.

## Public actions

`layer.fill` and `layer.gradient` are supplied by the native painting plugin. They target the current layer, support expected revisions, workflow nodes, atomic pipelines, tiled undo and outcome replay. To retain a target across structural edits, atomically select its stable `layer_id` before the action. Hidden layers reject pixel edits. Algorithms never execute during verified replay.

```json
{"action":"layer.fill","args":{"x":10,"y":20,"color":"#ff6600","tolerance":8,"sample_merged":true,"close_gap":2,"opacity":0.8,"expand":1,"feather":2}}
{"action":"layer.gradient","args":{"x0":0.5,"y0":0.5,"x1":100.5,"y1":0.5,"start_color":"#ff0000ff","end_color":"#0000ff00","kind":"linear","opacity":1}}
```

The optional boolean `sample_merged` defaults to `false`. Enabling it requires the composite edit callback in the host and a matching native paint plugin. The plugin borrows the composed pixels for the duration of the edit, builds a one-bit region mask and reuses the normal fill edge controls and active-layer staging buffer.

`sample_layer_id` takes the stable ID of a distinct raster from
`canvas.state.layers`. Supplying `sample_merged: true` as well fails validation.
The host borrows the raw source directly, avoiding a composite refresh or
second full image. The same argument works with [color selection](selections.md#color-selection).

```json
{"action":"layer.fill","args":{"x":10,"y":20,"color":"#f2b798","sample_layer_id":2,"expand":1,"close_gap":2}}
```

The desktop commands `painting.reference.active`, `painting.reference.set`
with `layer_id`, and `painting.reference.clear` manage the shared reference.
`painting.fill.options` replaces the desktop bucket options. It takes
`tolerance`, `contiguous`, `sample_merged`, `close_gap`, `expand` and
`feather`. Inspect `canvas.state.ui` under `painting.reference` and
`fill.options`. Pinned references take precedence over a temporary merged
preference. These controls report `ui_unavailable` without a desktop.
Explicit document actions remain independent of the desktop pin.

The optional integer `close_gap` accepts 0–8 pixels and defaults to 0.
Positive values require `contiguous: true`. `follow_ends: true` requires a
positive distance. The desktop retains both preferences during global fill,
omitting inactive arguments. Bind `painting.gaps.follow` and
`painting.gaps.straight` to select the method. Check
`canvas.state.ui["fill.follow_ends"]` for the desktop override.

```json
{"action":"layer.fill","args":{"x":10,"y":20,"color":"#f2b798","sample_layer_id":2,"close_gap":2,"follow_ends":true}}
```

Gap closing classifies the source once. The original boundary and temporary
bridge bitsets use at most 4 MiB at 4096 × 4096 and are released before edge
processing. Straight closing scans four line orientations. Follow Line Ends
recognizes compact arcs in the eight neighbors and checks up to nine
pixels back into a broad pen tip. A 45° cone constrains the facing test.
Pairing keeps at most 19 rows of candidates, using less than 1 MiB at the
maximum width. It never uses an inferred boundary as an anchor. Neither pass
runs during ordinary brush input or a fill with gap closing disabled.

Fill requires integer `x`, `y` inside the canvas and `color`; tolerance defaults to zero and optional `contiguous` defaults to `true`. Optional integer `expand` is -32–32 and integer `feather` is 0–32, both defaulting to 0. Set it to `false` for whole-layer matching. Gradients require finite `x0`, `y0`, `x1`, `y1` between -4096 and 8192, and both colors. Endpoints closer than 0.001 pixels are rejected. `kind` defaults to `linear` and also accepts `radial`. Optional `spread` is `pad` (default), `repeat` or `reflect`; `reverse` defaults to `false` and swaps endpoint colors/alphas. Colors accept `#RRGGBB` or `#RRGGBBAA`; opacity defaults to 1. Pixel centers are at half-integer coordinates.

## Performance and limits

Fill Behind reuses the scanline, global and masked fill paths. It adds
no per-pixel storage or extra image pass. Small native tests compare all
256 alpha values on each path and cover line art with expansion, contraction,
feathering and selection borders.

Contiguous fill uses iterative scanline spans, a one-bit-per-pixel visited map and a span stack. It avoids recursive call depth and per-pixel queue records. Spans contain three 16-bit values; total queued records are bounded by discovered runs. Whole-layer matching visits each pixel once without a visited bitmap or span stack. Gradients write in place without a separate gradient image. Both still use the host's existing full-region staging buffer, atomic checkpoint, touched-tile undo and journal validation; these costs are not eliminated. Maximum canvas dimensions remain 4096 per side, with existing document/history limits.

Nonzero edge controls build a one-bit-per-pixel region mask and reuse one byte per pixel for capped boundary distances. The temporary scanline stack is released before allocating distances. Expansion and feathering use linear scans independent of the chosen radius, with up to two distance passes. No additional full-color image is allocated. The default zero-edge path keeps the existing connected/global fill kernels. Repeating an identical translucent fill correctly accumulates alpha through source-over blending; identical opaque fills can still return early.

Default circular brush rasterization rejects pixels outside the dab circle before computing distance, and avoids distance evaluation inside solid hard dabs. Antialiased boundaries retain the previous distance formula. Analytic nondefault tips use their own bounded rotated regions and row-span culling. Their coverage and pending measurement scope are described in the [tip guide](brush-tips.md). The pressure transition checks use the previous brush and accumulated distance already held by the native contact. They add no allocations or extra input packets. A deterministic 100-pixel line at radius 5 uses 11 stamp callbacks at 100% spacing, versus more than 80 at default spacing. This counts callbacks and does not measure end-to-end input latency.

Regression checks include an independent breadth-first fill oracle, gap limits in four directions, tolerance/connectivity/transparency fixtures, gradient endpoints and alpha fringes, gesture commit/cancel behavior, undo, atomic failure, replay parity and PNG comparisons across JSONL, MCP and GUI. See [brush tips](brush-tips.md) and [stroke opacity](stroke-opacity.md#verification-status-and-measurement-scope) for their separate checks.

Locked typed strokes reuse undo tile snapshots for alpha validation. Fully transparent locked regions are culled before capturing tiles. Unlocked strokes retain their existing pixel path; no region-sized copy or JSON call is added to typed MOVE. Region-based plugin actions use the existing staging buffer and validate alpha before committing.

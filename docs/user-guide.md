# User Guide

## Start drawing

Run `MiCoPi.exe` with the bundled `plugins/` directory beside it. Select Brush, choose a color and drag on the canvas. Eraser uses the same pressure and stabilization pipeline. Hover over tool buttons to see names and configured shortcuts. The cursor shows brush size and shape.

Use File > New Canvas, Open, Save Project or Export PNG. `.mcp` retains layers, image graphs and workflow graphs; PNG exports the composited result with transparency. Undo history is not saved. Image dimensions are limited to 4096 pixels per side, with an additional total document pixel budget.

The current release has one document per session. Opening or creating another document replaces it. The GUI asks before discarding unsaved artwork; automation with explicit file paths follows the documented action contract.

## Language and appearance

English is the default. Open Settings with **Ctrl+,**, search for `ui.language`, and select English, Simplified Chinese, Japanese or Korean. Changes preview immediately. Click Save Settings to retain them; Close or Esc cancels changes made since the last save. Language does not change documents, file paths or protocol identifiers.

All settings share one searchable window. Search by localized name, English setting ID, keywords or shortcut. `@modified` restricts results to values differing from defaults. Appearance includes themes, accent color, font sizes, item/section spacing, panel/window padding, toolbar/tab heights, corner radius and panel widths.

The JSON view edits the complete `settings.json`. Validate before applying or saving; invalid syntax, ranges or shortcut conflicts leave the file intact. Unknown root fields are preserved. JSON comments are not supported.

Search `selection.` to configure Wand/Grow/Similar defaults. Preview and cancel restore current tool controls; Save Settings persists the defaults. Temporary Tool Options choices remain separate from automation defaults. See [Selections](selections.md).

Settings live in `settings.json`; dock layout is saved separately in `workspace.egui.json`. Plugin manifests remain under `plugins/`. The older INI configuration is retained for legacy painting preferences, not as the primary desktop layout format.

## Pen and brush

Windows Ink supplies pressure. Pressure size and opacity can be enabled independently; the pressure curve and minimum radius control light-pressure response. Brush size, opacity, hardness and stabilization are available in the toolbar, brush panel and settings. Stabilization ranges from 0 to 1 and applies to subsequent strokes.

A stroke freezes its starting tool and parameters. Pen-up pressure uses the last contact sample to prevent disappearing stroke ends. The painting DLL processes pressure, stabilization, interpolation and rasterization. Disabling or removing that DLL makes painting unavailable; the host does not silently use another brush engine.

Windows Ink compatibility still depends on the actual tablet and driver. Wintab, tilt-specific brushes and a watercolor engine are not implemented.

For mirrored line art, open **Brush → Brush Symmetry**, choose a mode and
select **Place on Canvas**. Tap or drag to align the axis with your sketch.
With **Both Axes**, place their intersection. Release to resume drawing
immediately, or right-click to cancel. From Off, placement enables vertical
symmetry. See [Brush symmetry](native-brush-symmetry.md) for precise anchors.

## Shortcuts and command palette

Hold **Alt** or press **I** for the [Eyedropper](painting-tools.md#choosing-colors).
Compare the two swatches beside the pointer, then click to pick a color.

With a brush selected, hold **Backtick** to [erase with the same tip](painting-tools.md#erase-with-the-current-brush).
Release it to paint the next stroke. **B** and **E** switch between Brush
and Eraser and [recall their separate settings](painting-tools.md#switch-between-brush-and-eraser).
You can keep a small pencil and a broad eraser ready at the same time.

With Brush or Eraser, **Alt + right drag** or **Ctrl+Alt + pen/left drag**
adjusts size horizontally and hardness vertically. Release to keep the
change or press **Esc** to cancel. Hover over **Size** for your current
bindings. See [Adjust the brush on the canvas](painting-tools.md#adjust-the-brush-on-the-canvas).

Press **Ctrl+Shift+P** to search commands. Arrow keys select, Enter runs and Esc closes. Search supports localized names, English identifiers, keywords and existing pinyin aliases.

Defaults follow familiar Photoshop conventions: B for Brush, E for Eraser, I for Eyedropper, H for Hand, Z for Zoom; Space temporarily pans and Alt temporarily picks color. File operations use Ctrl+N/O/S and standard undo/redo commands. The shortcut editor is authoritative for all current bindings.

Layer consolidation uses **Ctrl+E** for Merge Down, **Ctrl+Shift+E** for Merge Visible and **Ctrl+Alt+Shift+E** for Stamp Visible. Flatten Image is available through Edit, layer menus and command search; it preserves canvas transparency. These operations support undo and verified replay; see [Layer editing](layer-editing.md) for visibility, lock and graph restrictions.

Open Keyboard Shortcuts to edit, record or clear a binding. Multiple alternatives are comma-separated. Modifier-only hold gestures and wheel combinations are supported. Conflicts are checked before application. Apply previews a binding; Save Settings persists it. Command and action IDs remain stable across languages.

## Panels and workspace

The Tools strip includes rectangular/elliptical marquees (**M**, **Shift+M**) and freehand/polygonal lassos (**L**, **Shift+L**). Their independent Tool Options bar selects New/Add/Subtract/Intersect; modifier hints are available on the keyboard icon. Escape cancels a preview, and Enter completes a polygon. Completion publishes one shared selection action, with undo and verified replay. See [Selections](selections.md) for constraints, combination modifiers and automation.

Drag tabs to reorder, split, group or float panels. Drag a group header to move the group. Dock on any side, resize splitters or floating borders, and use tab menus to reopen panels. Floating panels are constrained to the visible work area. Esc cancels an active drag.

Workspace commands reset layout or group Color with Brush and Navigator with Layers. Closing a panel does not delete its underlying document data. Layout is persisted independently of appearance settings; layout reset is not reverted by canceling a settings preview.

## Layers and nodes

Press **Ctrl+F** to search **Layers**, even in a detached window. Type a
name or filter by color, visibility or locks. Typing keeps your painting
target. Press **Enter** to select the first direct raster match or inspect
a matching folder or adjustment. **Esc** clears the text and keeps other
filters. Press **F2** or double-click a name to rename the inspected item.
Use **Enter** to finish a layer or folder name and **Esc** to cancel typing.
Adjustment names stay in the draft until you choose **Apply**.

Choose **Select Matches** to work on just those layers. Search again and use
**Add Matches** to include another set. **Clear Filters** restores the tree
without losing your selection. You can now group selected siblings, bind a
shared adjustment or open [Liquify](liquify-design.md). See
[Layer editing](layer-editing.md) for active layer and mask behavior.

Use **Ctrl+G** to group selected siblings and type the new folder name.
**Ctrl+Shift+G** lifts the
contents of the active layer's parent. To choose another folder, click its
header and use **Group Actions → Ungroup**. Child masks, links and adjustment
bindings survive. A mask on the folder itself blocks ungrouping. Removing
a folder can change how its contents blend with the rest of the artwork.

Drag a layer name to rearrange the stack. A line marks the insertion point.
Drop on the middle of a folder to put the layer inside it. Dragging a
selected layer moves the whole selection in order. **Esc** cancels the drag.
Clear search filters before rearranging layers.

To shade on a separate layer, activate that layer and **Ctrl+click the
thumbnail** of your base colors. Paint inside the resulting outline, then
press **Ctrl+D**. For several sources use **Select Pixels from Selected Layers**
or **Select Group Pixels** in the row menu. The [thumbnail shortcuts](selections.md#select-painted-pixels)
also support adding, subtracting and intersecting soft coverage.

Press **Q** to check the selection under a red tint. Red protects the artwork,
clear areas accept the brush and lighter red allows part of a stroke. Press
**Q** again for the outline or **Ctrl+H** to hide or restore the boundary.
Painting remains restricted when the edges are hidden. The selection indicator
beside the zoom controls switches previews on click. Right-click it for
display controls or **Deselect**.

For one color correction across several layers, choose **New Adjustment**,
check **Bind Selected Layers**, then choose the effect. Use **Review Layers**
to check individual layers, add a group or include linked layers before
creation. The same controls are available when editing an existing
[shared adjustment](shared-adjustments.md). Its binding stays fixed when
you select another layer. If the artwork changes during editing, use
**Keep Draft and Refresh** when offered to review your settings before Apply.

To reshape several layers together, select them and choose **Image > Multi-layer
Liquify…** (**Ctrl+Shift+X** by default). You can also right-click a selected
layer to reshape the selection or right-click an unselected layer to reshape
that layer alone. Use **Liquify Entire Group…** on a folder or **Liquify
Linked Layers…** on a linked layer to capture that set. These commands
preserve your current selection.

Drag on the canvas. Under **Layers → Change Layers…**, check individual
layers, add a group or include layers linked to the checked ones. Choose
**Update Preview** to see the same strokes on the revised set. **Back**
discards only the proposed list. Uncheck hidden or locked layers to continue.
**[** and **]** change the correction radius. **Ctrl+Z** and **Ctrl+Shift+Z** undo and redo one
drag inside the draft. These controls respect your shortcut settings.
**Apply** commits the remaining strokes as a single document edit.

If publication fails, use **Retry Preview** to keep editing or **Retry Apply**
to try the same correction again. If another edit changed the artwork, use
**Refresh Preview Source** to inspect your strokes on the original layers,
then **Apply** when ready. Refresh keeps your local Undo and Redo history.
Reopen Liquify if you changed the document, canvas dimensions or linked masks.

Layers provide visibility, opacity, blend mode and thumbnails. A hidden layer cannot receive a painting stroke. Undo and redo are recorded by touched pixel tiles, rather than full-document snapshots.

Open View > Node Editor. The **Image Compositing** window provides layer, filter, blend and output nodes. Applying a graph is non-destructive. Optional live preview waits for parameter/connection changes to settle; moving a node alone does not force full-image processing. See [Image Graphs](node-editor.md).

The independent **Plugin Workflow** window searches action/state nodes, exposes schema-driven parameters and connects typed values or execution-order ports. Editing does not execute actions. Save Workflow retains the graph; Run All Nodes executes every node in topological order. See [Workflow Nodes](workflow-nodes.md).

## Plugins and automation

Install each plugin directory beside the executable, with its manifest and DLL when required, then restart. Plugin enable/disable preferences take effect on restart and preserve the manifests. The settings page shows diagnostics and loaded contributions.

[JSONL, MCP and GUI attachment](plugins-and-actions.md) use the same Session as the desktop. For file automation, supply explicit paths to document and export actions. Generic UI intent actions can return stored effects without opening windows. Desktop selection gesture/window commands explicitly report headless unavailability; use document actions such as `selection.shape` for headless editing.

See [Clipboard](clipboard.md), [Canvas Editing](canvas-editing.md), [Layer Groups](layer-groups.md) and [Raster Masks](raster-masks-design.md) for selections, transforms and masked editing. Native clipboard interoperability still needs an interactive cross-application check. Current omissions include Wintab, multi-document tabs, off-canvas raster storage and watercolor blending.

## Organize and transform layers

Use **Layer Actions** or right-click a layer to duplicate, move up/down, delete, flip or rotate it. **Ctrl+J** copies the active selection to a new layer, or duplicates the whole layer when no selection is active. **Ctrl+Shift+J** cuts selected pixels to a new layer in one undo step; the clipboard stays unchanged. Explicit older shortcut preferences are retained. Edit **Layer Name** and press Enter or leave the field to commit; Escape cancels. **Offset Layer** accepts signed integer X/Y offsets; positive X moves right and positive Y moves down. Exposed pixels become transparent and pixels outside the canvas are discarded. Undo restores them. See [Layer editing](layer-editing.md) for action schemas, reference rules and limits.

## Canvas size and crop

Use **Edit > Canvas Size…** (**Ctrl+Alt+C**) to reframe all layers around an anchor, or **Edit > Crop Canvas…** to enter an exact pixel rectangle. Added space is transparent. Both support undo, retain layer/node identities and share the public actions described in [Canvas editing](canvas-editing.md).

## Tools and tool options

The **Tools** window holds one icon per tool, including **Flood Fill** and **Gradient**. **Tool Options** beside it shows the active tool and its size, opacity and stabilizer. Each window can be moved, grouped, floated or hidden on its own. To change the icon order or hide icons, open Settings and search for **Tools Icons**. You can also list IDs in `ui.tool_order` and `ui.hidden_tools`, for example `"tool_order": ["brush", "fill", "eraser"]` and `"hidden_tools": ["zoom"]`.

## Fill, gradients and pressure

The Brush panel contains **Flood Fill**, **Gradient** and expandable **Pressure Dynamics** controls. Click to fill a connected area or drag to define a gradient. See [Painting tools](painting-tools.md) for tolerance, alpha, gesture cancellation and the shared automation actions.

Clear **Contiguous Fill** to recolor matching pixels across the current layer. Gradient controls provide extend/repeat/reflect modes, reverse and a transparent endpoint; hold **Shift** during a gradient drag to constrain its angle to 45° steps. These operations retain the same undo, atomic and replay behavior.

**Fill Expansion** grows a region with positive values and contracts it with negative values (up to 32 pixels). **Fill Feather** softens the final boundary. Values default to zero. Expansion can paint onto adjacent colors on the current layer; use undo to restore the previous pixels.

Enable **Lock Layer Transparency** in Layers to recolor painted pixels while retaining their alpha. Use the layer menu or **Alt+Backspace** / **Ctrl+Backspace** for foreground/background fills. These fills respect brush opacity and the layer transparency lock.
See [Plugin Windows](plugin-windows.md) for the independent control bar, floating canvas, window commands and workspace migration.

### Windows image clipboard

Copy, Copy Merged, Cut, Paste and Paste in Place are registered desktop commands in Edit and command search, with configurable Ctrl+C/Shift+C/X/V/Shift+V bindings. Focused text fields keep their ordinary text shortcuts. Headless scripts retain separate Session clipboard commands. Windows codec and failure-path tests pass, but native/cross-application roundtrip verification remains pending because this test host cannot create the isolated window station. See [Clipboard](clipboard.md) for formats, ownership, limits and safe test instructions.

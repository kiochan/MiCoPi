# Programmatic workbench diagnostics

Inspect and control the running desktop through its existing authenticated
Session attachment, CLI or MCP. No mouse, keyboard injection or Computer Use is
needed. Commands share the same registry, validation and presentation queues as
ordinary desktop controls; there is no separate debug mutation path.

## Query and capture

```powershell
dist/micopi-cli.exe call workbench.diagnostics '{}' --attach PROFILE/session.json
python scripts/inspect-workbench.py --cli dist/micopi-cli.exe --attach PROFILE/session.json --output target/test-output/ui-debug --capture
```

Replace `PROFILE/session.json` with the running instance's endpoint. The script
writes a local JSON report with workbench, document and plugin observations. The
optional PNG uses `ui.capture` and polls its exact request ID in
`window.list.capture_requests`. Endpoint credentials are consumed by the existing
CLI and are never copied into the report. The script does not change settings,
move the pointer, select tools or modify artwork.

`workbench.diagnostics` is a read-only registered action, backed by the existing
window-state handler. `workbench.debug` exposes its result as a discoverable state
for nodes and MCP. `window.list` includes the same diagnostic snapshot. Headless
or not-yet-observed desktops report `diagnostics_available: false`; a missing
snapshot is `null`, never fabricated GPU/window information. Existing
`window.command`, `settings.update` and `window.capture` remain the command paths
for layout, validated preferences and floating-window captures. See
[Plugin windows](plugin-windows.md) and [Capture requests](capture-requests.md).

## Drawing timing observations

The response also includes `drawing_performance`, available in both desktop and
headless Sessions. `tool_input` measures typed tool dispatch, including its tile
loans and history work. `replay_flush` measures desktop snapshot submission or a
synchronous flush, depending on the segment. `replay_worker` measures acknowledged
background encoding and append. `replay_wait` measures synchronous waits for a
worker result. Each reports cumulative `count`, `total_us`,
`max_us` and `over_8ms`. The 8 ms counter is a diagnostic threshold, not a frame-rate
guarantee. A failed flush is counted before contact rollback; rollback time is
excluded. Action-based `canvas.stroke` does not use the direct-pointer flush path.

`tool_down` reports the same dispatch timing for contact starts alone.
Compare two snapshots around a burst of short strokes. Under `paint_admission`,
`plan_checks` and `plan_hits` count successful compositor checks and reuse
on masked or adjusted canvases. `adjustment_checks` and `adjustment_hits`
cover the registered adjustment definitions for those checks. A change to a
mask can require a new plan while the same adjustment definitions remain valid.
These counters include checks before the first dab and exclude pointer moves.
Each stroke still checks the live renderer and raw mask plane layout.

`input_ui` measures a desktop UI pass that processed at least one typed tool
sample. It includes the cost of other open panels, immediate viewports and
document texture submission in that pass. A tap that begins and ends in one
pass counts once. An idle pass adds nothing. The sample excludes later frame
presentation and layout checkpointing. Automatic layout checkpoints wait for
250 ms of quiet after the latest input pass, even between very short strokes.

`ink.queue` measures time from the first retained Windows Ink contact packet
entering the window queue to its drain by the owning canvas. The main and
detached canvas share Session counters. Hover, leave and cancellation by
themselves add no samples. These counters describe input delivery before
canvas hit testing, so a packet over a panel can be counted without drawing.

| Field | Observation |
| --- | --- |
| `ink.packets` | Total retained Down, Move and Up packets drained |
| `ink.largest_batch` | Largest number of those packets in a single drain |
| `ink.discarded` | Contact packets cleared by a full 4096-packet window queue. A Cancel separates interrupted input from later samples |
| `ink.missing_history` | Older samples unavailable when a Windows history read failed or exceeded its bounded buffer |

Use the deltas in `ink.queue`, `input_ui`, `tool_input` and `display` to
distinguish queue buildup, busy UI passes and expensive drawing or display
work. The intervals overlap. Adding their times would double-count work.
The driver and operating system can also buffer events before MiCoPi sees
them. The queue clock starts inside MiCoPi.

`drawing_performance.display` covers the desktop's shared document texture.
Read two snapshots around a stroke and compare the differences in counts and
totals. The following fields accumulate independently of Undo and recording.

| Field | Observation |
| --- | --- |
| `refresh` | Combined wall time for non-idle document refreshes, including calls that fail to produce pixels |
| `compose` | Composition still pending at refresh time and collection of dirty regions |
| `convert_submit` | CPU conversion onto the opaque checkerboard and submission to egui, once per batch with at least one upload |
| `full`, `regions` | Number of whole-canvas uploads and total uploaded rectangles, respectively |
| `pixels`, `largest_batch_pixels` | Total and largest single batch of uploaded pixels, counting overlapping rectangles as submitted |
| `render_errors` | Refreshes that observed a failed composition |

The three timing fields have the same four counters as `tool_input`. An idle
navigator reading an updated texture adds no samples. Preview textures and
composition already performed by a tool or recording are outside this scope.
Headless sessions keep these display counters at zero. A large `pixels` delta
with a small `full` delta can indicate oversized partial updates. Compare
`refresh.over_8ms` with both stages to find batches that cross the threshold
only when the costs are combined.

Counters use fixed-size scalar storage and monotonic clocks. JSON is created only
when querying the existing diagnostics/window inventory action, not on pointer
MOVE. They survive document Undo/rollback and reset with the Session. They stay
out of recordings and saved files. They do not measure driver queue delay,
GPU/DWM presentation, physical tablet latency or the complete desktop frame. Compare tool and flush
spikes while reproducing a continuous stroke before attributing stalls to blur.

## Material observations

The cached snapshot includes renderer, active appearance, settings location and
root/detached-window material observations:

`root_frame` and each detached window's `frame` also expose the actual native
caption/edge bits and resize/system-menu/minimize/maximize style flags. The
desktop filters caption/sunken-client-edge styles before application and keeps native
metadata updates visibility-neutral. Windows may synthesize the sizing edge for a resizable window; this is reported
separately from a sunken client border. These are style observations, not a claim
that every desktop activation frame was captured.
`framework_focused` mirrors the root egui input-focus observation used by stroke
ownership, so native activation fixes can be checked without treating an OS
foreground handle as proof that the painting frontend received focus.

| Field | Meaning |
| --- | --- |
| `requested` | App blur preference |
| `native_negotiated` | DWM accepted the requested material with composition available |
| `system_transparency_enabled` | Read-only Windows preference; `null` if unavailable |
| `translucent_surfaces` | Whether the app uses translucent rather than opaque UI fills |
| `reason` | Disabled-in-app, system-disabled, unavailable, unknown, or negotiated status |
| `desktop_backdrop_verified` | Always false: native negotiation is not composed-pixel proof |

Windows **Settings > Personalization > Colors > Transparency effects** must be
enabled for system Acrylic. When the observed setting is off, MiCoPi reports
`system_transparency_disabled`, uses the opaque theme fallback and displays a
message beside Window Blur in Settings. It never changes this global preference.
The native cache re-observes the preference after Windows settings/theme/compositor
notifications; no registry reads or native negotiation occur on pointer MOVE or
ordinary repaint. Desktop JSON snapshots refresh on appearance/material/layout
changes, outside the typed drawing path.

Windows may still substitute a solid material because of accessibility, power or
hardware conditions. See Microsoft's [Acrylic fallback behavior](https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic).

## Capture limits and persistence

Renderer PNGs capture the OpenGL framebuffer, including its alpha. They exclude
the Windows compositor, lower windows and system shadows, so they can verify
labels and alpha but cannot prove visible background Acrylic. A separate reviewed
desktop-composed capture remains necessary for that claim. Do not treat
`native_negotiated: true` or a saved renderer PNG as successful glass acceptance.

Diagnostic snapshots are transient Session observations, separate from recorded
UI state, document metadata, Undo and project/recording persistence. Querying them
does not add a document revision, action outcome or history entry. No ABI,
recording format, screenshot backend or rendering dependency is added.

Local checks and bounded programmatic preview evidence do not replace full CI,
physical-tablet checks or representative GPU/pen-latency measurements.

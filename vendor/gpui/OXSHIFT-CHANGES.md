# Local changes to GPUI 0.2.2

The crates.io Apache-2.0 library is pinned through the workspace patch.
Its sources, resources, build script and license are retained. Example,
standalone test and benchmark targets are omitted from the normalized manifest.

- `scroll_animation.rs`: frame-driven, distance-conserving wheel interpolation.
  Pixel streams retain the platform's native momentum. Input is never replayed.
- `window.rs`: advance accepted scrolling before drawing; cancel on direct
  input, focus loss and drag; bounded work only while a tail exists.
- `elements/div.rs`, `elements/list.rs`: animate accepted content offsets.
  Custom wheel handlers have the first opportunity to consume an event.

Application regression coverage is in `ui::scroll_animation_tests` and the
existing editor, terminal, database and workbench integration test programs.

- `interactive.rs`: explicit native momentum metadata; macOS maps
  `momentumPhase` and Windows maps Direct Manipulation state.
- `platform/windows/touchpad.rs`: native Precision Touchpad viewport and
  inertia, with gesture position retention and direct-input interruption.
  Discrete mouse input and unavailable-native-API fallback retain wheel routing.
  The Windows binding enables DirectManipulation and Pointer API features.

Mixed space/tab indentation in the upstream Metal shader is normalized.

- `native_scroll.rs`: platform-neutral native motion tracking and AppKit event
  mapping, exercised by application UI regressions. Windows release flushes the
  final transform before deciding a short contact had no movement.
- Native gestures retain the accepted viewport through direct and momentum
  phases; a tap or new gesture interrupts the previous ownership.

# Animated scrolling

Reference: IntelliJ Community `pycharm/2026.2.3`,
`MouseWheelSmoothScroll`, `TouchScroll`, `JBScrollPane` and `UISettingsState`.
Wheel targets ease over 200 ms on Windows, 50 ms on macOS and 150 ms on Linux.
Native pixel streams retain their own acceleration and coasting.

## Hardware acceptance

Use both desktop products. On Windows check 100% and 150% display scaling,
with a physical wheel mouse and a Windows Precision Touchpad separately.
On macOS test an ordinary discrete wheel mouse and the native trackpad
separately. Also check a precise mouse (Magic Mouse) if available: it keeps
its native pixel stream. Do not infer hardware parity from injected events.

1. Open a file longer than the editor, a long project/database tree, enough
   tabs to overflow, terminal history, Run output, a long settings page,
   a popup list and a large database result grid. Wheel once in each: the
   position advances over several frames and settles, without extra distance.
2. Repeat a fast wheel burst, reverse it, then use a horizontal wheel or
   Shift+wheel where supported. The direction changes promptly and the
   horizontal surface moves on its own axis. Scroll to each boundary.
3. Drag two fingers slowly: content follows the gesture. Release a quick
   swipe: it coasts and slows. Repeat several times; there is one coast,
   including on macOS where the operating system already supplies momentum.
4. Touch again, press a key, click, drag a scrollbar, switch window focus,
   resize and move to another display during coasting. The previous motion
   ends and does not take over the next interaction.
5. Scroll a nested popup/settings area. Its parent stays still until the
   child is at its boundary. Close a popup during motion: underlying content
   must not inherit the gesture.
6. In a terminal alternate-screen program and with mouse reporting enabled,
   deliberate wheel input reaches the program once, without replay by the
   history animator. Native touchpad samples retain the existing terminal
   reporting semantics. In ordinary history move less than one row: text,
   selection, cursor and scrollbar move continuously with no empty bottom strip.
   Finish a whole-row wheel target: text lands exactly on a row. Select the
   partly visible bottom row, drag the scrollbar, then type to return to live
   output: hit testing stays aligned and no fractional offset remains.
7. On a device without native Direct Manipulation, verify the existing
   compatibility-wheel route still works. This route provides wheel easing,
   not inferred finger-release velocity.

## Boundaries

Terminal history paints fractional rows with one extra snapshot row while
keeping the actual terminal dimensions and protocol unchanged. Hardware
acceptance on Windows and macOS is still required,
including gesture direction settings, contact cancellation and compatibility
wheel suppression by Direct Manipulation. A programmatic pane replacement
without input must also be checked before declaring complete gesture ownership.

The native bridge follows Microsoft's
[Direct Manipulation input model](https://learn.microsoft.com/en-us/windows/win32/directmanipulation/directmanipulation-processing-input-with-directmanipulation).
It accepts only touchpad contacts, preserving the normal mouse route.

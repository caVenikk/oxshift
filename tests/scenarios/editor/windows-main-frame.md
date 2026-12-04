# Windows main frame and menus

Run both desktop products with a disposable project containing `main.py` and
`query.sql`. Select a visibly colored project and a New UI theme. Repeat at
100% and 150% display scaling, restored and maximized, including a monitor
to the left of the primary display. Use the normal packaged entrypoints.

1. The top client row contains the product's rounded original icon, applicable
   menu headings and minimize, maximize/restore and close buttons. The project,
   branch and run toolbar is immediately below. No separate OS caption is drawn.
   The same project gradient continues through both rows to the top edge.
2. Click File, move to Edit, click Edit again: File opens, moving opens Edit,
   the second click dismisses. Click outside a menu: it closes. F10 opens File;
   Alt+F/E/V/N/C/R/U/G/W/H opens its applicable heading. Right/Left navigate
   headings at the root and enter/leave nested submenus. Escape closes one
   submenu level, then the menu, returning focus to the originating editor/tool.
3. Select text, open Edit and choose Copy. The same selection reaches the
   clipboard. Switch keymap and inspect the shortcut labels. Without a project,
   Close Project is disabled; unavailable commands never activate.
4. Resize to a narrow snapped window (340 logical pixels): the compact Menu
   exposes every heading; the three caption buttons remain present, separate
   from the drag region. Restore the width: headings return. Editor and bottom
   tool windows remain above the status bar with the extra caption row included.
5. Drag blank top-row space, double-click it, resize every edge/corner, minimize
   and restore from the taskbar, maximize/restore and close. Close must retain
   the ordinary running-process/save confirmation behavior. Dragging a maximized
   window restores it; snapping by drag and Win+Arrow remains native.
6. On Windows 11 hover maximize/restore: the native Snap layout flyout appears.
   Menu and caption controls do not drag the window. Hover highlights follow the
   pointer and clear when it leaves. Check the maximized client fits the monitor
   work area without hiding controls under the taskbar, including auto-hide.
7. macOS still uses its system menu/traffic lights; Linux keeps its existing
   native frame. Dialog windows retain their original framing on every platform.

Headless GPUI tests cover command routing, disabled rows, keyboard/submenu
navigation, focus restoration, menu-bar mouse switching and narrow geometry.
The packaged read-only Win32 probe covers actual HWND style and hit-test results.
Neither establishes visual parity, physical dragging, Snap flyout behavior or
mixed-monitor scaling; record these separately during Windows acceptance.

## System caption glyphs

Repeat for both products on Windows 11 and Windows 10, using their installed
system fonts. The OS supplies Segoe Fluent Icons when present, with Segoe MDL2
Assets as the Windows 10 fallback; no symbol font is redistributed. The caption
uses Microsoft's ChromeMinimize, ChromeMaximize, ChromeRestore and ChromeClose
codepoints at 10 logical pixels, inside the existing 46 by 40 logical-pixel
buttons. Physical sizing follows the window DPI (46/69 pixel button widths at
100%/150%), while the existing Win32 frame metrics continue to size resize edges.

1. Compare restored and maximized windows at 100% and 150%. The restore glyph
   has the system outline and cutout, rather than two overlapping rectangles.
   All glyphs are centered, with consistent weight; no missing-glyph boxes.
2. In light and dark themes, check active, inactive, hover and held-down states.
   Inactive glyphs dim; close has white ink on a red hover plate and a darker
   pressed plate. Minimize/maximize dim their ink while held down. Press each
   button, drag away and release: the command is cancelled and the highlight
   clears. A subsequent click runs the command exactly once.
3. Repeat checks 5 and 6 above, including the native Windows 11 Snap flyout.
   Keep the app-drawn menu, project gradient and toolbar arrangement unchanged.
   Record screenshots for each state locally and keep them out of commits.

The glyph mapping follows [Microsoft's caption control guidance](https://learn.microsoft.com/windows/apps/design/basics/titlebar-design)
and [system symbol font guidance](https://learn.microsoft.com/windows/apps/design/iconography/segoe-fluent-icons-font).
Font selection and maximize/restore mapping have unit coverage; actual font
rasterization, held-button tracking and mixed-DPI appearance require this live
Windows acceptance. Passing headless tests is not visual acceptance.

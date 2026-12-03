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

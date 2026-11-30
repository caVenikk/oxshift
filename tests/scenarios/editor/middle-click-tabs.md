# Middle-click tab close

Reference: PyCharm 2026.2.3 Community, `EditorTabbedContainer.kt` and
`ToolWindowContentUi.java` at tag `pycharm/2026.2.3`. The close gesture acts on
the tab under the pointer on button release, without selecting it first.
Implementation uses the existing close paths; no reference code is copied.

Use a disposable project with three files and a mouse with a physical middle
button. Run these checks in the packaged Windows application as well as the
platform-input regression suite.

1. Open all three files, focus the third editor and middle-click the first tab.
   Only the first tab closes; typing continues in the third editor.
2. Middle-click the active tab. The same neighboring tab becomes active as with
   the Close action. Repeat while the Project tree has focus: closing a
   background editor tab must leave focus in the tree.
3. Press the middle button on a tab without releasing: it stays open. Release
   outside it, including over another tab: neither tab closes. A release without
   a matching press does nothing. Rotating the wheel scrolls normally.
4. Modify a file and delete it externally, then Synchronize. Middle-click its
   tab: Close Document appears. Cancel keeps the file's tab and edited contents;
   Discard closes it. An ordinary modified file follows normal save-on-close.
5. Open three Terminal sessions. Close a background idle session with the
   middle button: the selected session and focus stay. Close the active one:
   selection follows the ordinary Close action. Run a long command in the
   background session: middle-click requests termination; Cancel keeps the tab
   and selected session, Terminate closes only the requested session.
6. Repeat with Run output tabs, including a running background process and a
   completed tab. Cancel preserves selection and focus; Terminate targets the
   requested process. Closing the last tab hides the tool window as usual.
7. Middle-click fixed tool-window stripe buttons and rotate the wheel over
   editor/terminal output: no tab is closed by either operation.

Automated platform-input coverage lives in the workbench `tab_menu`, `run` and
`keymap::terminal` integration modules. It is distinct from physical Windows
mouse acceptance.

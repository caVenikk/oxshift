- crates/platform/workbench/src/workbench/windows_chrome.rs
  Reference: https://github.com/JetBrains/intellij-community
  @ tag pycharm/2026.2.3 (404a109fe630a2b9013f10b71081f87c9dbb32e2), Apache-2.0.
  Consulted: platform/platform-impl/src/com/intellij/openapi/wm/impl/customFrameDecorations/header/MenuFrameHeader.kt.
  Use: the transparent product-icon/menu header above the main toolbar;
  independently implemented in Rust/GPUI from the public structure and local
  visual observation. No Java/Kotlin code or reference product assets are shipped.
  Existing menu content retains its attribution in `workbench-main-menu.md`.
  Native implementation follows Microsoft Win32 documentation:
  https://learn.microsoft.com/en-us/windows/win32/dwm/customframe and
  https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu.
  The caption uses original Oxshift artwork supplied by each desktop product,
  with the same 23% rounded mask as the executable's Windows icon.

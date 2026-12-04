- Shared animated scrolling behaviour
  Behaviour and the 200 ms Windows wheel duration informed by IntelliJ
  Community at tag pycharm/2026.2.3 (Apache-2.0),
  https://github.com/JetBrains/intellij-community/tree/pycharm/2026.2.3:
  platform/platform-api/src/com/intellij/ui/scroll/MouseWheelSmoothScroll.java,
  platform/platform-api/src/com/intellij/ui/scroll/TouchScroll.java,
  platform/platform-api/src/com/intellij/ui/components/JBScrollPane.java,
  platform/platform-impl/src/com/intellij/ide/ui/UISettingsState.kt.
  Changes: independent Rust implementation using frame-driven cubic easing
  of accepted scroll positions; native pixel momentum is passed through.
  No Java implementation, assets or proprietary runtime code is included.

# Glass Widgets 1.0

Frosted-glass desktop widgets for Windows 10 and 11, in one small .exe (about 1.8 MB, no installer, no runtime to install).

Widgets: clock (digital or analog), month calendar, music now-playing (Spotify, browsers, any app that shows in the Windows media flyout), weather, system stats (CPU, memory, drive C:, battery, uptime) and a sticky note. Each one can be shown or hidden on its own.

This is a separate app. It does not change Glass Island or Glass Taskbar, and it runs fine beside them.

## Starting it

1. Put `GlassWidgets.exe` anywhere you like, for example in `Documents\Apps`.
2. Double-click it. The widgets appear on the right of your main screen and a small icon appears in the tray.
3. The file isn't signed, so Windows SmartScreen may warn the first time. Click **More info**, then **Run anyway**.

## Using it

- **Move a widget:** drag it. It snaps to screen edges and to other widgets. Hold **Alt** while dragging to place it freely.
- **Options:** right-click any widget, or the tray icon. From there you can show or hide each widget, pick light, dark or follow-Windows theme, an accent colour, the glass style (frosted, clear or solid), the size, 12/24-hour time, seconds, analog clock, first day of the week, and more.
- **Notes:** double-click the note (or use its menu) to edit it.
- **Weather:** double-click it (or "Set city…") and type your city. Celsius by default, Fahrenheit in its menu.
- **Music:** play, pause, next, previous, and click the progress bar to jump.
- **Calendar:** arrows or the mouse wheel change the month; "This month" jumps back.
- **Lock positions**, **Arrange neatly**, **Hide widgets** and **Start with Windows** (off until you turn it on) are in the menu.
- **Quit:** tray icon, then Quit.

## Where widgets sit

Widgets live on the desktop layer: normal windows cover them, and they never steal focus. When you press Win+D or click the desktop they stay visible. They sit above your desktop icons, so move any icon that a widget covers.

## Light on your PC

- Nothing runs in the background except a timer that wakes once a minute for the clock (once a second only if you turn on seconds or music is playing), and every 2 seconds for system stats while that widget is shown.
- Timers pause while the PC is locked or a fullscreen app or game is in front.
- The wallpaper is only read for the frosted style; memory is trimmed when idle.

## Privacy

The only part that goes online is the weather, and only after you type a city. It asks Open-Meteo (free, no account, no key) for the forecast. Nothing else leaves your PC.

## Files

- Settings: `%APPDATA%\GlassWidgets\settings.json` (the menu has "Open settings file").
- "Remove from this PC" in the menu turns off start-with-Windows and deletes the settings folder. Then delete the .exe.

## Honest notes

- This was built and checked on a Linux build machine, cross-compiled for Windows. It hasn't yet been run on a real Windows PC, so small bugs are possible.
- The pictures in `screenshots/` are mock-ups drawn by the app's own drawing code with sample data, not screenshots from Windows.

## Building from source

Needs Rust. On Windows: `cargo build --release`. From Linux: `rustup target add x86_64-pc-windows-gnu`, install mingw-w64, then `cargo build --release --target x86_64-pc-windows-gnu --bin glass-widgets`. `cargo run --bin preview -- out` draws the preview pictures on any OS.

## Download

[**GlassWidgets.exe**](downloads/GlassWidgets.exe) (1.7M). Download it on Windows and run it. If SmartScreen warns you, choose More info, then Run anyway.

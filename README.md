# <img src="docs/icon.png" width="40" alt=""> lang-caret

**See your keyboard language right where you type.** A small colored label (`EN`, `RU`, `HE`, `UA`, ...) sits under
the blinking text cursor and moves with it, so you notice the wrong layout before you type half a sentence in it.

![The label under the text cursor in three languages](docs/label.png)

For 64-bit Windows 10 (version 1607 or newer) and Windows 11. One small program written in Rust, nothing else to
install.

**[Download lang-caret.exe](https://github.com/PsyMoss/lang-caret/releases/latest/download/lang-caret.exe)**, run it
and press *Install*. The file is not signed, so Windows may warn you the first time: *More info*, then
*Run anyway*. If *Smart App Control* is on in Windows 11, it blocks programs without a signature altogether.

- **Installed** for you only, no administrator rights: shortcuts on the desktop and in the Start menu, start with
  Windows. Remove it like any other program: Windows *Settings* > *Apps* > *Installed apps* > LangCaret.
- **Portable**: press *Just run it* and it runs from its folder.

An icon appears near the clock (maybe under the `^` arrow); click it for **Settings**, **Pause**, **Start with
Windows** and **Exit**. In the settings you choose what a start looks like: only the icon near the clock, or the
settings window on top of the others. While the program is running, the desktop shortcut opens the settings. For scripts: `lang-caret.exe --install` and
`--uninstall --quiet`.

## Features

- Follows the text cursor; if there is no room below the line, it moves above it.
- Works with every keyboard language switched on in Windows, including right-to-left ones.
- Settings with a live preview: opacity, size, fade-out delay, and a color for each language.
- Hides itself in full-screen videos. Clicks go through it.
- If an app does not report its text cursor, the label appears next to the mouse for 1.5 seconds after you switch
  the language.
- Does not read what you type: it only asks Windows for the cursor position and the current layout.
- In games it stays in the bottom left corner, near the chat (can be switched off): games draw their text cursor
  themselves, so its position is unknown. Meant for World of Warcraft and many Unity, Unreal and Source games.
- Uses the network only when you press **Check for updates**. The new version is downloaded from this page, verified,
  and started in place of the old one.

![Settings window](docs/settings.png)

[All settings, menu items and command line options](docs/SETTINGS.md)

## Problems and ideas

[Write here](https://github.com/PsyMoss/lang-caret/issues/new/choose), in any language, or press **Feedback** in the
settings.

## Build it yourself

You need [Rust](https://rustup.rs) with the MSVC toolchain.

```
git clone https://github.com/PsyMoss/lang-caret
cd lang-caret
cargo build --release
target\release\lang-caret.exe
```

Settings are stored in the registry under `HKCU\Software\LangCaret`. To remove a portable copy, turn off *Start with
Windows*, exit, and delete the file and that key.

## Interface languages

The interface is in English. Translations are included: set the environment variable `LANG_CARET_UI` to `ru`, `uk` or
`he`. To add one, edit [src/i18n.rs](src/i18n.rs).

## Known limits

- Apps report the cursor in different ways. Standard Windows text fields are tested; if the label is missing or
  misplaced somewhere, please open an issue with the app's name. `lang-caret --probe 20 > log.txt` writes down what the
  program detects for 20 seconds (language and cursor position, never the text).
- The language in classic console windows may be reported wrongly by Windows.

## How it works

Three ways to find the cursor are tried in turn: `GetGUIThreadInfo`, the accessibility caret (MSAA), and UI
Automation. The label is a layered, click-through window. The code that needs no Windows calls is in
[src/logic.rs](src/logic.rs) and has tests: `cargo test`.

## License

[MIT](LICENSE)

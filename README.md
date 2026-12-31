# lang-caret

**See your keyboard language right where you type.** A small colored label (`EN`, `RU`, `HE`, `UA`, ...) sits under
the blinking text cursor and moves with it, so you notice the wrong layout before you type half a sentence in it.

![The label under the text cursor in three languages](docs/label.png)

For Windows 10 and 11. One small program written in Rust, no installer.

## Features

- Follows the text cursor; if there is no room below the line, it moves above it.
- Works with every keyboard language switched on in Windows, including right-to-left ones.
- Settings with a live preview: opacity, size, fade-out delay, and a color for each language.
- Hides itself in full-screen games and videos. Clicks go through it.
- If an app does not report its text cursor, the label appears next to the mouse for 1.5 seconds after you switch
  the language.
- Does not read what you type and does not use the network. It only asks Windows for the cursor position and the
  current layout.

![Settings window](docs/settings.png)

## Build and run

You need [Rust](https://rustup.rs) with the MSVC toolchain.

```
git clone https://github.com/PsyMoss/lang-caret
cd lang-caret
cargo build --release
target\release\lang-caret.exe
```

An icon appears near the clock. Click it for **Settings**, **Pause**, **Start with Windows** and **Exit**. Starting
the program a second time opens the settings.

Settings are stored in the registry under `HKCU\Software\LangCaret`. To remove the program, turn off *Start with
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

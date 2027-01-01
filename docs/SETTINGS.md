# Settings

Everything that can be changed in LangCaret 0.4.0. Changes apply at once and are remembered; there is no *Save* button.

To open the settings: click the icon near the clock > **Settings...**, or start the program again while it is running.

## Settings window

| Setting | Values | Default | What it does |
|---|---|---|---|
| **Opacity** | 15-100 %, step 1 | 65 % | How solid the label is. |
| **Size** | 60-250 %, step 1 | 100 % | Size of the label. 100 % is 17 px high, multiplied by the scale of the monitor. |
| **Fade out** | never, or 0.5-60 s, step 0.5 | never | The label disappears when the cursor has not moved for this long. Typing or switching the language brings it back. |
| **Show in games** | on / off | on | In [known games](#games) the label stays in the bottom left corner. Off: no label in games. |
| **Start with Windows** | on / off | on after *Install*, off when portable | Starts the program when you sign in. Same switch as in the icon's menu. |
| **On start** | only the icon near the clock / this window on top | only the icon | What you see when the program starts, by itself or from a shortcut. *On top* puts the window above the others once; it does not stay pinned there. |
| **Colors** | any color, one per language | see below | Click a language to change its color. Every keyboard language switched on in Windows has a button. |

Buttons:

- **Reset all**: opacity, size, fade out, games, *On start* and colors go back to their defaults. *Start with Windows* is
  not changed.
- **Feedback**: opens the issues page in the browser.
- **Check for updates**: asks GitHub for the latest version. If there is one, the button becomes **Update now**: the file
  is downloaded, its SHA-256 is verified, and the new version starts in place of the old one.

While the window is in front, the real label is shown under *This is how the label looks*.

### Default colors

| Language | Color |
|---|---|
| EN | `#1E5AB4` blue |
| RU | `#C82828` red |
| HE | `#148246` green |
| UA | `#B47800` amber |
| others | one of six fixed colors, always the same for a language |

The text on the label is white, or black if the color is light.

### Games

Recognized by the type of their window: World of Warcraft, Unity, Unreal Engine, SDL and Source. In other full-screen
programs, such as video players, the label is hidden.

## Menu of the icon near the clock

| Item | What it does |
|---|---|
| **Settings...** | Opens the settings window. |
| **Pause** | Hides the label until you click it again. Not remembered: after a restart the label is back. |
| **Start with Windows** | Same as in the settings window. |
| **Exit** | Closes the program. |

## Command line

| Command | What it does |
|---|---|
| `lang-caret` | Starts the program; *On start* decides what you see. If it is already running, opens its settings. |
| `lang-caret --settings` | The same, but the settings always open. |
| `lang-caret --install` | Installs for the current user without questions, then opens the settings. |
| `lang-caret --uninstall` | Removes the program and its settings. Add `--quiet` to skip the questions. |
| `lang-caret --update` | Updates to the latest version without questions. |
| `lang-caret --probe 20 > log.txt` | For 20 seconds (10 if omitted) writes down what is detected: language and cursor position, never the text. |

## Language of the interface

English. Set the environment variable `LANG_CARET_UI` to `ru`, `uk` or `he` for a translation, then restart the program.

## Where it is stored

In the registry of the current user. Removing the program deletes all of it.

`HKCU\Software\LangCaret`

| Value | Type | Range | Default |
|---|---|---|---|
| `Opacity` | DWORD | 15-100 | 65 |
| `Size` | DWORD | 60-250 | 100 |
| `FadeHalfSeconds` | DWORD | 0-120, in half-seconds; 0 = never | 0 |
| `ShowInGames` | DWORD | 0 / 1 | 1 |
| `OpenAtStart` | DWORD | 0 = only the icon, 1 = this window on top | 0 |
| `Portable` | string | path of a copy that runs without being installed | none |
| `Colors\<language>` | DWORD | `0x00BBGGRR` | none = built-in color |

A missing value means the default; opacity, size and fade out are limited to their range. The values are read when the
program starts.

*Start with Windows* is the value `LangCaret` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. If it was switched
off in Task Manager or in Windows *Settings* > *Apps* > *Startup*, LangCaret shows it as off, and switching it on here
clears that block.

## How often it works

The cursor is checked every 33 ms while you use the keyboard or the mouse and while the label is fading, and every 150 ms
after one second without input.

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<h1 align="center">neomatrix-dock</h1>

<p align="center">
  <b>A native Dock, Start menu and live widgets for Windows 10 and 11, in one Rust program.</b><br>
  Your apps, your music, your PC's load and your day, in a single capsule that takes its colours from your wallpaper.
</p>

<p align="center">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-2b7a78?labelColor=232326"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10_%7C_11-2b7a78?labelColor=232326">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-native-c0392b?labelColor=232326&logo=rust&logoColor=white">
  <img alt="No Electron, no WebView" src="https://img.shields.io/badge/UI-no_Electron,_no_WebView-2b7a78?labelColor=232326">
  <a href="https://github.com/sponsors/neomatrixcode"><img alt="Sponsor neomatrixcode" src="https://img.shields.io/badge/Sponsor-EA4AAA?logo=githubsponsors&logoColor=white"></a>
</p>

<img alt="Windows desktop with neomatrix-dock: the Start menu with pinned apps in groups, app categories and local search, over a Dock with app icons and live widgets, all in the teal of the wallpaper" src="docs/neomatrix-dock/start-desktop.jpg" width="100%">

> [!NOTE]
> **Built on [RustyFiles](https://github.com/gelenmedya/rustyfiles)** by Özer Güzel and its contributors (MIT). The file manager, the original Dock and
> the rendering are their work; [what this project adds](#what-is-new-here-and-what-comes-from-rustyfiles) is listed below. This is an
> independent project, not affiliated with or endorsed by RustyFiles.

## Why it exists

To make Windows look and work your way you usually stack tools: one for rounded taskbars, one to centre the icons, one for the volume
pop-ups, one for a dock, one for system widgets. Each has its own process, settings and update cycle, and three well-known ones
(**ModernFlyouts, RoundedTB and TaskbarX**) are now archived.

neomatrix-dock brings those jobs together in one native program, with one settings page.

| | |
|---|---|
| **63–71 MB** | of RAM for the Dock, the island, the Start menu and the widgets together |
| **8–16 ms per second** | of processor time with the Dock on screen and music playing: about 1 % of one core |
| **0 threads, 0 timers** | for a widget that is switched off |

<sub>Measured on one PC: Ryzen 5 3600, RTX 4060, Windows 10 22H2, 2560×1440, over 20 to 30-second samples. RAM is the private working set, with the file
manager's window closed and its file name index off (both take more). Your numbers will differ.</sub>

## A Start menu that is yours

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Start menu with the pinned apps in four named groups" src="docs/neomatrix-dock/start-groups.jpg" width="100%"><br><sub><b>Groups you name and arrange.</b> Drag to reorder, drop one app on another to make a folder.</sub></td>
    <td width="50%" valign="top"><img alt="Start menu showing the Graphics and design category" src="docs/neomatrix-dock/start-category.jpg" width="100%"><br><sub><b>Every app, already sorted.</b> Seven automatic categories; drag an app onto another one to correct it.</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Start menu search showing Sublime Text and its actions" src="docs/neomatrix-dock/start-search.jpg" width="100%"><br><sub><b>Search without web results.</b> Apps and settings, with their actions beside them; files too, once you turn on the name index.</sub></td>
    <td width="50%" valign="top"><img alt="Start menu search working out a sum" src="docs/neomatrix-dock/start-calculator.jpg" width="100%"><br><sub><b>Type a sum, get the answer.</b> Enter copies it.</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Windows tools listed in the Start menu" src="docs/neomatrix-dock/start-commands.jpg" width="100%"><br><sub><b>The tools Windows hides,</b> from Services to Environment Variables, or any command in a console.</sub></td>
    <td width="50%" valign="top"><img alt="Windows settings pages listed in the Start menu" src="docs/neomatrix-dock/start-system.jpg" width="100%"><br><sub><b>Straight to the setting</b> you want, without digging through Settings.</sub></td>
  </tr>
</table>

Prefer the classic layout, or Windows' own Start? The left, middle and right click and the Windows key can each open a different one.

## Widgets inside the Dock

<img alt="The Dock: app icons followed by the music, clock and weather, performance, Claude usage and GitHub widgets" src="docs/neomatrix-dock/dock.jpg" width="100%">

They live **between your icons**, where you drag them, as a card or a single line:

- **Music**: what is playing, with its controls
- **Clock and weather**: click it for the calendar
- **Performance**: processor, memory, NVIDIA graphics card, disk and network
- **Claude limits**: what is left of your 5-hour and weekly plan, read from a local file, with no key and no sign-in
- **GitHub**: your contributions and today's count

<img alt="The calendar open over the clock widget of the Dock" src="docs/neomatrix-dock/calendar.jpg" width="100%">

## Colours from your wallpaper, live ones included

The Dock, the island and the Start menu take their colour from the picture behind them, **also with Wallpaper Engine**. Or choose your own.
Light and dark mode are one click away.

<img alt="neomatrix-dock in the light theme" src="docs/neomatrix-dock/light.jpg" width="100%">

## On any edge of the screen

Bottom, top, left or right. Icon size, spacing and order are yours, and it can hide until you need it.

<img alt="The Dock standing vertically at the right edge of the screen, with its widgets as rings" src="docs/neomatrix-dock/vertical.jpg" width="100%">

## The island: clock, tray and controls, in the corner you choose

The other half of Windows' taskbar (clock, tray icons, sound, network, security, notifications) becomes a small island of its own. It can
stand in **any of the four corners**, in its normal order or **mirrored**, so that the bell or the arrow is the part nearest the edge:

<img alt="The same island in the four corners of the screen: mirrored at the top left, with every tray icon at the top right, orange with the icons in two rows at the bottom left, and in the Dock's colour at the bottom right" src="docs/neomatrix-dock/island-corners.jpg" width="100%">

| You decide | Choices |
|---|---|
| **Where** | Top left, top right, bottom left or bottom right |
| **Order** | Normal or mirrored |
| **Tray icons** | A few with the rest behind an arrow, or all of them; compact; in two rows; hide any one |
| **Colour** | The Dock's, a second colour from the wallpaper, one you pick, or glass |
| **Shape** | Corner roundness, opacity, distance from the edge |
| **When it shows** | Always, or hidden until the pointer reaches the edge, with the waits you set |
| **Whether it shows** | Turn it off and Windows' own taskbar comes back |

Dock and island can each have a colour of their own:

<img alt="A violet Dock with an orange island in the bottom left corner" src="docs/neomatrix-dock/island-own-colours.jpg" width="100%">

Click its symbols and it opens into a **control centre**: network, Bluetooth, the music playing, volume with a choice of output, and the
brightness of each monitor that allows it.

<img alt="The control centre open from the island: Ethernet, Bluetooth, the song playing, volume and the brightness of three monitors" src="docs/neomatrix-dock/island-control-centre.jpg" width="70%">

### HyperIsland: alerts that appear and go

A capsule grows out for a moment when something changes: volume, brightness, a new song, a headset, the charger, the keyboard language, Caps
Lock, airplane mode, a long copy or a USB drive that is safe to remove. It also works with Windows' own taskbar.

<img alt="HyperIsland showing the volume at 12 % and Caps Lock turned on" src="docs/neomatrix-dock/hyperisland.jpg" width="60%">

<sub>HyperIsland and the control centre come from RustyFiles. The separate island, its corners, its mirrored order and its own colour are
neomatrix-dock's, as are HyperIsland's alerts without the Dock.</sub>

## Keep Windows' taskbar, if you like it

With the Dock off, the same program can round, split and centre the Windows 10 taskbar, and replace the volume, media and brightness
pop-ups. It waits for Windows to say that something changed instead of checking several times a second.

## How it compares

| | neomatrix-dock | [Seelen UI](https://github.com/eythaann/Seelen-UI) | [Windhawk](https://github.com/ramensoftware/windhawk) | [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) | [YASB](https://github.com/amnweb/yasb) |
|---|---|---|---|---|---|
| **What it is** | Dock, Start menu and widgets | Full desktop environment | Marketplace of mods for Windows | Taskbar transparency | Status bar |
| **Interface** | Native, drawn by the GPU | Web technology (Tauri) | Changes Windows' own | Changes Windows' own | Python and QML |
| **Widgets between the Dock's icons** | Yes, draggable | Toolbar and desktop widgets | Depends on the mod | No | In its bar |
| **Colours from the wallpaper** | Yes, Wallpaper Engine included | Yes | Depends on the mod | No | By theme |
| **File manager included** | Yes, RustyFiles | No | No | No | No |
| **License** | MIT | AGPL-3.0 | GPL-3.0 | GPL-3.0 | See its repository |

<sub>From each project's public documentation, December 2026. They are good projects with other goals: Seelen UI has a tiling window manager
and a theme engine, and Windhawk reaches places this one does not. Is something wrong? [Open an issue](https://github.com/neomatrixcode/neomatrix-dock/issues).</sub>

## What is new here, and what comes from RustyFiles

| Added by neomatrix-dock | From RustyFiles |
|---|---|
| Start menu of groups and blocks, with categories and tools | File manager, archives, previews, copy engine |
| Five widgets inside the Dock | The original Dock, its magnification and its classic Start panel |
| Capsule mode, with a separate island in any corner | HyperIsland, control centre and tray |
| Colours from the wallpaper and custom colours | GPU rendering through its GPUI fork |
| Top and left edges, reversed order, icon size and spacing | Right and bottom edges, themes, 49 languages |
| Windows 10 taskbar shape and pop-ups without the Dock | Settings, installer and crash guard |
| A watchdog that restarts the Dock if it fails | |

The new parts are more than 9,000 lines of Rust with their own tests, inside a suite of over 5,400. The code was written with AI tools,
directed and tried on a real PC by its author.

## Try it

**[Download the latest version](https://github.com/neomatrixcode/neomatrix-dock/releases/latest)** (Windows 10 and 11, 64-bit Intel or AMD). Unzip the folder and open `neomatrix-dock.exe`: there is nothing to
install and no administrator rights are needed. The Dock, the island, the Start menu and three widgets are on from the first start, and the settings stay in
the same folder. To remove it, turn the Dock off in Settings, quit and delete the folder.

It is an early preview and **not signed yet**, so Windows may say "Windows protected your PC". Each release lists the SHA-256 of its file, or you can build it yourself.

<details>
<summary><b>Build from source</b></summary>

You need [Rust](https://rustup.rs) 1.95 or newer and the Visual Studio Build Tools with "Desktop development with C++".

```powershell
git clone https://github.com/neomatrixcode/neomatrix-dock
cd neomatrix-dock
cargo run --release --locked -p rf-app --bin rustyfiles
```

Then turn on **Settings › Dock and shell › Dock** and **Capsule only**. Built this way it shares its settings with an installed RustyFiles: copy
`%APPDATA%\rustyfiles` first.

</details>

The program still calls itself *rustyfiles* inside. With the glass background on Windows 10, the Dock does not show in screenshots; with the solid one, the
download's default, it does.

Daily use so far is on Windows 10 with an NVIDIA card. Reports from Windows 11 and other hardware are very welcome.

## Where it is going

- [ ] Signed installer and automatic updates
- [ ] Its own name, icon and settings folder inside the program
- [ ] Performance widget for AMD and Intel graphics
- [ ] Tests on Windows 11 and more hardware
- [ ] Widgets made by other people

## Support the project

Sponsorship pays for the work on that list: code signing, test hardware and time.

<p align="center">
  <a href="https://github.com/sponsors/neomatrixcode"><img alt="Sponsor neomatrixcode on GitHub" src="https://img.shields.io/badge/Sponsor_neomatrix--dock-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

Companies and investors: write to me through [my links](https://linktr.ee/neomatrix). If the file manager is what you use most, please
[support Özer Güzel](https://github.com/sponsors/gelenmedya) too: without RustyFiles this would not exist.

A star also helps other people find it.

## Credits and license

MIT. RustyFiles is © 2026 Özer Güzel and its [contributors](https://github.com/gelenmedya/rustyfiles/graphs/contributors); the additions are © 2026 Josué Acevedo.
See [LICENSE](LICENSE) and [THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES.md). The ideas for the pop-ups, the taskbar shape and the wallpaper colours come from
[ModernFlyouts](https://github.com/ModernFlyouts-Community/ModernFlyouts), [RoundedTB](https://github.com/RoundedTB/RoundedTB),
[TaskbarX](https://github.com/ChrisAnd1998/TaskbarX) and [pywal](https://github.com/dylanaraps/pywal). The wallpaper, the album cover and the app
icons in the screenshots belong to their owners.

<p align="center">
  <img src="media/icon.png" width="112" alt="PC Aquarium icon">
</p>

<h1 align="center">PC Aquarium</h1>

<p align="center">
  <b>Every program running on your PC is a fish.</b><br>
  Memory is its size, CPU is its speed, and every network connection bubbles to the surface<br>
  carrying the flag of the country it goes to.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/made%20with-Rust-CE422B?logo=rust&logoColor=white" alt="Made with Rust">
  <img src="https://img.shields.io/badge/renderer-wgpu%20(Vulkan%20%2F%20DX12)-1F6FEB" alt="Rendered with wgpu">
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/single%20exe-13%20MB-2EA043" alt="A single 13 MB exe">
  <img src="https://img.shields.io/badge/network-nothing%20leaves%20your%20PC-2EA043" alt="Nothing leaves your PC">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2EA043" alt="MIT license"></a>
</p>

<p align="center">
  <img src="media/hero.webp" width="100%" alt="The aquarium: whales, sharks, tangs and clownfish labelled with program names">
</p>

<p align="center">
  <a href="media/showreel.mp4"><b>▶ Watch the one-minute showreel</b></a>
  &nbsp;·&nbsp; <a href="#download">Download</a>
  &nbsp;·&nbsp; <a href="#features">Features</a>
  &nbsp;·&nbsp; <a href="#built-with-rust">Built with Rust</a>
  &nbsp;·&nbsp; <a href="README.tr.md">Turkish</a>
</p>

PC Aquarium is a live picture of your computer. It runs as a **live wallpaper behind your desktop
icons**, as a window, fullscreen, or as a screensaver. It is one small `.exe` written in Rust: no
installer, no runtime, no account, no telemetry.

> **This is fleet-aquarium, a fork of [PC Aquarium](https://github.com/ahmtsahin/pc-aquarium) by
> Ahmet Sahin.** It adds the other computers you look after (a "fleet") to the tank, makes the
> bubbles show how much a program is sending and receiving, and warns when one suddenly starts
> streaming. Everything else is the original program. See [What the fork adds](#what-the-fork-adds).

## What the fork adds

- **Fleet fish.** Each machine your fleet endpoint reports swims as a lionfish (or, with
  `--fleet-style color|octopus|mixed`, a coloured fish or an octopus). Its size is the machine's
  memory in use, its speed the CPU load; each machine gets its own colour and pattern.
- **Dead fish.** A machine reported offline stays in the tank, belly-up and grey. Hover it to see
  since when.
- **Bubbles mean traffic.** A program releases bubbles in proportion to its bytes per second. When
  its traffic jumps to 8 times its own normal and above 1 MB/s, its bubbles turn red and a notice
  names it: an early cue that something has started streaming data somewhere.
- **The clay pot explains everything.** Hover the pot on the sand for a legend of what every part
  of the tank means, including the mouse actions and keys. Translated into all eight languages.
- **Idle pause.** After `--idle-pause` minutes without keyboard or mouse input (3 by default, 0 to
  turn it off) the aquarium stops drawing until you come back. A steady animation keeps the CPU
  and GPU out of their deepest sleep, which costs several watts on a laptop.

### Run it

Build it (see [Build from source](#build-from-source)); `target\release` then holds
`pc-aquarium.exe` and `nettap.exe`. Double-click `pc-aquarium.exe` to open the aquarium in a
window, or start it from a terminal with options:

```
pc-aquarium.exe --wallpaper                       # live wallpaper behind the desktop icons
pc-aquarium.exe --wallpaper --monitor 2           # on the second screen only (--span: all screens)
pc-aquarium.exe --wallpaper --scale 0.5 --fps 20  # lighter on the graphics card
pc-aquarium.exe --fleet-demo                      # sample fleet, no endpoint needed
pc-aquarium.exe --help                            # every option
```

- **As a wallpaper,** the fish icon in the notification area holds the settings, "Start as
  wallpaper when Windows starts" and Quit. Double-click it to switch to a window.
- **In a window,** keys work: W back to wallpaper, F11 fullscreen, P fleet look, Esc quit.
- **Not sure what something means?** Hover the clay pot on the sand.

### Per-program traffic: the nettap helper

Windows only tells administrators how many bytes each program moves. Rather than run the wallpaper
as administrator, a small helper, `nettap.exe`, reads the kernel's network events (ETW, the same
source Resource Monitor uses) and writes bytes per second per process to
`%ProgramData%\FleetAquarium\nettap.json` every 2 seconds. The aquarium only reads that file.
Without the helper, bubbles fall back to counting connections, as in the original.

Install it once from an elevated PowerShell; it runs as a scheduled task at startup and is copied
to `C:\Program Files\FleetAquarium`, which only administrators can change:

```
powershell -ExecutionPolicy Bypass -File tools\install-nettap.ps1 -Exe target\release\nettap.exe
powershell -ExecutionPolicy Bypass -File tools\install-nettap.ps1 -Uninstall
```

The helper sees only byte counts and process ids, never the contents or the addresses of the
traffic, and writes nothing but that file.

### Fleet endpoint

The aquarium reads `GET http://<addr>/api/live` every 15 seconds (`--fleet ADDR`, default
`127.0.0.1:8765`; `--no-fleet` turns it off).

**Ready-made:** [`tools/fleet-endpoint`](tools/fleet-endpoint) has a small agent to run on each
machine and a collector that serves this endpoint (Python and psutil, token-protected,
read-only). Or answer it with any service of your own. The shape:

```json
{
  "machines": [
    {
      "id": "node-1",            "label": "Node 1",
      "is_self": false,          "status": "online",
      "cpu_pct": 12.5,           "mem_used_gb": 7.9,      "mem_total_gb": 31.6,
      "net_rx_bps": 2400.0,      "net_tx_bps": 600.0,
      "cpu_temp_c": 52.0,        "cpu_w": 9.5,            "gpu_pct": 3.0
    }
  ]
}
```

- `id` is required; everything else is optional. `label` is the name shown in the tank.
- `is_self: true` marks the computer running the aquarium; it is skipped, because its programs are
  already the fish.
- `status` is `online`, `offline` (the fish dies) or `error` (numbers could not be read; the fish
  keeps its last values).
- Rates are bytes per second for the whole machine. Temperature, power and GPU only appear on the
  fish's card.

Colours and patterns are handed out in order of `id`. To pin them, create
`%APPDATA%\FleetAquarium\fleet.json`:

```json
{ "machines": { "node-1": { "color": "#ff3020", "pattern": 1 } } }
```

Patterns run from 1 to 5. To try the looks without an endpoint, start with `--fleet-demo`: five
sample machines, one of them offline and one streaming every three minutes.

## What am I looking at?

- 🐋 **Size is memory.** A browser holding 3 GB is a humpback whale. A 3 MB helper is a sardine.
- 💨 **Speed is CPU.** An idle program drifts. A busy one races around and pants bubbles from its gills.
- 🫧 **Bubbles are network connections.** Each one carries the flag of the country the connection
  goes to. Local network traffic gets a `LAN` bubble.
- 🚪 **Open a program and its fish swims in** from the edge. Close it and the fish swims away.
- 🐳 **Outgrow 2 GB and it becomes a whale.** A program that swells while you watch turns into a
  humpback on the spot, and turns back once it slims down.

<p align="center">
  <img src="media/species.jpg" width="100%" alt="The eleven species and the kinds of programs they stand for">
</p>

<details>
<summary><b>Who is which fish?</b></summary>

<br>

| Programs | Fish |
|---|---|
| Browsers (Chrome, Edge, Firefox, Brave…) and anything using more than 2 GB | Humpback whale |
| Windows Defender and other security software | Shark |
| `svchost` instances and small helper processes | A school of sardines |
| Developer tools (VS Code, Python, Node, terminals, Docker…) | Bonito |
| Chat and mail (Discord, Teams, WhatsApp, Outlook…) | Clownfish, living around the anemone |
| Music, video, games (Spotify, VLC, Steam…) | Blue tang, yellow tang, Moorish idol |
| Office and file tools (Word, Excel, OneDrive, Notepad…) | Sea bream |
| Windows core processes (Explorer, Registry, System…) | Grouper |
| Graphics and GPU software (Blender, Photoshop, the desktop compositor…) | Manta ray |

All processes of one program become a single fish: Chrome's dozens of processes are one whale.
Its memory is the sum of their private working sets, the number Task Manager shows in its Memory
column. The biggest programs, and anything you have just opened, get a fish of their own; the
small fry join the sardine school. The 2 GB rule follows a program while it runs: above 2 GB it
turns into a whale, and below 1.6 GB it turns back into what it was.

</details>

## Features

### Play with it

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="media/feed.webp" width="100%" alt="Clicking drops food and the fish gather to eat"><br>
      <b>Left click: feed them.</b> Food sinks from where you clicked and everyone nearby comes to eat.
      In wallpaper mode, click the desktop.
    </td>
    <td width="50%" valign="top">
      <img src="media/startle.webp" width="100%" alt="A right click makes the school scatter"><br>
      <b>Right click: startle them.</b> Fish near the cursor bolt away and regroup.
      Small fish also keep their distance from the shark on their own.
    </td>
  </tr>
</table>

### Ask any fish who it is

Hover a fish to see the program behind it: memory, CPU, open connections and the countries it
talks to. Hover a flag in the panel to see **which programs are connected to that country**; only
their fish stay labelled in the tank.

<p align="center">
  <img src="media/hover.webp" width="100%" alt="Hovering a whale shows its info card; hovering a flag lists the programs connected to that country">
</p>

<details>
<summary><b>The info card up close</b></summary>

<br>

<p align="center">
  <img src="media/card.jpg" width="100%" alt="Google Chrome as a humpback whale: 2.75 GB of memory, 21 connections to six countries">
</p>

</details>

### It follows your clock

The light follows your PC's clock from dawn to night. Press <kbd>T</kbd> to pick a time yourself.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="media/day-night.webp" width="100%" alt="A full day in twelve seconds">
    </td>
    <td width="50%" valign="top">
      <img src="media/morning.jpg" width="49%" alt="Morning"> <img src="media/day.jpg" width="49%" alt="Noon"><br>
      <img src="media/sunset.jpg" width="49%" alt="Sunset"> <img src="media/night.jpg" width="49%" alt="Night">
    </td>
  </tr>
</table>

### The tank mirrors your system

- **CPU load is the current.** The harder your processor works, the stronger the water moves.
- **Memory pressure clouds the water.** As RAM fills up, the tank gets murkier.
- **A system panel** shows CPU, memory, process and connection counts, and the busiest countries.
- **Little notices** tell you which program just joined the tank and which one swam away.

### Lives on your desktop

- **Live wallpaper** behind your desktop icons. Clicking the desktop feeds the fish, a middle
  click startles them and hovering still works. When your windows cover every screen it drops
  to 2 frames per second, so it costs next to nothing while you work.
- **Window, fullscreen or screensaver.** Copy the file as `pc-aquarium.scr`, right click it and
  choose Install.
- **A tray icon** holds every setting, including "Start as wallpaper when Windows starts".
- **Smooth by design.** The 30 FPS wallpaper is locked to your display's refresh, so slow
  swimmers glide instead of stuttering.

### One aquarium across all your screens

With more than one monitor you choose where it lives: the main screen, another screen, or
**all screens as one wide tank** where fish swim from one monitor to the next. The panel and
notices stay on your main screen.

<p align="center">
  <img src="media/two-screens.webp" width="100%" alt="Two monitors showing one continuous aquarium">
</p>

<p align="center">
  <img src="media/two-screens.jpg" width="100%" alt="The full 3840×1084 frame spanning two screens">
</p>

### It speaks your language

Eight languages: English, Turkish, German, French, Spanish, Italian, Portuguese and Russian.
It starts in your Windows display language when that is one of them, and in English otherwise.
You can switch at any time from the tray menu or with <kbd>G</kbd>, and it remembers your choice.
Numbers, country names and the names of Windows' own programs follow the language too.

<p align="center">
  <img src="media/languages.jpg" width="100%" alt="The system panel in eight languages">
</p>

### And the small things

- Name labels for the big fish, for every fish, or for none.
- **Demo mode** swaps your real program list for sample data, handy for screenshots. Every image
  on this page was made that way.
- Press <kbd>S</kbd> to save a clean screenshot to `Pictures\PC Aquarium`.
- Your choices are remembered between runs.
- If the graphics card cannot keep up it lowers its own render resolution, and it restarts
  itself after a driver reset.

## Download

This fork is published as source only: [build it yourself](#build-from-source) (one `cargo build`).
The original PC Aquarium, without the fleet additions, has a ready-made download on
[its releases page](https://github.com/ahmtsahin/pc-aquarium/releases/latest).

- **Requires** Windows 10 or 11 (64-bit) and a graphics card with Vulkan or DirectX 12.
- **Unzip it first.** It also runs straight from inside the zip, but "start with Windows" would
  then remember a temporary folder.
- The exe is not code-signed, so Windows SmartScreen may ask once. Choose **More info**, then
  **Run anyway**. You can also [build it yourself](#build-from-source).

## Controls

| Key | What it does |
|---|---|
| <kbd>W</kbd> | Wallpaper mode, behind the desktop icons |
| <kbd>F11</kbd> or <kbd>F</kbd> | Fullscreen |
| <kbd>L</kbd> | Name labels: big fish / all / off |
| <kbd>H</kbd> | System panel |
| <kbd>M</kbd> | Screen: main / second / … / all screens |
| <kbd>T</kbd> | Time of day: your clock / morning / noon / sunset / night |
| <kbd>D</kbd> | Demo data |
| <kbd>S</kbd> or <kbd>F12</kbd> | Save a screenshot |
| <kbd>G</kbd> | Next language |
| <kbd>Esc</kbd> | Quit |

**Mouse:** left click feeds, right click startles, hovering shows details. As a wallpaper the
right click opens Windows' own desktop menu, so there the middle click startles.

In wallpaper mode the window gets no keyboard, so everything is in the menu of **the fish icon
in the notification area**: wallpaper mode, fullscreen, screen, panel, labels, time of day, demo
data, screenshot, language, start with Windows, quit.

<details>
<summary><b>Command line options</b></summary>

<br>

| Option | What it does |
|---|---|
| `--wallpaper` | Start as a live wallpaper |
| `--fullscreen` | Start fullscreen |
| `--monitor N` | Screen to use (1 is the main one); the menu choice by default |
| `--span` | Stretch across all screens: one wide aquarium |
| `--demo` | Use sample data instead of your real programs |
| `--labels big\|all\|off`, `--no-panel` | Labels and panel |
| `--hour 0-24` | Fix the time of day |
| `--fps N` | Frame cap (30 by default as wallpaper), snapped to a divisor of the refresh rate |
| `--scale 0.3-1` | Scene render scale; lower it on slow graphics cards |
| `--lang code` | Interface language: `en`, `tr`, `de`, `fr`, `es`, `it`, `pt` or `ru`; your Windows display language by default |
| `--shot file.png` | Render one frame without opening a window (`--size 1920x1080`, `--warm seconds`) |
| `/s` | Run as a screensaver |

</details>

## Privacy

**Nothing leaves your computer.** PC Aquarium makes no network requests at all.

- It reads the names, memory and CPU use of running processes, and the list of open TCP
  connections. That is the same information Task Manager shows.
- The country of a connection is looked up in a table **built into the exe**, so no address is
  ever sent anywhere to be resolved. Behind content delivery networks the table gives the country
  the address is registered in, not where the server really sits.
- It writes only what you ask for: your settings in `%APPDATA%\PC Aquarium\settings.txt`,
  screenshots when you press <kbd>S</kbd>, and one registry value if you turn on "start with Windows".

## Built with Rust

The whole thing is one Rust binary. There is no engine, and the program ships no image, model or
font file: **every fish, every texture, every rock and every flag is generated by code** when it
starts. The only data it carries is the IP-to-country table.

| | |
|---|---|
| **Language** | Rust, about 13,600 lines, plus about 1,000 lines of WGSL shaders |
| **Rendering** | [`wgpu`](https://wgpu.rs) on Vulkan or DirectX 12: caustics, shadow map, 4× MSAA HDR scene, bloom, light shafts, tone mapping |
| **Fish** | Meshes and scale textures built procedurally per species, animated in the vertex shader |
| **Behaviour** | Schooling (boids), territory lanes, steering with turning inertia, feeding, fleeing the shark |
| **System data** | [`sysinfo`](https://crates.io/crates/sysinfo) for processes, the Windows process list for memory as Task Manager counts it, the Windows TCP table for connections, an embedded binary-search table for countries |
| **Windows integration** | [`windows-sys`](https://crates.io/crates/windows-sys): the desktop wallpaper layer, tray icon, multi-monitor layout, DWM-locked frame pacing |
| **Text and UI** | [`fontdue`](https://crates.io/crates/fontdue) glyphs in a small custom immediate-mode painter |
| **Flags** | 74 flags drawn with a few lines of code each; other countries get a two-letter badge |
| **Languages** | One translation table for eight languages; a test fails if any text is missing in any of them |
| **Tests** | 55 unit tests, from fish behaviour to the tray menu |

Deciding who becomes which fish is a `match` (from `src/sim/mod.rs`, comments translated):

```rust
pub fn species_for(cat: Category, key: &str, mem_mb: f32) -> SpeciesId {
    let h = hash_str(key);
    let ordinary = matches!(cat, Category::Dev | Category::Chat | Category::Media | Category::Office | Category::Other);
    if mem_mb >= WHALE_MB && ordinary {
        return SpeciesId::Whale; // anything that hoards 2 GB is a whale
    }
    match cat {
        Category::Browser => SpeciesId::Whale,
        Category::Security => SpeciesId::Shark,
        Category::SystemHost => SpeciesId::Sardine,
        Category::Dev => SpeciesId::Bonito,
        Category::Chat => SpeciesId::Clown,
        Category::Media => [SpeciesId::BlueTang, SpeciesId::YellowTang, SpeciesId::Idol][(h % 3) as usize],
        Category::Office => SpeciesId::Bream,
        Category::Core => SpeciesId::Grouper,
        Category::Graphics => SpeciesId::Manta,
        Category::Other => OTHERS[(h % 7) as usize], // unknown programs get a stable pick
    }
}
```

<details>
<summary><b>Where things live</b></summary>

<br>

```
src/
├── main.rs          window, wallpaper and screensaver modes, frame pacing, command line
├── app.rs           ties data, simulation, renderer and interface together
├── sim/             the aquarium: fish behaviour, schooling, food, bubbles
├── fish/            species, procedural meshes and textures
├── scene/           camera, light for each hour of the day, rocks, plants and sand
├── gfx/             wgpu renderer, WGSL shaders, text and interface painter
├── hud.rs           panel, info cards, labels, notices
├── flags.rs         the flags, drawn in code
├── lang.rs          the eight interface languages and their translation table
└── sys/             processes, connections, countries, settings, tray icon,
                     wallpaper layer, screens, refresh-locked timing
tools/make_media.py  renders the pictures and clips on this page
tools/release.ps1    builds the exe for publishing, without local paths in it
```

Comments in the source are in Turkish. Error messages and command line output are in English
(and Turkish); everything you see in the aquarium itself comes in all eight languages.

</details>

## Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain.

```
cargo build --release
cargo test
```

The exe appears in `target\release\pc-aquarium.exe`.

A plain release build carries the paths of your home and project folders inside the exe (they are
part of the libraries' error messages). To build the file you publish without them:

```
powershell -File tools\release.ps1
```

Every picture and clip on this page is rendered by the program itself, with demo data. To make
them again (needs Python with Pillow and NumPy, and ffmpeg):

```
python tools/make_media.py target/release/pc-aquarium.exe media
```

To refresh the country table, download DB-IP's free "IP to Country Lite" CSV and run:

```
cargo run --release --bin geoprep -- dbip-country-lite-YYYY-MM.csv assets/ipcountry.bin
```

## Performance and limits

Measured on an AMD Radeon 780M (integrated graphics) at 1920×1080:

| | |
|---|---|
| Window or fullscreen | 60 frames per second |
| Live wallpaper | 30 frames per second, about 6% of one CPU core, about 440 MB of memory, most of it graphics memory |
| Wallpaper across two screens (3840×1084) | 30 frames per second |
| Desktop fully covered by windows | 2 frames per second |

- Most of that memory is the fish textures and the frames being drawn; with integrated graphics
  it comes out of ordinary RAM. Task Manager's Memory column shows it right after start, then drops
  to about 15 MB once Windows trims the program's working set; the Shared GPU memory column on the
  Details tab still shows it.
- Windows only. Wallpaper mode was tested on Windows 11; Windows 10 uses an older desktop
  layout that the code also handles but that has not been tested.
- The fish and the scenery are generated by code. They look good from the couch, not under a
  microscope.
- Across several monitors the frame timing follows the main display.

## Credits

PC Aquarium was created by [Ahmet Sahin](https://github.com/ahmtsahin/pc-aquarium). The fleet,
traffic, legend and idle-pause additions in this fork are by Nick Sanford.

Country lookup uses the free IP to Country Lite database by [DB-IP](https://db-ip.com),
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The Rust crates this program is built with are listed in [THIRD-PARTY.md](THIRD-PARTY.md).

## License

PC Aquarium is released under the [MIT License](LICENSE): use it, change it and share it freely,
as long as the license text stays with it. The country table keeps its own license (CC BY 4.0),
and so do the crates it is built with.

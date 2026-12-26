<div align="center">

# Task Desk

**A fast, native task manager for Windows, small enough to forget about, that can take the place of the built-in one.**

[![Build](https://github.com/ahanafabid01/task-desk/actions/workflows/build.yml/badge.svg)](https://github.com/ahanafabid01/task-desk/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/ahanafabid01/task-desk)](https://github.com/ahanafabid01/task-desk/releases/latest)

[**Download the latest version**](https://github.com/ahanafabid01/task-desk/releases/latest) · [Changelog](CHANGELOG.md) · [Report a problem](https://github.com/ahanafabid01/task-desk/issues)

![The Performance page with a graph of the last minute of processor use, and memory, disks, network and graphics cards beside it](docs/images/performance.png)

</div>

## Features

- **Processes:** CPU, memory, reads and writes, GPU and threads for everything that runs, grouped by app. Search, sort, end a task or open its folder.
- **Performance:** the last 60 seconds of CPU, memory, each disk, network and graphics card.
- **Startup apps:** turn apps that start with Windows on or off.
- **Replaces Task Manager:** if you want, Ctrl+Shift+Esc and every other way to Task Manager opens Task Desk. One switch undoes it.
- **Light on your PC:** one 0.5 MB program that uses about 8 MB of memory and 0.1 to 0.2 % CPU, and no CPU while minimised.
- **Fits in:** follows your light or dark mode, accent colour and display scaling, and works with the keyboard and screen readers.
- **Private:** no network access and no telemetry.

![The Processes page showing CPU, memory, reads and writes, GPU and threads](docs/images/processes.png)

## Install

1. Download `TaskDeskSetup.exe` from the [latest release](https://github.com/ahanafabid01/task-desk/releases/latest).
2. Run it and follow the steps. Windows asks for administrator rights, because Task Desk goes into Program Files.

Prefer not to install? Download `TaskDesk.exe` and run it from any folder. It cannot replace Task Manager that way.

> [!NOTE]
> The files are not code-signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
> Each release lists SHA-256 checksums so you can check your download.

**Requires** 64-bit Windows 10 or Windows 11. Tested on Windows 11.

**To remove it,** open Settings > Apps > Installed apps > Task Desk > Uninstall. This also turns Windows Task Manager back on.

<img src="docs/images/setup.png" width="560" alt="The first page of the Task Desk setup wizard">

## Replace Windows Task Manager

Tick **Open Task Desk instead of Windows Task Manager** during setup, or turn on the switch in Task Desk under **Settings**.
Windows Task Manager is closed if it is open. Turn the same switch off to undo it.

This uses a setting that is part of Windows (`Image File Execution Options`). `taskmgr.exe` itself is not changed. Some antivirus
programs warn about this setting because malware uses it too.

<details>
<summary><b>If Task Desk ever fails to open</b></summary>

Run this in a terminal that was started as administrator to get Windows Task Manager back:

```bat
reg delete "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe" /v Debugger /f
```

</details>

## Use

| To | Press |
|---|---|
| Change page | Ctrl+1 to Ctrl+4 |
| Search | Ctrl+F |
| Run a new task | Ctrl+N |
| End the selected task | Del |
| Open or close a group | Right or Left |
| Refresh | F5 |

Install silently with `TaskDeskSetup.exe /VERYSILENT`. Add `/TASKS="replace"` to replace Task Manager as well.

## Safety

- Refuses to end processes Windows cannot run without, and asks before ending other parts of Windows.
- Checks that a process is still the one shown before ending it, because Windows reuses process numbers.
- Only a copy in Program Files can replace Task Manager. Windows gives Task Manager administrator rights without asking, so its
  replacement must be a file that only an administrator can change.

## Not included yet

Network use per process, services, users, app history, and startup entries of Microsoft Store apps. "Read and write" counts everything
a program reads and writes, not only the disk.

## Build from source

You need [Rust](https://rustup.rs) and [Inno Setup 7](https://jrsoftware.org/isinfo.php). No other packages are used.

```bat
git clone https://github.com/ahanafabid01/task-desk.git
cd task-desk
build.cmd
```

This runs the tests and creates `TaskDesk.exe` and `TaskDeskSetup.exe`.

## Project structure

| Path | Contents |
|---|---|
| [`src/main.rs`](src/main.rs) | The window, pages and settings |
| [`src/sample.rs`](src/sample.rs) | Measures processes, CPU, memory, disks, network and graphics cards |
| [`src/list.rs`](src/list.rs), [`src/graphs.rs`](src/graphs.rs), [`src/draw.rs`](src/draw.rs) | The process list, the graphs, and drawing |
| [`src/startup.rs`](src/startup.rs) | Startup apps |
| [`src/replace.rs`](src/replace.rs) | Takes the place of Task Manager, and gives it back |
| [`src/win.rs`](src/win.rs) | The parts of the Windows API in use |
| [`tools/setup.iss`](tools/setup.iss) | The installer |
| [`packaging/`](packaging) | Package definition |

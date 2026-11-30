# OdysseyVI

**OdysseyVI** is a Windows launcher and compatibility layer for running the Xbox Series version of the game on PC, from your own copy of the game.

> **No game files are included.** Nothing from the game, Microsoft or NVIDIA is in this repository or its releases: you supply your own legally obtained copy. OdysseyVI isn't affiliated with or endorsed by any game developer, publisher or hardware maker. See [docs/asset-policy.md](docs/asset-policy.md).

## Download

Get the newest **OdysseyVI-x.y.z.zip** from [Releases](../../releases/latest), extract it, and run **Install.cmd** (no administrator needed; it adds Start menu and desktop shortcuts). Or run `OdysseyVI.exe` straight from the extracted folder.

When it opens: choose your game's `.exe`, let it check your PC, pick a graphics mode (★ is the best for your PC) and press **Play**. After that, OdysseyVI **updates itself**: a new version is offered when the launcher opens, and Help → Version & updates can go back to the one before.

**Needs:** Windows 10 (22H2) or 11, 64-bit; a CPU with AVX2 (Intel 2013 or later, any AMD Ryzen); a DirectX 12 graphics card; 16 GB RAM (24–32 GB recommended). On Windows 10, the launcher installs Microsoft's Direct3D 12 runtime for you.

## What's in it

- **A game launcher**: graphics modes tuned per PC, your ports (switch between OdysseyVI and Market forks you've built, each with its own settings), PortWatch news, Help for common problems, a first-run guide and checks before Play.
- **Texture cache on disk** (D: if you have one): places you've been are sharp at once next time.
- **Market**: other people's VIctory forks from GitHub (and every port submitted on PortWatch VI), to download, build and try; one click back.
- **Benchmark, Activity and Screenshots** pages; optional Discord status; controller navigation in the launcher.
- **Native PC keyboard and mouse** controls, rebindable, with keyboard prompts in game.
- A crash catcher that explains what went wrong and makes a report to send.

## Building it yourself

On Windows with Rust (rustup) and the Visual Studio C++ Build Tools: run `Build-OdysseyVI.cmd`. It builds the engine and launcher, fetches Microsoft's Direct3D 12 runtime, and makes `OdysseyVI-<version>.zip`. Every push to `main` is also built by GitHub Actions ([Actions](../../actions), the zip is under each run's Artifacts); pushing a version tag such as `1.0.5` publishes a release.

What changed in each version: [ODYSSEYVI.md](ODYSSEYVI.md).

## Credits

OdysseyVI builds on the work of others, under their licences ([LICENSE](LICENSE)):
[VIctory](https://github.com/Marvisak/VIctory) (the compatibility layer), the Vertex launcher and engine it grew from ([upstream README](docs/upstream-README.md)), [AnyXboxX](https://github.com/LooperSalty/AnyXboxX) / [Vice-Tay](https://github.com/TaynanGT/Vice-Tay), VIctory-NVIDIA, [VIctory-NVIDIA-LowStutter](https://github.com/tiadiff/VIctory-NVIDIA-LowStutter) (the Windows 10 Direct3D 12 runtime handling) and [victory-tapin](https://github.com/crbns/victory-tapin) (the static-sampler order), and the [PortWatch VI](https://github.com/4lwayz/portwatch-vi) tracker.

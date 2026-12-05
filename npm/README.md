# newbaru (beta)

> **Beta release.** Expect bugs and breaking changes.

npm wrapper for the Newbaru CLI. Downloads the prebuilt `nbaru` binary from
[GitHub Releases](https://github.com/MrGrimJoe/Newbaru/releases)
on install and runs it.

**Windows and Linux** — CI builds both (see `.github/workflows/installers.yml`
in the main repo, which calls `release.yml` for Windows and
`linux-installer.yml` for Linux) and attaches each platform-suffixed binary,
alongside every installer, to the release. Installing on any other platform
fails with a clear error instead of silently installing something broken.

Note: `nbaru build app` (packaging a Newbaru project into a distributable
app via Tauri) is Windows-only regardless of which platform the CLI
itself runs on — see the main repo's
[Platform support](https://github.com/MrGrimJoe/Newbaru#platform-support)
section for what that does and doesn't affect.

## Install

```
npm install -g newbaru
```

## Use

```
nbaru --help
```

## Docs

```
nbaru docs              # list every topic
nbaru docs cli          # a walkthrough of the CLI
nbaru docs example-todo # a complete example project
```

Every guide, reference doc and example ships inside this package, so `docs`
works offline and always matches the installed version (`nbaru docs --path`
prints where they live; `--online` fetches the latest from GitHub instead).
See [docs/README.md](./docs/README.md) for the full index. Everything else
(`create`, `run`, `install`, `publish`, ...) is the real Rust CLI, downloaded
by `install.js` above.

## Source

This is a thin wrapper, not the actual implementation — see
[github.com/MrGrimJoe/Newbaru](https://github.com/MrGrimJoe/Newbaru)
for the CLI source (Rust), the Windows and Linux installers, and the VS
Code extension.

## License

MrMIB License v1.0 — see [LICENSE.md](./LICENSE.md).

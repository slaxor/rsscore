# Installing rsscore

Every release on <https://git.int.m11s.de/slaxor/rsscore/releases> carries:

| System | File | Install with |
| --- | --- | --- |
| Debian, Ubuntu | `rsscore_<version>_amd64.deb` (or `arm64`) | `sudo apt install ./rsscore_<version>_amd64.deb` |
| Fedora, openSUSE | `rsscore-<version>-1.x86_64.rpm` (or `aarch64`) | `sudo dnf install ./rsscore-<version>-1.x86_64.rpm` |
| Arch | `rsscore-<version>-1-x86_64.pkg.tar.zst` (or `aarch64`) | `sudo pacman -U ./rsscore-<version>-1-x86_64.pkg.tar.zst` |
| Windows | `rsscore-<version>-windows-x64-setup.exe` | run it |
| anything else | `rsscore-v<version>-<target>.tar.gz` / `.zip` | unpack, run `rsscore` |

`SHA256SUMS` lists the checksums: `sha256sum --check --ignore-missing SHA256SUMS`.

The Windows installer is not signed, so SmartScreen asks once ("More
info", "Run anyway").

There is no ready-made macOS build. With Rust installed
(<https://rustup.rs>):

```sh
cargo install --locked --git https://git.int.m11s.de/slaxor/rsscore rsscore-gui
```

## Nix

Run it without installing:

```sh
nix run git+https://git.int.m11s.de/slaxor/rsscore
```

Install it into your profile:

```sh
nix profile install git+https://git.int.m11s.de/slaxor/rsscore
```

Or take it into a NixOS or Home Manager flake:

```nix
{
  inputs.rsscore.url = "git+https://git.int.m11s.de/slaxor/rsscore";

  # NixOS
  environment.systemPackages = [ inputs.rsscore.packages.x86_64-linux.default ];
  # Home Manager
  home.packages = [ inputs.rsscore.packages.x86_64-linux.default ];
}
```

## LilyPond

rsscore writes LilyPond on its own; printing and PDF need `lilypond` on
the PATH. The deb and rpm packages recommend it, which `apt` and `dnf`
install along by default; the Arch package lists it as optional
dependency (`sudo pacman -S lilypond`). On macOS and Windows install it
from <https://lilypond.org/download.html>, on Nix add `pkgs.lilypond`.

## In the browser

<https://desk.m11s.de/rsscore> runs the version of the latest
release. Its files stay in the browser (local storage, a few MB) under
`/home`:

- **in:** the upload field above the window, or drop `.ly` files on the page
- **out:** Save also downloads the file

LilyPond does not run in a browser, so Print and Export PDF only say
so: engrave the downloaded `.ly` with `lilypond`. The browser keeps
some keys for itself (Ctrl-W, Ctrl-T, Ctrl-N).

Build it locally with `just web` (in `nix develop`) and serve `target/web`
with any static web server, e.g. `python3 -m http.server --directory
target/web`.

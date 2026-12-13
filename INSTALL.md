# Installing stich

Every release on <https://github.com/slaxor/stich/releases> carries:

| System | File | Install with |
| --- | --- | --- |
| Debian, Ubuntu | `stich_<version>_amd64.deb` (or `arm64`) | `sudo apt install ./stich_<version>_amd64.deb` |
| Fedora, openSUSE | `stich-<version>-1.x86_64.rpm` (or `aarch64`) | `sudo dnf install ./stich-<version>-1.x86_64.rpm` |
| Arch | `stich-<version>-1-x86_64.pkg.tar.zst` (or `aarch64`) | `sudo pacman -U ./stich-<version>-1-x86_64.pkg.tar.zst` |
| macOS 11+ | `stich-<version>-macos.dmg` (Intel and Apple silicon) | open it, drag stich to Applications |
| Windows | `stich-<version>-windows-x64-setup.exe` | run it |
| anything else | `stich-v<version>-<target>.tar.gz` / `.zip` | unpack, run `stich` |

`SHA256SUMS` lists the checksums: `sha256sum --check --ignore-missing SHA256SUMS`.

The macOS app is not notarised. The first time, open it with right-click,
Open, or clear the quarantine flag:

```sh
xattr -dr com.apple.quarantine /Applications/stich.app
```

The Windows installer is not signed either, so SmartScreen asks once
("More info", "Run anyway").

## Nix

Run it without installing:

```sh
nix run github:slaxor/stich
```

Install it into your profile:

```sh
nix profile install github:slaxor/stich
```

Or take it into a NixOS or Home Manager flake:

```nix
{
  inputs.stich.url = "github:slaxor/stich";

  # NixOS
  environment.systemPackages = [ inputs.stich.packages.x86_64-linux.default ];
  # Home Manager
  home.packages = [ inputs.stich.packages.x86_64-linux.default ];
}
```

## LilyPond

stich writes LilyPond on its own; printing and PDF need `lilypond` on
the PATH. The deb and rpm packages recommend it, which `apt` and `dnf`
install along by default; the Arch package lists it as optional
dependency (`sudo pacman -S lilypond`). On macOS and Windows install it
from <https://lilypond.org/download.html>, on Nix add `pkgs.lilypond`.

## In the browser

<https://slaxor.github.io/stich/> runs the version of the latest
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

# nerdr-app på Linux

Appen er laget på macOS og ikke testet på Linux ennå. Denne branchen skal bare få vinduet
opp. Det som ikke virker, står under [Kjente mangler](#kjente-mangler).

## Det som trengs

- Rust fra [rustup](https://rustup.rs). `rust-toolchain.toml` henter riktig versjon selv.
- Zig 0.17.1 fra [ziglang.org](https://ziglang.org/download/), for libghostty i kjernen.
- Pakkene under. Wayland og X11 virker begge, og en Vulkan-driver trengs for å tegne.

Debian og Ubuntu:

```
sudo apt install build-essential pkg-config clang libclang-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libx11-dev libx11-xcb-dev \
  libfontconfig-dev libfreetype-dev libvulkan1 mesa-vulkan-drivers
```

Fedora:

```
sudo dnf install gcc gcc-c++ pkgconf clang clang-devel \
  libxkbcommon-devel libxkbcommon-x11-devel wayland-devel libxcb-devel libX11-devel \
  fontconfig-devel freetype-devel vulkan-loader mesa-vulkan-drivers
```

Arch:

```
sudo pacman -S base-devel clang libxkbcommon libxkbcommon-x11 wayland libxcb libx11 \
  fontconfig freetype2 vulkan-icd-loader
```

På Arch kommer Vulkan-driveren i tillegg: `vulkan-radeon`, `vulkan-intel` eller den fra
NVIDIA.

## Bygg og start

```
git clone https://github.com/nicolayro/nerdr
cd nerdr
git switch linux
core/scripts/fetch-ghostty.sh
scripts/app.sh
```

`scripts/app.sh` bygger kjernen og appen i release og starter appen med et skall i mappa
du står i. Det første bygget tar en stund. Appen bruker en egen kjerne, `gui`, og lukker du
vinduet, avslutter appen, men terminalene lever videre i kjernen.

## Kjente mangler

- **Tastene.** Det som er Cmd på macOS, er Super her, og skrivebordet tar ofte noen av
  dem selv. Hjelpen og README sier Cmd.
- **Tittellinja.** Toppfeltet er laget for macOS med de tre knappene til venstre. På
  Linux kan det komme en vanlig tittellinje over, eller ingen knapper i det hele tatt.
- **Installering og oppdatering.** `installer.sh` og oppdateringen i appen virker bare på
  macOS.

## Si fra

Si fra hva som skjedde, med distribusjon, Wayland eller X11, og det siste i terminalen der
`scripts/app.sh` ble startet. Feiler bygget, ta med den første feilen, ikke den siste.

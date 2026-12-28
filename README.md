# VibeBird

<img src="crates/app/assets/icons/logo.svg" width="72" alt="">

Remote desktop, console and files for your own devices, on top of your own [NetBird](https://netbird.io) network. Written from scratch in Rust, no web view, no Flutter.

The interface is in German for now.

## What it does

- **Screen:** fast remote desktop with several monitors, sound, clipboard, a work and a gaming mode, tuned for a sharp picture and short delay
- **Console:** SSH terminal, without a password between VibeBird devices
- **Files:** two sides, copy in both directions
- **NetBird:** sign in, exit node with one click, all settings of the NetBird client
- **Servers:** a small program for Linux gives you console and files there
- **Updates:** app, service and server program keep themselves and NetBird up to date

## Install

**Windows 10 and 11:** download [VibeBird-Setup.exe](https://github.com/Henny263462/VibeBird/releases/latest/download/VibeBird-Setup.exe) and start it. The setup is not signed with a paid certificate, so Windows may warn you the first time.

**Linux server (x86-64, systemd):** NetBird has to run there already.

```sh
curl -fLO https://github.com/Henny263462/VibeBird/releases/latest/download/vibebird-server
chmod +x vibebird-server
sudo ./vibebird-server install --user NAME --from ADDRESS,ADDRESS
```

`NAME` is the account in which consoles and files open. `--from` lists the NetBird addresses that may come in. They need no password, so only list your own devices.

## Access

A device lets others in only after you switch on "Für deine Geräte erreichbar". From then on every device in your NetBird network that you can see may open its screen, console and files without asking. VibeBird listens only on the NetBird address, never on the local network or the internet.

## Updates

Every release carries `update.txt` with the version and the SHA-256 of each file, signed with Ed25519. The public key is part of the programs. They refuse lists with a wrong signature, changed files and older versions. The private key is not on GitHub.

## Build

Rust is pinned in `rust-toolchain.toml`.

```sh
sh build.sh
sh build-server.sh
```

The second script cross-compiles with [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild). Rules for the code: at most 300 lines per file, no comments.

## Notes

VibeBird is an independent project. It is not made, checked or supported by NetBird GmbH. NetBird is a trademark of its owner. The fonts Inter and JetBrains Mono are under the SIL Open Font License, see `licenses`.

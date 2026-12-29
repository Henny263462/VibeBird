<div align="center">
  <img src="docs/logo.svg" width="72" alt="">
  <h1>VibeBird</h1>
  <p>Screen, console and files of all your devices in one window,<br>over your own <a href="https://netbird.io">NetBird</a> network.</p>
  <p>
    <a href="https://github.com/Henny263462/VibeBird/releases/latest/download/VibeBird-Setup.exe"><b>Download for Windows</b></a> ·
    <a href="https://henny263462.github.io/VibeBird/">Website</a> ·
    <a href="README.de.md">Deutsch</a>
  </p>
</div>

![Device list](docs/bilder/geraete.png)

VibeBird is written from scratch in Rust, without a web view.

| Screen | Console |
| --- | --- |
| ![Screen](docs/bilder/bildschirm.png) | ![Console](docs/bilder/konsole.png) |

<p align="center">
  <img src="docs/bilder/iphone-start.png" width="24%" alt="Devices on the iPhone">
  <img src="docs/bilder/iphone-bildschirm.png" width="24%" alt="Screen on the iPhone">
  <img src="docs/bilder/iphone-konsole.png" width="24%" alt="Console on the iPhone">
  <img src="docs/bilder/iphone-dateien.png" width="24%" alt="Files on the iPhone">
</p>

## What it does

- **Screen:** several monitors, sound, clipboard and full screen. One mode for sharp text, one for games.
- **Admin prompts and lock screen:** see and use them on Windows from afar, even before anyone signs in.
- **Console:** SSH terminal, without a password between devices with VibeBird, with your SSH keys everywhere else.
- **Files:** two sides with clickable paths, copy files and folders in both directions.
- **Send:** files, folders, links and text to another device, from the app, the Explorer or the share menu of the iPhone.
- **Consoles that stay:** close the app or lose the connection, your command keeps running. Open it again later, also from another device.
- **Switch on and off:** lock, sleep, restart or shut down a Windows PC, and wake it again through another device in the same network.
- **NetBird built in:** sign in, pick an exit node, change every setting of the client.
- **Linux servers:** a small program gives you console and files there.
- **iPhone app:** screen with touch gestures, console and files, in Liquid Glass.
- **Seven languages:** English, German, French, Spanish, Italian, Polish and Turkish.
- **Up to date by itself:** app, service and server program update themselves and NetBird.

## Install

**Windows 10 and 11:** download [VibeBird-Setup.exe](https://github.com/Henny263462/VibeBird/releases/latest/download/VibeBird-Setup.exe) and start it. The setup is not signed with a paid certificate, so Windows may warn you the first time.

**Linux server (x86-64, systemd):** NetBird has to run there already.

```sh
curl -fLO https://github.com/Henny263462/VibeBird/releases/latest/download/vibebird-server
chmod +x vibebird-server
sudo ./vibebird-server install --user NAME --from ADDRESS,ADDRESS
```

`NAME` is the account in which consoles and files open. `--from` lists the NetBird addresses that may come in. They need no password, so only list your own devices.

**iPhone (iOS 26):** add this source in [SideStore](https://sidestore.io) or AltStore and install VibeBird from there. The NetBird app has to be connected on the iPhone.

```
https://github.com/Henny263462/VibeBird/releases/latest/download/sidestore.json
```

Then enter the address of one of your devices. VibeBird gets the list of the others from there. The iPhone only opens other devices, nobody can open the iPhone.

## Access

A device lets others in only after you switch on "Für deine Geräte erreichbar". From then on every device in your NetBird network that you can see may open its screen, console and files, send things to it and switch it off, without asking. VibeBird listens only on the NetBird address, never on the local network or the internet.

Admin prompts and the lock screen come from the Windows service, because ordinary programs cannot reach them. Switch this on or off with "Admin-Abfragen und Sperrbildschirm". On devices that are already reachable the setup does it. It runs with system rights but only hands out the screen, no console and no files.

## Sending

Files land in the downloads folder of a PC and in the home folder of a server. Text goes to the clipboard of the PC. Nothing is replaced, a second `photo.jpg` becomes `photo (2).jpg`. In the Explorer the entry is in the right-click menu, on Windows 11 under "Show more options". What you send to the iPhone waits on the PC until you open VibeBird there.

## Switching on from afar

A sleeping PC hears nothing over the internet, only from its own network. So another device with VibeBird has to be running there, for example a small server. It sends the wake-up call (Wake on LAN). The PC needs a network cable and "Wake on LAN" switched on in its BIOS. VibeBird learns the rest as soon as it has seen the PC online once.

## Updates

Every release carries `update.txt` with the version and the SHA-256 of each file, signed with Ed25519. The public key is part of the programs. They refuse lists with a wrong signature, changed files and older versions. The private key is not on GitHub.

## Build

Rust is pinned in `rust-toolchain.toml`.

```sh
sh build.sh
sh build-server.sh
```

The iPhone app is SwiftUI on top of the same Rust code. On a Mac with [XcodeGen](https://github.com/yonaskolb/XcodeGen), `sh iphone/kern.sh` builds the Rust part and `sh iphone/bau.sh` the app.

`build-server.sh` cross-compiles with [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild). Rules for the code: at most 300 lines per file, no comments.

## License

VibeBird is free software under the [GNU AGPL-3.0](LICENSE). Anyone who passes on a changed version or runs it as a service has to publish its source code too.

## Notes

VibeBird is an independent project. It is not made, checked or supported by NetBird GmbH. NetBird is a trademark of its owner. The fonts Inter and JetBrains Mono are under the SIL Open Font License, see `licenses`.

<div align="center">
  <img src="docs/logo.svg" width="72" alt="">
  <h1>VibeBird</h1>
  <p>Bildschirm, Konsole und Dateien aller deiner Geräte in einem Fenster,<br>über dein eigenes <a href="https://netbird.io">NetBird</a>-Netz.</p>
  <p>
    <a href="https://github.com/Henny263462/VibeBird/releases/latest/download/VibeBird-Setup.exe"><b>Für Windows laden</b></a> ·
    <a href="https://henny263462.github.io/VibeBird/">Webseite</a> ·
    <a href="README.md">English</a>
  </p>
</div>

![Geräteliste](docs/bilder/geraete.png)

VibeBird ist von null an in Rust geschrieben, ohne eingebauten Browser.

| Bildschirm | Konsole |
| --- | --- |
| ![Bildschirm](docs/bilder/bildschirm.png) | ![Konsole](docs/bilder/konsole.png) |

<p align="center">
  <img src="docs/bilder/iphone-start.png" width="24%" alt="Geräte auf dem iPhone">
  <img src="docs/bilder/iphone-bildschirm.png" width="24%" alt="Bildschirm auf dem iPhone">
  <img src="docs/bilder/iphone-konsole.png" width="24%" alt="Konsole auf dem iPhone">
  <img src="docs/bilder/iphone-dateien.png" width="24%" alt="Dateien auf dem iPhone">
</p>

## Was es kann

- **Bildschirm:** mehrere Monitore, Ton, Zwischenablage und Vollbild. Ein Modus für scharfe Schrift, einer für Spiele.
- **Admin-Abfragen und Sperrbildschirm:** auf Windows auch aus der Ferne sehen und bedienen, sogar vor der Anmeldung.
- **Konsole:** SSH-Terminal, zwischen Geräten mit VibeBird ohne Passwort, sonst mit deinen SSH-Schlüsseln.
- **Dateien:** zwei Seiten mit anklickbaren Pfaden, Dateien und Ordner in beide Richtungen kopieren.
- **Senden:** Dateien, Ordner, Links und Text an ein anderes Gerät, aus der App, dem Explorer oder dem Teilen-Menü des iPhones.
- **Konsolen, die bleiben:** App zu oder Verbindung weg, dein Befehl läuft weiter. Später öffnest du ihn wieder, auch von einem anderen Gerät.
- **Ein- und ausschalten:** einen Windows-PC sperren, schlafen legen, neu starten oder herunterfahren und über ein anderes Gerät im selben Netz wieder wecken.
- **NetBird eingebaut:** anmelden, Exit Node wählen, alle Einstellungen des Clients ändern.
- **Linux-Server:** ein kleines Programm öffnet dir dort Konsole und Dateien.
- **iPhone-App:** Bildschirm mit Gesten, Konsole und Dateien, in Liquid Glass.
- **Sieben Sprachen:** Deutsch, Englisch, Französisch, Spanisch, Italienisch, Polnisch und Türkisch.
- **Von selbst aktuell:** App, Dienst und Server-Programm aktualisieren sich und NetBird.

## Installieren

**Windows 10 und 11:** [VibeBird-Setup.exe](https://github.com/Henny263462/VibeBird/releases/latest/download/VibeBird-Setup.exe) laden und starten. Das Setup hat kein gekauftes Zertifikat, deshalb kann Windows beim ersten Mal warnen.

**Linux-Server (x86-64, systemd):** NetBird muss dort schon laufen.

```sh
curl -fLO https://github.com/Henny263462/VibeBird/releases/latest/download/vibebird-server
chmod +x vibebird-server
sudo ./vibebird-server install --user NAME --from ADRESSE,ADRESSE
```

Als `NAME` öffnen sich Konsole und Dateien. `--from` nennt die NetBird-Adressen, die hereindürfen. Sie brauchen kein Passwort, trage also nur deine eigenen Geräte ein.

**iPhone (iOS 26):** Diese Quelle in [SideStore](https://sidestore.io) oder AltStore eintragen und VibeBird von dort installieren. Die NetBird-App muss auf dem iPhone verbunden sein.

```
https://github.com/Henny263462/VibeBird/releases/latest/download/sidestore.json
```

Danach trägst du die Adresse eines Geräts ein. Die Liste der anderen holt VibeBird von dort. Das iPhone öffnet nur andere Geräte, selbst lässt es niemanden herein.

## Wer hereindarf

Ein Gerät lässt andere erst herein, wenn du „Für deine Geräte erreichbar“ einschaltest. Dann darf jedes Gerät, das du in deinem NetBird siehst, dort Bildschirm, Konsole und Dateien öffnen, etwas hinschicken und es ausschalten, ohne zu fragen. VibeBird lauscht nur auf der NetBird-Adresse, nie im lokalen Netz oder im Internet.

Admin-Abfragen und den Sperrbildschirm zeigt der Windows-Dienst, weil normale Programme dort nicht hinkommen. Das schaltest du mit „Admin-Abfragen und Sperrbildschirm“ ein oder aus. Bei Geräten, die schon erreichbar sind, macht es das Setup. Er läuft mit Systemrechten, gibt aber nur den Bildschirm heraus, keine Konsole und keine Dateien.

## Senden

Dateien landen auf einem PC im Ordner „Downloads“ und auf einem Server im persönlichen Ordner. Text liegt am PC in der Zwischenablage. Ersetzt wird nichts, ein zweites `Foto.jpg` heißt dann `Foto (2).jpg`. Im Explorer steht der Eintrag im Rechtsklick-Menü, bei Windows 11 unter „Weitere Optionen anzeigen“. Was du ans iPhone schickst, wartet auf dem PC, bis du dort VibeBird öffnest.

## Aus der Ferne einschalten

Ein schlafender PC hört nichts aus dem Internet, nur aus seinem eigenen Netz. Deshalb muss dort ein anderes Gerät mit VibeBird an sein, zum Beispiel ein kleiner Server. Es schickt das Wecksignal (Wake on LAN). Der PC braucht ein Netzwerkkabel und „Wake on LAN“ im BIOS. Den Rest merkt sich VibeBird, sobald es den PC einmal online gesehen hat.

## Updates

Zu jeder Version gehört eine Datei `update.txt` mit der Versionsnummer und der SHA-256-Summe jeder Datei, signiert mit Ed25519. Der öffentliche Schlüssel steckt in den Programmen. Falsch signierte Listen, veränderte Dateien und ältere Versionen lehnen sie ab. Der private Schlüssel liegt nicht auf GitHub.

## Selbst bauen

Die Rust-Version steht in `rust-toolchain.toml`.

```sh
sh build.sh
sh build-server.sh
```

Die iPhone-App ist SwiftUI auf demselben Rust-Code. Auf einem Mac mit [XcodeGen](https://github.com/yonaskolb/XcodeGen) baut `sh iphone/kern.sh` den Rust-Teil und `sh iphone/bau.sh` die App.

`build-server.sh` braucht [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild). Regeln für den Code: höchstens 300 Zeilen pro Datei, keine Kommentare.

## Lizenz

VibeBird ist freie Software unter der [GNU AGPL-3.0](LICENSE). Wer eine veränderte Version weitergibt oder als Dienst anbietet, muss auch deren Quellcode offenlegen.

## Hinweise

VibeBird ist ein unabhängiges Projekt. Es wird nicht von der NetBird GmbH gemacht, geprüft oder unterstützt. NetBird ist eine Marke ihres Inhabers. Die Schriften Inter und JetBrains Mono stehen unter der SIL Open Font License, siehe `licenses`.

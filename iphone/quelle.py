import datetime
import json
import pathlib
import plistlib
import sys
import zipfile

PLACE = "https://github.com/Henny263462/VibeBird"
RAW = "https://raw.githubusercontent.com/Henny263462/VibeBird/main/docs/bilder"
SHOTS = ["iphone-start.png", "iphone-bildschirm.png", "iphone-konsole.png", "iphone-dateien.png"]

package, notes, goal = map(pathlib.Path, sys.argv[1:4])
with zipfile.ZipFile(package) as archive:
    about = plistlib.loads(archive.read("Payload/VibeBird.app/Info.plist"))
version = {
    "version": about["CFBundleShortVersionString"],
    "buildVersion": about["CFBundleVersion"],
    "date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "localizedDescription": notes.read_text(encoding="utf-8").replace("**", "").strip(),
    "downloadURL": f"{PLACE}/releases/download/v{about['CFBundleShortVersionString']}/VibeBird.ipa",
    "size": package.stat().st_size,
    "minOSVersion": about["MinimumOSVersion"],
}
app = {
    "name": "VibeBird",
    "bundleIdentifier": about["CFBundleIdentifier"],
    "developerName": "Henny263462",
    "subtitle": "Bildschirm, Konsole und Dateien deiner Geräte",
    "localizedDescription": "Öffnet Bildschirm, Konsole und Dateien deiner Geräte über dein eigenes NetBird. "
    "Die NetBird-App muss auf dem iPhone installiert und verbunden sein.",
    "iconURL": f"{RAW}/iphone-symbol.png",
    "tintColor": "D9501C",
    "category": "utilities",
    "screenshots": [f"{RAW}/{name}" for name in SHOTS],
    "screenshotURLs": [f"{RAW}/{name}" for name in SHOTS],
    "versions": [version],
    "version": version["version"],
    "versionDate": version["date"],
    "versionDescription": version["localizedDescription"],
    "downloadURL": version["downloadURL"],
    "size": version["size"],
    "appPermissions": {
        "entitlements": ["com.apple.security.application-groups"],
        "privacy": {key: text for key, text in about.items() if key.endswith("UsageDescription")},
    },
}
source = {
    "name": "VibeBird",
    "identifier": "dev.henny.vibebird.quelle",
    "sourceURL": f"{PLACE}/releases/latest/download/sidestore.json",
    "website": "https://henny263462.github.io/VibeBird/",
    "tintColor": "D9501C",
    "apps": [app],
    "news": [],
}
goal.write_text(json.dumps(source, ensure_ascii=False, indent=2), encoding="utf-8")

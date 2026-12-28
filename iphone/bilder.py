import json
import pathlib
import re
import shutil
import sys

source, goal = map(pathlib.Path, sys.argv[1:3])
goal.mkdir(parents=True, exist_ok=True)
for test in json.loads((source / "manifest.json").read_text()):
    for picture in test["attachments"]:
        name = re.sub(r"_\d+_[0-9A-F-]{36}", "", picture["suggestedHumanReadableName"])
        if name.endswith(".png") and re.match(r"\d\d-|fehlt", name):
            shutil.copy(source / picture["exportedFileName"], goal / name)

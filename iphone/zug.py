import re
import sys

lines = open(sys.argv[1], encoding="utf-8").read()
move = r"Move \{[^\n]*\n"
press = r"Button \{ which: 0, down: true \}\n"
lift = r"Button \{ which: 0, down: false \}\n"
found = re.findall(press + lift + f"(?:{move}){{1,3}}" + press + f"(?:{move}){{3,}}" + lift, lines)
print(f"Antippen und ziehen: {len(found)}")
sys.exit(not found)

import sys

lines = open(sys.argv[1], encoding="utf-8").read().splitlines()
wanted = ["Datei Notizen.txt", "Text https://netbird.io/docs", "Abgeholt brief-0", "Abgeholt brief-1", "Taste Lock", "Taste Restart"]
missing = [line for line in wanted if line not in lines]
print("Gerät:", "alles angekommen" if not missing else f"fehlt {missing}")
sys.exit(bool(missing))

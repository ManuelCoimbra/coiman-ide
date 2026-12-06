"""Writes zed-extensions.json beside this file: Zed's list of extensions, for the website's Extensions panel.

Run when the website is put online (.github/workflows/site.yml and a release's linux.yml), on GitHub's
machines, so a visitor's browser asks nothing of Zed: it reads this file from the site itself.
Keeps only what the panel shows. If the list can't be had, the file is left out and the panel says so;
this never fails the deploy.
"""

import datetime
import json
import pathlib
import re
import sys
import urllib.request

URL = "https://api.zed.dev/extensions?max_schema_version=1"
# Zed answers with its 1,000 most downloaded at most, so each kind is asked for as well, and the lists joined.
KINDS = ("themes", "icon-themes", "languages", "grammars", "language-servers", "context-servers", "agent-servers",
         "slash-commands", "indexed-docs-providers", "snippets", "debug-adapters")
OUT = pathlib.Path(__file__).resolve().parent / "zed-extensions.json"
KEEP = ("id", "name", "description", "version", "authors", "repository", "download_count")


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "coiman-ide-website"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        data = json.load(answer)
    return list(data["data"] if isinstance(data, dict) else data)


def main():
    try:
        items = fetch(URL)
        for kind in KINDS:
            try:
                items += fetch(f"{URL}&provides={kind}")
            except Exception as error:  # noqa: BLE001 - the first list is enough to go on
                print(f"Zed's {kind} not fetched ({error})", file=sys.stderr)
        extensions, seen = [], set()
        for item in items:
            if not isinstance(item, dict) or not item.get("id") or item["id"] in seen:
                continue
            seen.add(item["id"])
            entry = {key: item.get(key) for key in KEEP}
            entry["authors"] = [re.sub(r"\s*<[^>]*>", "", str(a)).strip() for a in entry["authors"] or []]  # names, not e-mail addresses
            entry["download_count"] = int(entry["download_count"] or 0)
            repo = str(entry["repository"] or "")
            entry["repository"] = repo if repo.startswith("https://") else ""
            extensions.append(entry)
        if not extensions:
            raise ValueError("the list is empty")
    except Exception as error:  # noqa: BLE001 - any failure leaves the panel saying the list isn't there
        OUT.unlink(missing_ok=True)
        print(f"Zed's extensions not fetched ({error}): the panel will say the list isn't there", file=sys.stderr)
        return
    extensions.sort(key=lambda e: -e["download_count"])
    snapshot = {"fetched": datetime.date.today().isoformat(), "extensions": extensions}
    OUT.write_text(json.dumps(snapshot, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"{len(extensions)} of Zed's extensions in {OUT.name}")


if __name__ == "__main__":
    main()

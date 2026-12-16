"""Polite client for gbf.wiki's Cargo tables.

Every response is cached on disk, requests are spaced out, and results are
paged in blocks of 500 rows (the API's limit).
"""

from __future__ import annotations

import hashlib
import json
import time
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://gbf.wiki/api.php"
USER_AGENT = "siero-pipeline/0.1 (fan-made team builder; data pack builder)"
PAGE_SIZE = 500
DELAY_SECONDS = 1.0


class Wiki:
    def __init__(self, cache_dir: Path, use_cache: bool = True, *, offline: bool = False):
        self.cache_dir = cache_dir
        self.use_cache = use_cache
        self.offline = offline
        self._last_request = 0.0
        cache_dir.mkdir(parents=True, exist_ok=True)

    def _get(self, params: dict[str, str]) -> dict:
        query = urllib.parse.urlencode(sorted(params.items()))
        key = hashlib.sha256(query.encode()).hexdigest()[:24]
        cached = self.cache_dir / f"{key}.json"
        if self.use_cache and cached.exists():
            return json.loads(cached.read_text(encoding="utf-8"))
        if self.offline:
            raise FileNotFoundError(f"Missing wiki snapshot: {cached.name}")

        wait = DELAY_SECONDS - (time.monotonic() - self._last_request)
        if wait > 0:
            time.sleep(wait)

        req = urllib.request.Request(f"{API}?{query}", headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=60) as resp:
            data = json.load(resp)
        self._last_request = time.monotonic()

        if "error" in data:
            raise RuntimeError(f"wiki API error: {data['error']}")
        cached.write_text(json.dumps(data), encoding="utf-8")
        return data

    def cargo(self, table: str, fields: list[str], where: str | None = None, order_by: str = "id") -> list[dict]:
        """All rows of `table`, with keys as the field names asked for."""
        rows: list[dict] = []
        offset = 0
        while True:
            params = {
                "action": "cargoquery",
                "format": "json",
                "tables": table,
                "fields": ",".join(fields),
                "limit": str(PAGE_SIZE),
                "offset": str(offset),
                "order_by": order_by,
            }
            if where:
                params["where"] = where
            page = self._get(params).get("cargoquery", [])
            # Cargo returns "s1 name" for the field s1_name.
            rows.extend({k.replace(" ", "_"): v for k, v in r["title"].items()} for r in page)
            if len(page) < PAGE_SIZE:
                return rows
            offset += PAGE_SIZE

    def query(self, **params: str) -> dict:
        """A raw `action=query` call (cached like everything else)."""
        return self._get({"action": "query", "format": "json", **params})

    def page_titles(self, namespace: int, prefix: str) -> list[str]:
        """Titles of every page in `namespace` whose title starts with `prefix`."""
        titles: list[str] = []
        cont: dict[str, str] = {}
        while True:
            data = self.query(list="allpages", apnamespace=str(namespace), apprefix=prefix, aplimit="500", **cont)
            titles += [p["title"] for p in data["query"]["allpages"]]
            if "continue" not in data:
                return titles
            cont = {"apcontinue": data["continue"]["apcontinue"]}

    def wikitext(self, titles: list[str]) -> dict[str, str]:
        """Source of many pages at once, 50 per request. Redirects are followed;
        results are keyed by the title asked for."""
        out: dict[str, str] = {}
        for i in range(0, len(titles), 50):
            batch = titles[i:i + 50]
            data = self.query(prop="revisions", rvprop="content", rvslots="main", redirects="1", titles="|".join(batch))
            q = data.get("query", {})
            alias = {}
            for r in q.get("normalized", []) + q.get("redirects", []):
                alias[r["to"]] = alias.get(r["from"], r["from"])
            for page in q.get("pages", {}).values():
                if "revisions" not in page:
                    continue
                text = page["revisions"][0]["slots"]["main"]["*"]
                title = page["title"]
                out[title] = text
                src = title
                while src in alias:
                    src = alias[src]
                    out[src] = text
        return out


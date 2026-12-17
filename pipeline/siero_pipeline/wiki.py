"""Polite client for gbf.wiki's Cargo tables.

Every response is cached on disk, requests are spaced out, and results are
paged in blocks of 500 rows (the API's limit).
"""

from __future__ import annotations

import hashlib
import datetime as dt
import json
import time
import urllib.parse
import urllib.request
import urllib.error
from pathlib import Path

API = "https://gbf.wiki/api.php"
USER_AGENT = "siero-pipeline/0.1 (fan-made team builder; data pack builder)"
PAGE_SIZE = 500
DELAY_SECONDS = 5.0


class Wiki:
    def __init__(self, cache_dir: Path, use_cache: bool = True, *, offline: bool = True):
        self.cache_dir = cache_dir
        self.use_cache = use_cache
        self.offline = offline
        self._last_request = 0.0
        self.manifest: dict[str, dict] = {}
        self.catalogs: dict[str, list[dict]] = {}
        self.encounter_inventory: list[dict] = []
        cache_dir.mkdir(parents=True, exist_ok=True)

    def _get(self, params: dict[str, str]) -> dict:
        query = urllib.parse.urlencode(sorted(params.items()))
        key = hashlib.sha256(query.encode()).hexdigest()[:24]
        cached = self.cache_dir / f"{key}.json"
        metadata = cached.with_suffix(".meta.json")
        if self.use_cache and cached.exists():
            data = json.loads(cached.read_text(encoding="utf-8"))
            self._record(key, params, cached, data, metadata)
            return data
        if self.offline:
            raise FileNotFoundError(f"Missing wiki snapshot: {cached.name}")

        req = urllib.request.Request(f"{API}?{query}", headers={"User-Agent": USER_AGENT})
        for attempt in range(3):
            wait = DELAY_SECONDS - (time.monotonic() - self._last_request)
            if wait > 0:
                time.sleep(wait)
            try:
                with urllib.request.urlopen(req, timeout=60) as resp:
                    data = json.load(resp)
                break
            except urllib.error.HTTPError as error:
                if error.code not in {429, 503} or attempt == 2:
                    raise
                retry_after = error.headers.get("Retry-After", "")
                if retry_after and not retry_after.isdigit():
                    raise  # Leave date-based or unfamiliar server instructions for review.
                time.sleep(max(DELAY_SECONDS, int(retry_after or 0)))
            finally:
                self._last_request = time.monotonic()

        if "error" in data:
            raise RuntimeError(f"wiki API error: {data['error']}")
        temporary = cached.with_suffix(".tmp")
        temporary.write_text(json.dumps(data), encoding="utf-8")
        temporary.replace(cached)
        metadata.write_text(json.dumps({"retrieved_at": dt.datetime.now(dt.timezone.utc).isoformat(),
                                        "sha256": hashlib.sha256(cached.read_bytes()).hexdigest()}), encoding="utf-8")
        self._record(key, params, cached, data, metadata)
        return data

    def _record(self, key: str, params: dict | None, cached: Path, data: dict, metadata: Path) -> None:
        digest = hashlib.sha256(cached.read_bytes()).hexdigest()
        acquisition = json.loads(metadata.read_text(encoding="utf-8")) if metadata.exists() else {}
        if acquisition.get("sha256") != digest:
            acquisition = {}
        pages = data.get("query", {}).get("pages", {})
        self.manifest[key] = {
            "url": API, "parameters": params, "cache_file": cached.name, "sha256": digest,
            "retrieved_at": acquisition.get("retrieved_at"),
            "pages": [{"title": p.get("title"), "page_id": p.get("pageid"),
                       "revision_id": (p.get("revisions") or [{}])[0].get("revid"),
                       "revision_timestamp": (p.get("revisions") or [{}])[0].get("timestamp"),
                       "missing": "missing" in p} for p in pages.values()],
        }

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
            page = self._get(params)["cargoquery"]
            # Cargo returns "s1 name" for the field s1_name.
            rows.extend({k.replace(" ", "_"): v for k, v in r["title"].items()} for r in page)
            if len(page) < PAGE_SIZE:
                # The full entity query supplies the inventory used for reconciliation.
                if where is None and "id" in fields and "name" in fields:
                    self.catalogs[table] = rows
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

    def cached_wikitext(self, titles: list[str]) -> tuple[dict[str, str], list[str]]:
        """Recover pages from earlier batches, rejecting divergent snapshots."""
        wanted = set(titles)
        candidates: dict[str, dict[str, tuple[Path, dict]]] = {}
        for file in sorted(self.cache_dir.glob("*.json")):
            if file.name.endswith(".meta.json"):
                continue
            data = json.loads(file.read_text(encoding="utf-8"))
            for page in data.get("query", {}).get("pages", {}).values():
                title = page.get("title")
                if title in wanted and page.get("revisions"):
                    body = page["revisions"][0]["slots"]["main"]["*"]
                    candidates.setdefault(title, {}).setdefault(body, (file, data))
        recovered, ambiguous = {}, []
        for title, versions in sorted(candidates.items()):
            if len(versions) != 1:
                ambiguous.append(title)
                continue
            body, (file, data) = next(iter(versions.items()))
            key = file.stem
            if key not in self.manifest:
                self._record(key, None, file, data, file.with_suffix(".meta.json"))
            self.manifest[key].setdefault("recovered_pages", []).append(title)
            recovered[title] = body
        return recovered, ambiguous

    def wikitext(self, titles: list[str]) -> dict[str, str]:
        """Source of many pages at once, 50 per request. Redirects are followed;
        results are keyed by the title asked for."""
        out: dict[str, str] = {}
        for i in range(0, len(titles), 50):
            batch = titles[i:i + 50]
            # Existing offline snapshots lack revision metadata. Keep their query keys
            # usable; future online snapshots request revision identity explicitly.
            flags = "content" if self.offline else "ids|timestamp|content"
            params = {"prop": "revisions", "rvprop": flags, "rvslots": "main", "redirects": "1", "titles": "|".join(batch)}
            if self.use_cache:
                revised = {"action": "query", "format": "json", **params, "rvprop": "ids|timestamp|content"}
                key = hashlib.sha256(urllib.parse.urlencode(sorted(revised.items())).encode()).hexdigest()[:24]
                if (self.cache_dir / f"{key}.json").exists():
                    params["rvprop"] = "ids|timestamp|content"
                elif not self.offline:
                    legacy = {**revised, "rvprop": "content"}
                    key = hashlib.sha256(urllib.parse.urlencode(sorted(legacy.items())).encode()).hexdigest()[:24]
                    if (self.cache_dir / f"{key}.json").exists():
                        params["rvprop"] = "content"
            data = self.query(**params)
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


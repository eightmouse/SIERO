"""Small parsing helpers shared by the pack builders."""

from __future__ import annotations

import re


def insert_record(db, table: str, values: tuple, *, replace: bool = False) -> None:
    """Keep the existing conflict policy, but preserve divergent candidates for review."""
    columns = db.execute(f"PRAGMA table_info({table})").fetchall()
    keys = [(index, col[1]) for index, col in enumerate(columns) if col[5]]
    if not keys:
        raise ValueError(f"No primary key for {table}")
    where = " AND ".join(f"{name} = ?" for _, name in keys)
    previous = db.execute(f"SELECT * FROM {table} WHERE {where}",
                          tuple(values[index] for index, _ in keys)).fetchone()
    if previous is not None:
        if tuple(previous) == values:
            return
        diagnostics = getattr(db, "conflicts", None)
        if diagnostics is not None:
            diagnostics.append({"table": table, "key": {name: values[index] for index, name in keys},
                                "previous": list(previous), "candidate": list(values),
                                "resolution": "last" if replace else "first"})
        if not replace:
            return
    placeholders = ",".join("?" for _ in values)
    command = "INSERT OR REPLACE" if previous is not None else "INSERT"
    db.execute(f"{command} INTO {table} VALUES ({placeholders})", values)


ELEMENTS = {"fire", "water", "earth", "wind", "light", "dark"}


def text(v: str | None) -> str | None:
    v = (v or "").strip()
    return v or None


def integer(v: str | None) -> int | None:
    try:
        return int(str(v).replace(",", ""))
    except (TypeError, ValueError):
        return None


def last(row: dict, prefix: str, count: int = 5):
    """Value at the highest uncap stage that has one: atk5, then atk4, and so on.
    The wiki fills unused stages with "0", which counts as missing."""
    for i in range(count, 0, -1):
        v = text(row.get(f"{prefix}{i}"))
        if v and v != "0":
            return v
    return None


_REF_MARKER = re.compile("\x7f'\"`UNIQ--[^\x7f]*\x7f")
_LINK = re.compile(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]")
_TEMPLATE = re.compile(r"\{\{[^{}]*\}\}")
_TAG = re.compile(r"<(?!br)[^>]+>")


def clean(v: str | None) -> str | None:
    """Wikitext to plain text: links keep their label, markup and references go,
    line breaks stay as newlines."""
    v = text(v)
    if not v:
        return None
    v = _REF_MARKER.sub("", v)
    v = re.sub(r"<br\s*/?>", "\n", v, flags=re.I)
    v = _LINK.sub(r"\1", v)
    v = _TEMPLATE.sub("", v)
    v = _TAG.sub("", v)
    v = v.replace("'''", "").replace("''", "")
    v = re.sub(r"[ \t]+", " ", v)
    v = re.sub(r"\n\s*", "\n", v)
    return text(v)


def element(v: str | None) -> str:
    v = (v or "").strip().lower()
    return v if v in ELEMENTS else "any"

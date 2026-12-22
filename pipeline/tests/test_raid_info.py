import unittest

from pipeline.siero_pipeline import raid_info_audit, raid_info_validate as validate, raid_pages

RENDERED = ("Edit battle Cost to Host: 50 AP, Wind Crystal \u00d71 Wind Quartz \u00d71 Cost to Join: Rank 151+, 3 EP "
            "Unlock: Rank 151+, Clear Grimnir (Impossible) Participants: 18 Vice: 2nd-3rd Elixirs : Unlimited "
            "Blue 100% 50?% 9.72% (~1,249,895) 9.72% of total honor is required to guarantee a blue chest. "
            "Based on HP alone a minimum 1,055,495 honor is required to guarantee a blue chest. "
            "Typically 1,249,895 honor should be enough to guarantee a blue chest under normal circumstances.")


class RaidInfoTests(unittest.TestCase):
    def test_rendered_page_parse(self):
        info = raid_pages.parse(RENDERED)
        self.assertEqual(info["host"], "50 AP, 1\u00d7 Wind Crystal, 1\u00d7 Wind Quartz")
        self.assertEqual(info["join"], "Rank 151+, 3 EP")
        self.assertEqual((info["players"], info["blue_pct"]), (18, "9.72%"))
        self.assertEqual((info["honors_min"], info["honors_rec"]), (1055495, 1249895))

    def test_rec_only_template_is_not_mapped_to_the_minimum(self):
        body = ("{{Raids:Impossible Ennead\n|cost_host=60 AP,<br />{{Itm|True Fire Anima,1}}\n"
                "|loot_blue_contribution_rec={{ #expr: 570000000 / 100 * 0.08 round -3 }}\n")
        entry = raid_info_audit.audit_one(body)
        self.assertEqual(entry["wrapper"], "Raids:Impossible Ennead")
        self.assertEqual(entry["values"]["honors_rec"], 456000)
        self.assertIsNone(entry["values"]["honors_min"])
        self.assertEqual(entry["state"]["honors_min"], "wrapper_unavailable")
        self.assertEqual((entry["values"]["blue_pct"], entry["state"]["blue_pct"]), ("8%", "derived"))

    def test_validation_states(self):
        self.assertEqual(validate.compare("join", None, "Rank 120+, 3 EP"), "rendered_fill")
        self.assertEqual(validate.compare("join", "Rank 121+, 3 EP", "Rank 120+, 3 EP"), "conflict")
        self.assertEqual(validate.compare("host", "80 AP, 5\u00d7 A or 5\u00d7 B", "80 AP, 5\u00d7 A, 5\u00d7 B"), "agreed")
        self.assertEqual(validate.compare("host", "80 AP, Seal, 1/day", "80 AP, 1\u00d7 Seal"), "agreed")
        self.assertEqual(validate.compare("host", "100 AP, 3\u00d7 Odious Unique Item", "100 AP, 3\u00d7 Doomfire Missile"), "rendered_refines")
        self.assertEqual(validate.compare("honors_min", None, None), "unavailable")

    def _contract(self, raids, with_page=("a",)):
        import tempfile
        from pathlib import Path
        with tempfile.TemporaryDirectory() as root:
            for rid in with_page:
                (Path(root) / f"{rid}.html").write_text("x")
            titles = {rid: f"Raids:{rid}" for rid in raids}
            rows = validate.contract_rows(raids, Path(root), {}, titles)
        return {(r["raid_id"], r["field"]): r for r in rows["raid_info_field"]}, rows["raid_info_observation"]

    @staticmethod
    def _entry(**fields):
        base = {n: {"value": None, "state": "unavailable"} for n in ("host", "join", "players", "blue_pct", "honors_min")}
        for name, (value, state) in fields.items():
            base[name] = {"value": value, "state": state, **({"alternate": "alt"} if state == "conflict" else {})}
        rec = fields.pop("honors_rec", None)
        return {"fields": base, "honors_rec": rec[0] if rec else None, "honors_rec_source": "rendered" if rec else None}

    def test_contract_rows_keep_min_and_rec_independent(self):
        raids = {"a": self._entry(honors_min=(300, "agreed")), "b": self._entry(honors_min=(300, "agreed")),
                 "c": self._entry(), "d": self._entry(blue_pct=("8%", "rendered_fill"))}
        raids["a"]["honors_rec"], raids["a"]["honors_rec_source"] = 250, "rendered"   # rec < min
        raids["c"]["honors_rec"], raids["c"]["honors_rec_source"] = 456000, "rendered"  # rec only
        fields, _ = self._contract(raids, with_page=("a", "b", "c", "d"))
        self.assertEqual(fields[("a", "blue_honors")]["availability"], "present")
        self.assertEqual(fields[("a", "blue_honors_rec")]["availability"], "present")
        self.assertEqual(fields[("b", "blue_honors_rec")]["availability"], "unpublished")   # min only
        self.assertEqual(fields[("c", "blue_honors")]["availability"], "unpublished")        # rec only
        self.assertEqual(fields[("c", "blue_honors_rec")]["agreement"], "single_source")
        self.assertEqual(fields[("d", "blue_pct")]["availability"], "present")                # share only
        self.assertEqual(fields[("d", "blue_honors")]["availability"], "unpublished")

    def test_contract_conflict_keeps_both_observations_and_not_acquired_is_distinct(self):
        raids = {"a": self._entry(join=("Rank 121+", "conflict")), "z": self._entry()}
        fields, observations = self._contract(raids, with_page=("a",))
        self.assertEqual(fields[("a", "join_cost")]["agreement"], "conflict")
        self.assertEqual([o["value"] for o in observations if o["field"] == "join_cost"], ["Rank 121+", "alt"])
        self.assertEqual(fields[("a", "players")]["availability"], "unpublished")
        self.assertEqual(fields[("z", "players")]["availability"], "not_acquired")

    def test_refinement_keeps_the_superseded_pack_text(self):
        import sqlite3
        db = sqlite3.connect(":memory:")
        db.execute("CREATE TABLE raid_info(raid_id, host_cost, join_cost, players, blue_pct, blue_honors)")
        old, new = "100 AP, 3x Odious Unique Item", "100 AP, 3x Doomfire Missile"
        db.execute("INSERT INTO raid_info VALUES ('a', ?, NULL, NULL, NULL, NULL)", (old,))
        merged = validate.merge(db, {"a": {"host": new}}, {})
        field = merged["a"]["fields"]["host"]
        self.assertEqual((field["value"], field["alternate"]), (new, old))
        _, observations = self._contract(merged)
        self.assertEqual([(o["source_kind"], o["value"]) for o in observations],
                         [("pack_snapshot", old), ("rendered_page", new)])
        validate.apply(db, merged)
        self.assertEqual(db.execute("SELECT host_cost FROM raid_info").fetchone()[0], new)

    def test_cached_recommended_honors_name_the_template_not_the_pack(self):
        raids = {"a": self._entry()}
        raids["a"]["honors_rec"], raids["a"]["honors_rec_source"] = 456000, "cached_template"
        fields, _ = self._contract(raids)
        row = fields[("a", "blue_honors_rec")]
        self.assertEqual((row["source_kind"], row["source_locator"]), ("cached_template", "cache:Raids:a"))

    def _pack(self, root, join, page=RENDERED):
        import hashlib, json, sqlite3
        from pathlib import Path
        db = sqlite3.connect(":memory:")
        db.executescript("CREATE TABLE meta(key PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE raids(id, page);"
                         "CREATE TABLE raid_info(raid_id, host_cost, join_cost, players, blue_pct, blue_honors, boss_def)")
        db.execute("INSERT INTO raids VALUES ('a', 'Raids:A')")
        db.execute("INSERT INTO raid_info VALUES ('a', NULL, ?, NULL, NULL, NULL, 13)", (join,))
        (Path(root) / "a.html").write_text(page, encoding="utf-8")
        digest = hashlib.sha256((Path(root) / "a.html").read_bytes()).hexdigest()
        (Path(root) / "index.json").write_text(json.dumps(
            {"a": {"title": "Raids:A", "sha256": digest, "observed_at": "2026-12-21T16:08:34+00:00"}}), encoding="utf-8")
        return db

    def test_embed_keeps_the_conflict_and_its_evidence_in_the_pack(self):
        import json, tempfile
        from pathlib import Path
        with tempfile.TemporaryDirectory() as root:
            db = self._pack(root, "Rank 151+, 5 EP")
            result = validate.embed(db, Path(root) / "none", Path(root), "2026-12-22T00:00:00+00:00")
        self.assertEqual(result["conflicts"], ["a.join_cost"])
        self.assertEqual(db.execute("SELECT join_cost, players, blue_honors, boss_def FROM raid_info").fetchone(),
                         ("Rank 151+, 5 EP", 18, 1055495, 13))
        contract = json.loads(db.execute("SELECT value FROM meta WHERE key='raid_info_contract'").fetchone()[0])
        self.assertEqual((contract["version"], contract["built_at"]), (1, "2026-12-22T00:00:00+00:00"))
        self.assertEqual(contract["blue_honors_rec"], {"a": 1249895})
        seen = [(o["value"], o["observed_at"]) for o in contract["raid_info_observation"] if o["field"] == "join_cost"]
        self.assertEqual(seen, [("Rank 151+, 5 EP", None), ("Rank 151+, 3 EP", "2026-12-21T16:08:34+00:00")])

    def test_embed_refuses_a_missing_or_changed_page(self):
        import tempfile
        from pathlib import Path
        with tempfile.TemporaryDirectory() as root:
            db = self._pack(root, None)
            (Path(root) / "a.html").write_text("other", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "recorded digest"):
                validate.embed(db, Path(root) / "none", Path(root), "now")
            db.execute("INSERT INTO raid_info VALUES ('b', NULL, NULL, NULL, NULL, NULL, 10)")
            (Path(root) / "a.html").write_text(RENDERED, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "raid b"):
                validate.embed(db, Path(root) / "none", Path(root), "now")
            (Path(root) / "index.json").unlink()
            with self.assertRaisesRegex(FileNotFoundError, "data-pipeline"):
                validate.embed(db, Path(root) / "none", Path(root), "now")


if __name__ == "__main__":
    unittest.main()

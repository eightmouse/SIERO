import json
import sqlite3
import tempfile
import unittest
from pathlib import Path

from pipeline.siero_pipeline import d1


class D1Tests(unittest.TestCase):
    def test_snapshot_integrity_and_raw_progression_evidence(self):
        with tempfile.TemporaryDirectory() as directory:
            cache = Path(directory)
            path = cache / "source.json"
            path.write_text(json.dumps({"cargoquery": [{"title": {"id": "1", "name": "Example", "evo max": "6", "atk1": "0", "atk2": "500", "atk5": ""}}]}), encoding="utf-8")
            manifest = {"source": {"cache_file": path.name, "sha256": d1.sha(path.read_bytes()), "parameters": {"tables": "weapons"}}}
            rows, _, files = d1.evidence_index(cache, manifest)
            source = d1.catalog_sources(rows, "weapons", "1")[0]
            self.assertEqual(source["fields"]["atk1"], "0")
            self.assertEqual(source["fields"]["atk5"], "")
            self.assertEqual(source["fields"]["evo_max"], "6")
            self.assertEqual(source["row"], 0)
            self.assertTrue(files[path.name]["pack_source"])
            class_file = cache / "class.json"
            class_file.write_text(json.dumps({"cargoquery": [{"title": {"class id": "", "name": "Unbound"}}]}), encoding="utf-8")
            manifest["class"] = {"cache_file": class_file.name, "sha256": d1.sha(class_file.read_bytes()), "parameters": {"tables": "class_skill"}}
            rows, _, _ = d1.evidence_index(cache, manifest)
            self.assertEqual(rows[("class_skill", None)][0]["fields"]["name"], "Unbound")
            path.write_text("{}", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                d1.evidence_index(cache, manifest)

    def test_equipment_reasons_are_independent_of_representation(self):
        db = sqlite3.connect(":memory:")
        db.executescript("""
        CREATE TABLE weapons(id,name,element,rarity,series,atk_max,max_uncap);
        CREATE TABLE weapon_skills(weapon_id,slot,unlock_level,icon,description);
        CREATE TABLE weapon_skill_options(weapon_id);
        INSERT INTO weapons VALUES ('1','Ordinary','fire','SSR',NULL,100,4),('2','Choice','fire','SSR','special',100,6);
        INSERT INTO weapon_skills VALUES ('1',1,0,'icon','Skill'),('2',1,0,'icon','Unparsed');
        INSERT INTO weapon_skill_options VALUES ('2');
        """)
        result = d1.eligibility(db, {("weapon_skill", "1:1:0"): [{"stat": "atk"}]})
        self.assertEqual(result["1"]["data_gate_reasons"], [])
        self.assertEqual(result["2"]["unread_skill_keys"], ["2:1:0"])
        self.assertEqual(set(result["2"]["data_gate_reasons"]), {"series_outside_reviewed_rules", "selectable_skill_slots", "unread_skill_rows", "no_effect_rows_in_checked_slots"})


if __name__ == "__main__":
    unittest.main()

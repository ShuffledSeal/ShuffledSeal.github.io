#!/usr/bin/env python3
"""Synthetic editorial-gate regressions; no personal or production row data."""
import unittest

from build_completion import validate_editorial


class EditorialGateTests(unittest.TestCase):
    def spec(self, **changes):
        value = {
            "id": "synthetic-quality-fixture",
            "discover": True,
            "requirements": {"project_type": "rom-hack", "status": "Complete stable release"},
            "quality_evidence": ["Established synthetic reviewer: https://example.invalid/review"],
        }
        value.update(changes)
        return value

    def test_high_quality_stable_fixture_is_accepted(self):
        self.assertIsNone(validate_editorial(self.spec()))

    def test_missing_quality_evidence_is_rejected(self):
        with self.assertRaises(ValueError):
            validate_editorial(self.spec(quality_evidence=[]))

    def test_wip_demo_and_abandoned_fixtures_are_rejected(self):
        for status in ["WIP", "Public demo", "Abandoned", "Unfinished", "Beta"]:
            with self.subTest(status=status), self.assertRaises(ValueError):
                validate_editorial(self.spec(requirements={"project_type": "rom-hack", "status": status}))

    def test_local_catalogue_support_does_not_require_editorial_selection(self):
        self.assertIsNone(validate_editorial(self.spec(discover=False, quality_evidence=[])))


if __name__ == "__main__":
    unittest.main()

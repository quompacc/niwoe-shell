import datetime
import unittest

import arch_cve as v


def tracker(status="resolved", fixed="1:2.4.21+dfsg-1"):
    return {"cups": {"CVE-1": {"releases": {"sid": {
        "status": status, "fixed_version": fixed}}}}}


class Tests(unittest.TestCase):
    def test_versions(self):
        self.assertTrue(v.older("2.4.20", "2.4.21"))
        self.assertTrue(v.older("2.9", "2.10"))
        self.assertTrue(v.older("3.5.30", "3.5.30.1"))
        self.assertFalse(v.older("1.2", "1.2.0"))
        self.assertFalse(v.older("1.2", "1.2rc1"))
        self.assertFalse(v.older("127", "127"))

    def test_archs_versions(self):
        for given, plain in [("1:1.6.12-1", "1.6.12"), ("7.3.11.arch1-2", "7.3.11"),
                             ("10.6p2-1", "10.6p2"), ("0.9rc5-2", "0.9rc5"),
                             ("1.4.r12.g0a1b2c3-1", "1.4")]:
            self.assertEqual(v.plain_version(given), plain)

    def test_an_older_version_is_a_finding(self):
        self.assertTrue(v.findings({"cups": "2.4.20"}, tracker())[0])
        self.assertFalse(v.findings({"cups": "2.4.21"}, tracker())[0])

    def test_only_fixed_ones_are_reported(self):
        self.assertFalse(v.findings({"cups": "2.4.20"}, tracker("open"))[0])
        self.assertFalse(v.findings({"cups": "2.4.20"}, tracker(fixed="0"))[0])

    def test_unknown_sources_are_named(self):
        self.assertEqual(v.findings({"niwoe-shell": "1"}, tracker())[1], ["niwoe-shell"])

    def test_a_source_under_another_name_is_not_passed_over(self):
        debian = {"gnutls28": {}, "libfoo2": {}}
        self.assertEqual(v.lookalikes(["foo", "niwoe-shell", "sdl3"], debian), {"foo": "libfoo2"})
        self.assertFalse(v.findings({"gnutls": "3.8"}, debian)[1])

    def test_a_branch_left_behind_is_a_finding_of_its_own(self):
        self.assertEqual(v.behind(["linux 7.3.11 7.3.12"])["BEHIND-7.3.12", "linux"][0], "7.3.11")

    def test_the_date_of_intels_microcode(self):
        self.assertEqual(v.upstream("3.20260925.1"), "20260925")

    def test_a_version_debian_went_back_to(self):
        self.assertEqual(v.upstream("1.4+really1.3.50+dfsg-1"), "1.3.50")

    def test_a_malformed_review_is_refused(self):
        day = datetime.date(2026, 12, 30)
        self.assertEqual(v.reviewed("# x\nC\ts\topen\t2026-12-30\twhy")["C", "s"], ("open", day, "why"))
        for bad in ("C\ts\tmaybe\t2026-12-30\twhy", "C\ts\topen\tgestern\twhy", "C\ts\topen\twhy"):
            with self.assertRaises(SystemExit):
                v.reviewed(bad)

    def test_after_three_days_a_decision_is_due(self):
        day = datetime.date(2026, 12, 30)
        known = {("C", "a"): ("open", day, ""), ("C", "b"): ("wait", day, ""), ("C", "gone"): ("open", day, "")}
        found = {("C", "a"): (), ("C", "b"): ()}
        self.assertEqual(v.overdue(known, found, day + datetime.timedelta(3)), [])
        self.assertEqual(v.overdue(known, found, day + datetime.timedelta(4)), [("C", "a")])


if __name__ == "__main__":
    unittest.main()

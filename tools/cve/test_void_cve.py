import unittest

import void_cve as v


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

    def test_our_cups_counts_as_the_version_it_is_built_from(self):
        name, version = v.split_pkgver("cups-2.4.20.0.10.3_1")
        self.assertEqual((name, version), ("cups", "2.4.20.0.10.3"))
        self.assertTrue(v.findings({name: version}, tracker())[0])
        self.assertFalse(v.findings({name: "2.4.21.0.10.4"}, tracker())[0])

    def test_only_fixed_ones_are_reported(self):
        self.assertFalse(v.findings({"cups": "2.4.20"}, tracker("open"))[0])
        self.assertFalse(v.findings({"cups": "2.4.20"}, tracker(fixed="0"))[0])

    def test_unknown_sources_are_named(self):
        self.assertEqual(v.findings({"niwoe-shell": "1"}, tracker())[1], ["niwoe-shell"])

    def test_a_source_under_another_name_is_not_passed_over(self):
        debian = {"gnutls28": {}, "libfoo2": {}}
        self.assertEqual(v.lookalikes(["foo", "niwoe-shell", "SDL3"], debian), {"foo": "libfoo2"})
        self.assertFalse(v.findings({"gnutls": "3.8"}, debian)[1])

    def test_a_branch_left_behind_is_a_finding_of_its_own(self):
        self.assertEqual(v.behind(["ffmpeg6 6.1.6 6.1.7"])["BEHIND-6.1.7", "ffmpeg6"][0], "6.1.6")

    def test_the_date_of_intels_microcode(self):
        self.assertEqual(v.upstream("3.20260925.1"), "20260925")

    def test_a_version_debian_went_back_to(self):
        self.assertEqual(v.upstream("1.4+really1.3.50+dfsg-1"), "1.3.50")

    def test_a_malformed_review_is_refused(self):
        self.assertEqual(v.reviewed("# x\nC\ts\topen\twhy")["C", "s"], ("open", "why"))
        with self.assertRaises(SystemExit):
            v.reviewed("C\ts\tmaybe\twhy")


if __name__ == "__main__":
    unittest.main()

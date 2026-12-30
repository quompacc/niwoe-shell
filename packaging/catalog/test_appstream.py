#!/usr/bin/env python3
"""Tests of packaging/catalog/appstream.py (standard library only).

    python3 -I packaging/catalog/test_appstream.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import appstream  # noqa: E402
from appstream import Refused  # noqa: E402


def catalogue(*components, origin="archlinux-arch-extra"):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<components version="1.0" origin="{origin}">{"".join(components)}</components>'
    ).encode()


def component(description="", ident="org.example.App", kind="desktop-application", more=""):
    return (
        f'<component type="{kind}"><id>{ident}</id><pkgname>app</pkgname>'
        '<url type="help">https://help.example</url>'
        f'<url type="homepage">https://example.org</url>{more}{description}</component>'
    )


def read(*components):
    return appstream.read_components(catalogue(*components))[1]


class XmlSafety(unittest.TestCase):
    def test_doctype_and_entities_are_refused(self):
        for doc in (
            b'<!DOCTYPE x SYSTEM "file:///etc/passwd"><x/>',
            b'<!DOCTYPE x [<!ENTITY a "aaaa">]><x>&a;</x>',
            b'<x><!ENTITY a "a"></x>',
            b'<?xml-stylesheet href="http://evil"?><x/>',
            "<!DOCTYPE x><x/>".encode("utf-16"),
            b"\xff\xfe<\x00x\x00/\x00>\x00",
        ):
            with self.assertRaises(Refused, msg=doc):
                appstream.parse_xml(doc)

    def test_undefined_entity_is_an_error(self):
        with self.assertRaises(Refused):
            appstream.parse_xml(b"<x>&nbsp;</x>")

    def test_plain_xml_reads(self):
        self.assertEqual(appstream.parse_xml(b"<x>a &amp; b</x>").text, "a & b")


class Descriptions(unittest.TestCase):
    def test_german_block_wins(self):
        (c,) = read(
            component(
                "<description><p>One.</p></description>"
                "<description xml:lang='fr'><p>Un.</p></description>"
                "<description xml:lang='de'><p>Eins <em>und</em>\n  mehr.</p>"
                "<ul><li>Ä</li></ul></description>"
            )
        )
        self.assertEqual((c.description, c.language), (["Eins und mehr.", "• Ä"], "de"))
        self.assertEqual((c.package, c.homepage), ("app", "https://example.org"))

    def test_english_without_a_german_one(self):
        (c,) = read(component("<description><p>One.</p><p>Two.</p></description>"))
        self.assertEqual((c.description, c.language), (["One.", "Two."], "en"))
        self.assertEqual(read(component())[0].description, [])

    def test_never_half_german(self):
        (c,) = read(
            component("<description><p>One.</p><p xml:lang='de'>Eins.</p><p>Two.</p></description>")
        )
        self.assertEqual((c.description, c.language), (["One.", "Two."], "en"))

    def test_web_pages_lose_tracking(self):
        self.assertEqual(
            appstream.web_page("https://kdenlive.org/?mtm_campaign=a&mtm_kwd=b"),
            "https://kdenlive.org/",
        )
        self.assertEqual(appstream.web_page("https://x.org/?p=1&utm_source=y"), "https://x.org/?p=1")
        self.assertEqual(appstream.web_page("javascript:alert(1)"), "")

    def test_shorten_keeps_whole_paragraphs_and_sentences(self):
        self.assertEqual(appstream.shorten(["A.", "B\tc\\d."]), "A.\\nB c/d.")
        long = "Erster Satz. " + "x" * 50 + ". Rest " * 40
        cut = appstream.shorten([long], 80)
        self.assertTrue(cut.endswith(".") and len(cut) <= 80, cut)
        self.assertEqual(appstream.shorten(["Kurz.", "Liste:", "y" * 100], 30), "Kurz.")


class Components(unittest.TestCase):
    def test_the_program_is_picked_among_its_parts(self):
        parts = read(
            component(kind="addon", ident="app"),
            component(ident="app-viewer.desktop"),
            component(ident="org.example.App"),
        )
        self.assertEqual(appstream.pick(parts, "app").id, "org.example.App")
        self.assertEqual(appstream.pick(parts, "app", "app-viewer.desktop").id, "app-viewer.desktop")
        self.assertIsNone(appstream.pick(parts, "app", "missing"))
        self.assertIsNone(appstream.pick(parts[:1], "app"))

    def test_only_plain_icon_names_and_origins(self):
        icons = (
            '<icon type="cached" width="128" height="128">../../x.jxl</icon>'
            '<icon type="cached" width="64" height="64">app_a.jxl</icon>'
            '<icon type="cached" width="48" height="48">.x</icon><icon type="stock">a</icon>'
        )
        self.assertEqual(read(component(more=icons))[0].icons, {64: "app_a.jxl"})
        for origin in ("", "../x", ".."):
            with self.assertRaises(Refused):
                appstream.read_components(catalogue(origin=origin))
        with self.assertRaises(Refused):
            appstream.read_components(b"<component/>")

    def test_png_size(self):
        png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (64).to_bytes(4, "big") * 2
        self.assertEqual(appstream.png_size(png), (64, 64))
        self.assertIsNone(appstream.png_size(b"GIF89a"))


if __name__ == "__main__":
    unittest.main()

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


def metainfo(description):
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<component type="desktop-application"><id>org.example.App</id>'
        "<metadata_license>CC0-1.0</metadata_license>"
        '<url type="homepage">https://example.org</url>'
        '<launchable type="desktop-id">org.example.App.desktop</launchable>'
        f"<description>{description}</description></component>"
    ).encode()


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
    def test_german_when_every_part_is_translated(self):
        m = appstream.read_metainfo(
            "m.xml",
            metainfo(
                "<p>One.</p><p xml:lang='de'>Eins.</p><p xml:lang='fr'>Un.</p>"
                "<ul><li>A</li><li xml:lang='de_DE'>Ä</li></ul>"
            ),
        )
        self.assertEqual((m.description, m.language), (["Eins.", "• Ä"], "de"))
        self.assertEqual(m.homepage, "https://example.org")
        self.assertEqual(m.metadata_license, "CC0-1.0")
        self.assertEqual(m.launchables, ["org.example.App.desktop"])

    def test_namespaced_metainfo_reads(self):
        doc = metainfo("<p>One.</p>").replace(
            b"<component ", b'<component xmlns="https://specifications.freedesktop.org/metainfo/1.0" '
        )
        m = appstream.read_metainfo("m.xml", doc)
        self.assertEqual((m.id, m.description), ("org.example.App", ["One."]))

    def test_english_when_a_part_lacks_german(self):
        m = appstream.read_metainfo(
            "m.xml",
            metainfo("<p>One <em>big</em>\n  thing.</p><p xml:lang='de'>Eins.</p><p>Two.</p>"),
        )
        self.assertEqual((m.description, m.language), (["One big thing.", "Two."], "en"))

    def test_untranslated_list_items_are_left_out(self):
        m = appstream.read_metainfo(
            "m.xml",
            metainfo(
                "<p>One.</p><p xml:lang='de'>Eins.</p><ul><li>A</li>"
                "<li xml:lang='de'>Ä</li><li>B</li></ul>"
            ),
        )
        self.assertEqual((m.description, m.language), (["Eins.", "• Ä"], "de"))
        m = appstream.read_metainfo(
            "m.xml",
            metainfo("<p>One.</p><p xml:lang='de'>Eins.</p><ul><li>A</li><li>B</li></ul>"),
        )
        self.assertEqual(m.language, "en")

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


class Svg(unittest.TestCase):
    def svg(self, body, attrs=""):
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" '
            f'xmlns:xlink="http://www.w3.org/1999/xlink" {attrs}>{body}</svg>'
        ).encode()

    def test_clean_svg_passes(self):
        appstream.check_svg(
            self.svg(
                '<defs><linearGradient id="g"/></defs>'
                '<rect fill="url(#g)" style="fill: url( #g )"/><use xlink:href="#g"/>'
                '<image href="data:image/png;base64,iVBORw0KGgo="/>'
            )
        )

    def test_embedded_picture_is_noticed(self):
        self.assertFalse(appstream.has_picture(self.svg("<rect/>")))
        self.assertTrue(
            appstream.has_picture(
                self.svg('<g><image href="data:image/png;base64,iVBORw0KGgo="/></g>')
            )
        )

    def test_unclean_svg_is_refused(self):
        for body, attrs in (
            ("<script>alert(1)</script>", ""),
            ("<foreignObject/>", ""),
            ('<image xlink:href="https://example.org/a.png"/>', ""),
            ('<image href="data:image/svg+xml;base64,PHN2Zz4="/>', ""),
            ('<use href="other.svg#a"/>', ""),
            ('<rect fill="url(https://example.org/x)"/>', ""),
            ("<style>@import 'x.css';</style>", ""),
            ("<style>rect { fill: url(x.svg#a) }</style>", ""),
            ("", 'onload="alert(1)"'),
            ('<a href="javascript:alert(1)"/>', ""),
        ):
            with self.assertRaises(Refused, msg=body or attrs):
                appstream.check_svg(self.svg(body, attrs))
        with self.assertRaises(Refused):
            appstream.check_svg(b"<html/>")

    def test_png_size_and_icon_order(self):
        png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (64).to_bytes(4, "big") * 2
        self.assertEqual(appstream.png_size(png), (64, 64))
        self.assertIsNone(appstream.png_size(b"GIF89a"))
        files = {
            "usr/share/icons/hicolor/48x48/apps/a.png": b"",
            "usr/share/icons/hicolor/128x128/apps/a.png": b"",
            "usr/share/icons/hicolor/64x64@2/apps/a.png": b"",
            "usr/share/pixmaps/a.png": b"",
        }
        self.assertEqual(
            appstream.icon_candidates(files, "a"),
            [
                "usr/share/icons/hicolor/128x128/apps/a.png",
                "usr/share/icons/hicolor/64x64@2/apps/a.png",
                "usr/share/icons/hicolor/48x48/apps/a.png",
                "usr/share/pixmaps/a.png",
            ],
        )


if __name__ == "__main__":
    unittest.main()

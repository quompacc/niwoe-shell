"""Reading AppStream metainfo, desktop entries and icons out of a package.

Part of packaging/catalog/generate.py (docs/pakete.md, "Katalog"). Only
the Python standard library. Everything here works on bytes taken from a
package archive in memory; nothing is written under a name from the
archive, nothing is executed.

XML safety: ElementTree uses expat, which never loads external entities
or DTDs (ElementTree sets no handler for them). On top of that every
document with a DOCTYPE or an entity declaration is refused before
parsing, so neither external references nor entity expansion ("billion
laughs") can happen.
"""

import re
import urllib.parse
import xml.etree.ElementTree as ET

XML_LANG = "{http://www.w3.org/XML/1998/namespace}lang"
GERMAN = {"de", "de_DE", "de-DE"}
MAX_DESCRIPTION = 1200
SEPARATOR = "\\n"  # the two characters backslash and n (catalog/details.tsv)


class Refused(Exception):
    """A document this generator does not read (unsafe or broken)."""


def parse_xml(data):
    """Parses untrusted XML; refuses DTDs, entities and stylesheets.

    Without a DOCTYPE no entity can be declared and no external DTD or
    entity can be named, and expat reports any other entity than the five
    predefined ones as an error. The check runs on text that is plain
    UTF-8 (or ASCII), so a UTF-16 document cannot hide a DOCTYPE from it.
    """
    if b"\x00" in data:
        raise Refused("not UTF-8")
    try:
        text = data.decode("utf-8").lower()
    except UnicodeDecodeError:
        raise Refused("not UTF-8") from None
    if "<!doctype" in text or "<!entity" in text:
        raise Refused("DOCTYPE or entity declaration")
    if "<?xml-stylesheet" in text:
        raise Refused("stylesheet processing instruction")
    try:
        return ET.fromstring(data)
    except ET.ParseError as error:
        raise Refused(f"not well-formed XML: {error}") from None


def local(tag):
    return tag.rsplit("}", 1)[-1] if isinstance(tag, str) else ""


def text_of(element):
    return " ".join("".join(element.itertext()).split())


# --- metainfo ---------------------------------------------------------------


class Metainfo:
    """The parts of one metainfo file the catalogue uses."""

    def __init__(self, path, root):
        self.path = path
        self.type = root.get("type", "")
        self.id = (root.findtext("id") or "").strip()
        self.metadata_license = (root.findtext("metadata_license") or "").strip()
        self.homepage = ""
        for url in root.findall("url"):
            if url.get("type") == "homepage" and url.get(XML_LANG) is None:
                self.homepage = (url.text or "").strip()
                break
        self.launchables = [
            (l.text or "").strip()
            for l in root.findall("launchable")
            if l.get("type") == "desktop-id"
        ]
        self.stock_icon = ""
        for icon in root.findall("icon"):
            if icon.get("type") == "stock":
                self.stock_icon = (icon.text or "").strip()
        self.description, self.language = describe(root)

    def is_application(self):
        return self.type in ("desktop-application", "desktop")


def read_metainfo(path, data):
    root = parse_xml(data)
    # Some files put the elements into the metainfo namespace
    # (xmlns="https://specifications.freedesktop.org/metainfo/1.0").
    for element in root.iter():
        element.tag = local(element.tag)
    if root.tag not in ("component", "application"):
        raise Refused(f"root element <{local(root.tag)}>")
    return Metainfo(path, root)


def describe(component):
    """The description as (paragraphs, "de" | "en"), or ([], "").

    German when every paragraph and at least half of the list items have a
    German translation; list items without one are then left out (a
    shorter feature list reads fine, a paragraph missing would not). So a
    description is never half German, half English.
    """
    blocks = component.findall("description")
    base = [b for b in blocks if b.get(XML_LANG) is None]
    if not base:
        return [], ""
    whole = [b for b in blocks if b.get(XML_LANG) in GERMAN]
    if whole:
        units = units_of(whole[0])
        if units:
            return units_with_text(units, None), "de"
    units = units_of(base[0])
    if not units:
        return [], ""

    def german(unit):
        return any(lang in GERMAN for lang in unit[2])

    paragraphs = [u for u in units if u[0] == "p"]
    items = [u for u in units if u[0] == "li"]
    if all(map(german, paragraphs)) and 2 * sum(map(german, items)) >= len(items):
        return units_with_text([u for u in units if german(u)], "de"), "de"
    return units_with_text(units, None), "en"


def units_of(description):
    """[(kind, english, {lang: text})] for each <p> and <li>, in order.

    Translations follow their original as siblings with xml:lang (the
    layout itstool and msgfmt write).
    """
    units = []

    def add(element, kind):
        lang = element.get(XML_LANG)
        text = text_of(element)
        if not text:
            return
        if lang is None:
            units.append([kind, text, {}])
        elif units and units[-1][0] == kind:
            units[-1][2][lang] = text

    for child in description:
        name = local(child.tag)
        if name == "p":
            add(child, "p")
        elif name in ("ul", "ol"):
            for item in child:
                if local(item.tag) == "li":
                    add(item, "li")
    return units


def units_with_text(units, language):
    out = []
    for kind, english, translations in units:
        text = english
        if language == "de":
            text = next(translations[l] for l in translations if l in GERMAN)
        out.append("• " + text if kind == "li" else text)
    return out


def clean(text):
    # No tabs or line breaks in a TSV field; a backslash would be read as
    # the start of the separator.
    return " ".join(text.replace("\\", "/").split())


def web_page(url):
    """An http(s) address without tracking parameters (utm_, mtm_), or ""."""
    url = clean(url)
    if not url.startswith(("https://", "http://")):
        return ""
    parts = urllib.parse.urlsplit(url)
    query = [
        (k, v)
        for k, v in urllib.parse.parse_qsl(parts.query, keep_blank_values=True)
        if not k.lower().startswith(("utm_", "mtm_"))
    ]
    return urllib.parse.urlunsplit(parts._replace(query=urllib.parse.urlencode(query)))


def shorten(paragraphs, limit=MAX_DESCRIPTION):
    """Joins paragraphs with SEPARATOR, at most `limit` characters.

    Whole paragraphs are kept while they fit; a first paragraph that is too
    long is cut after its last full sentence. A paragraph left ending in
    ":" (its list did not fit) is dropped.
    """
    paragraphs = [clean(p) for p in paragraphs if clean(p)]
    kept = []
    length = 0
    for p in paragraphs:
        extra = len(p) + (len(SEPARATOR) if kept else 0)
        if length + extra > limit:
            if not kept:
                kept.append(cut_sentence(p, limit))
            break
        kept.append(p)
        length += extra
    while len(kept) > 1 and kept[-1].endswith(":"):
        kept.pop()
    return SEPARATOR.join(kept)


def cut_sentence(text, limit):
    head = text[:limit]
    ends = [m.end() for m in re.finditer(r"[.!?](?=\s)", head)]
    if ends:
        return head[: ends[-1]]
    return head[: max(head.rfind(" "), 1)].rstrip(" ,;:") + " …"


def pick_metainfo(entries, package, wanted_id=""):
    """The metainfo of the program among a package's files."""
    if wanted_id:
        for m in entries:
            if m.id == wanted_id:
                return m
        return None
    apps = [m for m in entries if m.is_application()] or entries
    if not apps:
        return None
    key = package.lower()

    def score(m):
        ident = m.id.lower().removesuffix(".desktop")
        last = ident.rsplit(".", 1)[-1]
        return (last == key, key in ident, bool(m.description), -len(ident))

    return max(apps, key=score)


# --- desktop entries --------------------------------------------------------


def desktop_entry(data):
    """The keys of [Desktop Entry] as a dict (only the untranslated ones)."""
    keys = {}
    section = None
    for raw in data.decode("utf-8", "replace").splitlines():
        line = raw.strip()
        if line.startswith("["):
            section = line
            continue
        if section != "[Desktop Entry]" or "=" not in line or line.startswith("#"):
            continue
        key, value = line.split("=", 1)
        keys.setdefault(key.strip(), value.strip())
    return keys


def visible(entry):
    return entry.get("NoDisplay", "").lower() != "true" and entry.get(
        "Hidden", ""
    ).lower() != "true"


# --- icons ------------------------------------------------------------------

SVG_FORBIDDEN = {
    "script",
    "foreignobject",
    "iframe",
    "embed",
    "object",
    "audio",
    "video",
    "handler",
    "listener",
}
EMBEDDED_PICTURE = re.compile(r"data:image/(png|jpeg);base64,[A-Za-z0-9+/=\s]+")
FOREIGN_URL = re.compile(r"url\(\s*+['\"]?+\s*+(?!#)", re.IGNORECASE)


def check_svg(data):
    """Raises Refused unless the SVG references nothing outside itself.

    No scripts or embedded documents, no event attributes, every href
    (also xlink:href) is a fragment "#…" (so no data: pictures either),
    or an embedded PNG or JPEG picture (data:image/png;base64,…: decoded
    by the renderer as a picture, it can reference nothing), no url() or
    @import to anything but a fragment, in attributes or <style>.
    """
    if len(data) > 1 << 20:
        raise Refused("SVG larger than 1 MiB")
    root = parse_xml(data)
    if local(root.tag) != "svg":
        raise Refused("root element is not <svg>")
    for element in root.iter():
        name = local(element.tag).lower()
        if name in SVG_FORBIDDEN:
            raise Refused(f"<{name}>")
        if name == "style":
            css = element.text or ""
            if FOREIGN_URL.search(css) or "@import" in css.lower():
                raise Refused("<style> with an outside reference")
        for attribute, value in element.attrib.items():
            key = local(attribute).lower()
            if key.startswith("on"):
                raise Refused(f"event attribute {key}")
            if key == "href" and not (
                value.strip().startswith("#") or EMBEDDED_PICTURE.fullmatch(value.strip())
            ):
                raise Refused(f"href to {value[:40]!r}")
            if FOREIGN_URL.search(value) or "javascript:" in value.lower():
                raise Refused(f"outside reference in {key}")
            if key == "style" and "@import" in value.lower():
                raise Refused("@import in style")


def has_picture(data):
    """Whether the SVG embeds a picture instead of only drawing."""
    return any(local(e.tag).lower() == "image" for e in parse_xml(data).iter())


def png_size(data):
    """(width, height) of a PNG, or None if it is not one."""
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        return None
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


HICOLOR = re.compile(r"usr/share/icons/hicolor/(\d+)x(\d+)(?:@(\d))?/apps/(.+)\.png$")


def icon_candidates(files, name):
    """Paths of icon files for an icon name, best first: the scalable SVG,
    then the PNGs from the largest down, then /usr/share/pixmaps."""
    if not name:
        return []
    if name.startswith("/"):
        return [name.lstrip("/")]
    out = [f"usr/share/icons/hicolor/scalable/apps/{name}.svg"]
    pngs = []
    for path in files:
        m = HICOLOR.match(path)
        if m and m.group(4) == name:
            size = int(m.group(1)) * int(m.group(3) or 1)
            pngs.append((size, m.group(3) is None, path))
    out += [p for _, _, p in sorted(pngs, reverse=True)]
    out += [f"usr/share/pixmaps/{name}.svg", f"usr/share/pixmaps/{name}.png"]
    return [p for p in out if p in files]

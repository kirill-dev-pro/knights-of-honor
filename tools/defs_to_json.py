#!/usr/bin/env python3
"""Dump the Knights of Honor (2004) demo game-data tables to JSON.

Usage:
    python3 -I tools/defs_to_json.py <extracted_demo_dir> [--out <json_dir>]

<extracted_demo_dir> is the folder that holds Defs/, Texts/ and Maps/
(e.g. extracted/demo).  The script only reads files from it as text: it never
imports, executes or writes anything inside that folder.  Standard library only.

Output (default: docs/data/json next to this repository's tools/ folder):
    constants.json, buildings.json, units.json, advantages.json, goods.json,
    skills.json, spies.json, religion.json, diplomacy.json, quests.json,
    happiness_rebels.json, kingdoms_provinces.json, texts_index.json

Every record carries a "_source" field naming the file (and section) it came
from.  Values are kept exactly as written in the files; derived fields are
named "derived_*" or documented in docs/data/README.md.
"""

import argparse
import csv
import io
import json
import os
import re
import sys
from collections import OrderedDict, Counter

# ---------------------------------------------------------------------------
# Decoding
# ---------------------------------------------------------------------------


# 8-bit fallback for files that are neither UTF-16 nor UTF-8.  The English
# demo uses cp1252; the Russian full game ("texts = 5.00.RUS" in
# Texts/settings.ini) writes its 8-bit files in cp1251.  main() picks it.
LEGACY_ENCODING = "cp1252"


def read_text(path):
    """Read a data file with a tolerant decoder (UTF-16 BOM, UTF-8, LEGACY_ENCODING)."""
    with open(path, "rb") as fh:
        raw = fh.read()
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        text = raw.decode("utf-16")
    elif raw[:3] == b"\xef\xbb\xbf":
        text = raw[3:].decode("utf-8", "replace")
    else:
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            text = raw.decode(LEGACY_ENCODING, "replace")
    return text.replace("\r\n", "\n").replace("\r", "\n")


def detect_legacy_encoding(texts_dir):
    """cp1251 when Texts/settings.ini says texts = ...RUS, else cp1252."""
    sp = os.path.join(texts_dir, "settings.ini")
    try:
        with open(sp, "rb") as fh:
            s = fh.read().decode("latin-1")
    except OSError:
        return "cp1252"
    m = re.search(r"texts\s*=\s*([^\r\n]*)", s, re.I)
    return "cp1251" if m and "RUS" in m.group(1).upper() else "cp1252"


# ---------------------------------------------------------------------------
# Generic def/ini parser
# ---------------------------------------------------------------------------


class Node(object):
    """A [section] of a def file.  kv keeps key order; repeated keys -> list."""

    __slots__ = ("name", "kv", "items", "children", "comments_before", "line")

    def __init__(self, name, line=0):
        self.name = name
        self.kv = OrderedDict()
        self.items = []
        self.children = []
        self.comments_before = []
        self.line = line

    def child(self, name):
        lname = name.lower()
        for c in self.children:
            if c.name.lower() == lname:
                return c
        return None

    def get(self, key, default=None):
        lk = key.lower()
        for k, v in self.kv.items():
            if k.lower() == lk:
                return v
        return default

    def to_dict(self):
        d = OrderedDict()
        for k, v in self.kv.items():
            d[k] = v
        if self.items:
            d["_items"] = list(self.items)
        for c in self.children:
            cd = c.to_dict()
            if c.name in d:
                if not isinstance(d[c.name], list) or not d.get("_multi_" + c.name):
                    d[c.name] = [d[c.name]]
                    d["_multi_" + c.name] = True
                d[c.name].append(cd)
            else:
                d[c.name] = cd
        for k in [k for k in d if k.startswith("_multi_")]:
            del d[k]
        return d


SECTION_RE = re.compile(r"^\s*\[(/?)([^\]]*)\]\s*$")
KV_RE = re.compile(r"^\s*([^=]+?)\s*=\s*(.*?)\s*$")


def strip_comment(line):
    """Remove ';' comments: whole-line ones and ' ;' trailing ones.

    A ';' glued to text (e.g. 'units;militia', 'buildings;%s_desc') is part of
    a text reference, not a comment.
    """
    s = line.strip()
    if s.startswith(";") or s.startswith("//"):
        return "", s
    m = re.search(r"\s;", line)
    if m:
        return line[: m.start()].rstrip(), line[m.start():].strip()
    return line.rstrip(), None


def parse_def(text, keep_comments=False):
    """Parse KoH def syntax into a Node tree (root has name '')."""
    lines = text.split("\n")
    closed = Counter()
    for ln in lines:
        m = SECTION_RE.match(ln)
        if m and m.group(1) == "/":
            closed[m.group(2).strip().lower()] += 1
    root = Node("")
    stack = [(root, True)]  # (node, explicit)
    pending_comments = []
    for i, ln in enumerate(lines, 1):
        body, comment = strip_comment(ln)
        if comment and keep_comments:
            pending_comments.append(comment)
        if not body.strip():
            continue
        m = SECTION_RE.match(body)
        if m:
            name = m.group(2).strip()
            if m.group(1) == "/":
                lname = name.lower()
                # pop until the matching section is closed
                for j in range(len(stack) - 1, 0, -1):
                    if stack[j][0].name.lower() == lname:
                        del stack[j:]
                        break
                continue
            explicit = closed[name.lower()] > 0
            # an implicit (never closed) section on top is a sibling: close it
            while len(stack) > 1 and not stack[-1][1]:
                stack.pop()
            node = Node(name, i)
            node.comments_before = pending_comments
            pending_comments = []
            stack[-1][0].children.append(node)
            stack.append((node, explicit))
            continue
        cur = stack[-1][0]
        m = KV_RE.match(body)
        if m:
            k, v = m.group(1).strip(), m.group(2).strip()
            if k in cur.kv:
                if not isinstance(cur.kv[k], list):
                    cur.kv[k] = [cur.kv[k]]
                cur.kv[k].append(v)
            else:
                cur.kv[k] = v
        else:
            cur.items.append(body.strip())
    return root


def load_def(path, keep_comments=False):
    return parse_def(read_text(path), keep_comments)


# ---------------------------------------------------------------------------
# Value helpers
# ---------------------------------------------------------------------------

RES = OrderedDict([
    ("g", "gold"), ("f", "food"), ("s", "workers"), ("a", "piety"),
    ("w", "books"), ("m", "fame"),
])


def num(v):
    """Convert '10', '-3', '1.5', '100%' to numbers; leave other strings."""
    if v is None:
        return None
    if isinstance(v, list):
        return [num(x) for x in v]
    s = str(v).strip()
    if re.fullmatch(r"[+-]?\d+", s):
        return int(s)
    if re.fullmatch(r"[+-]?\d*\.\d+", s):
        return float(s)
    return s


def nums(v):
    """'1, 2, 3' -> [1, 2, 3]."""
    if v is None:
        return None
    if isinstance(v, list):
        v = ",".join(v)
    parts = [p.strip() for p in re.split(r"[,\s]+", str(v).strip()) if p.strip()]
    return [num(p) for p in parts]


def res_amounts(v):
    """'200s, 300g' or '50g 20f' -> {'workers': 200, 'gold': 300}."""
    out = OrderedDict()
    if not v:
        return out
    if isinstance(v, list):
        v = ",".join(v)
    for amt, letter in re.findall(r"([+-]?\d+)\s*([a-zA-Z])", str(v)):
        key = RES.get(letter.lower(), "res_" + letter)
        out[key] = out.get(key, 0) + int(amt)
    return out


def split_list(v):
    if v is None:
        return []
    if isinstance(v, list):
        v = ",".join(v)
    return [p.strip() for p in str(v).split(",") if p.strip()]


def rel(path, base):
    return os.path.relpath(path, base).replace(os.sep, "/")


# ---------------------------------------------------------------------------
# Texts (string tables)
# ---------------------------------------------------------------------------


class Texts(object):
    """String tables.  Table name = file stem before ';' (lower case).

    Formats: .tsv (header row 'key base ...'), and [key] sections holding
    either '1 = text' or raw text lines.  Files are loaded in path order with
    folders ordered as in Texts/settings.ini [dirs] ('newsf' last); a later
    file overrides an earlier one for the same table/key (the override rule is
    an assumption, see README).
    """

    def __init__(self, texts_dir):
        self.tables = {}
        self.src = {}
        files = []
        for r, _d, fs in os.walk(texts_dir):
            for f in fs:
                if f.lower().endswith((".ini", ".txt", ".tsv", ".in2")):
                    files.append(os.path.join(r, f))
        # Texts/settings.ini [dirs] lists the string folders in load order
        # (newsf last); folders it does not list (e.g. 'online help') go first.
        order = []
        sp = os.path.join(texts_dir, "settings.ini")
        if os.path.exists(sp):
            d = parse_def(read_text(sp)).child("dirs")
            if d:
                order = [x.lower() for x in d.items]
        self.dir_order = order

        def key(p):
            top = os.path.relpath(p, texts_dir).split(os.sep)[0].lower()
            return (order.index(top) + 1 if top in order else 0, p.lower())
        files.sort(key=key)
        self.base = texts_dir
        for p in files:
            stem = os.path.splitext(os.path.basename(p))[0]
            table = stem.split(";")[0].strip().lower()
            try:
                text = read_text(p)
            except Exception:
                continue
            if p.lower().endswith(".tsv"):
                self._load_tsv(table, text, p)
            else:
                self._load_ini(table, text, p)

    def _put(self, table, key, value, p):
        self.tables.setdefault(table, OrderedDict())[key.lower()] = value
        self.src[(table, key.lower())] = rel(p, os.path.dirname(self.base))

    def _load_tsv(self, table, text, p):
        rows = list(csv.reader(io.StringIO(text), delimiter="\t"))
        if not rows:
            return
        header = [h.strip() for h in rows[0]]
        for r in rows[1:]:
            if not r or not r[0].strip():
                continue
            rec = OrderedDict((header[i] if i < len(header) else "c%d" % i, c)
                              for i, c in enumerate(r))
            self._put(table, r[0].strip(), rec.get("base", rec), p)

    def _load_ini(self, table, text, p):
        cur = None
        buf = []

        def flush():
            if cur is None:
                return
            val = None
            for k, v in buf:
                if k == "1":
                    val = v
                    break
            if val is None:
                raw = [v for k, v in buf if k is None]
                if raw:
                    val = " ".join(raw)
            if val is not None:
                self._put(table, cur, val, p)

        for ln in text.split("\n"):
            s = ln.strip()
            if not s or s.startswith(";"):
                continue
            m = SECTION_RE.match(s)
            if m and m.group(1) != "/":
                flush()
                cur = m.group(2).strip()
                buf = []
                continue
            m = re.match(r"^(\d+)\s*=\s*(.*)$", s)
            if m:
                buf.append((m.group(1), m.group(2)))
            else:
                buf.append((None, s))
        flush()

    def get(self, table, key, default=None):
        t = self.tables.get(table.lower())
        if not t:
            return default
        v = t.get(key.lower())
        if v is None:
            return default
        if isinstance(v, dict):
            return v.get("base") or default
        return v

    def ref(self, reference):
        """'units;militia' -> text."""
        if not reference or ";" not in reference:
            return None
        table, key = reference.split(";", 1)
        return self.get(table, key)

    def source(self, table, key):
        return self.src.get((table.lower(), key.lower()))


def clean_markup(s):
    """Strip in-game colour/format codes (%4text%, @@ line breaks, &)."""
    if s is None:
        return None
    s = s.replace("@@", " / ")
    s = re.sub(r"%(\d)", "", s)
    s = s.replace("%%", "%")
    s = re.sub(r"(?<![\d])%(?![\d])", "", s)
    return re.sub(r"\s+", " ", s).strip()


# ---------------------------------------------------------------------------
# Section extractors
# ---------------------------------------------------------------------------


def flat_constants(root):
    out = OrderedDict()
    for c in [root] + root.children:
        for k, v in c.kv.items():
            out[k] = num(v)
    return out


def castle_level_map(path):
    """Map each [section] of buildings.in2 / townlevels.in2 to its
    ';castle Level N' comment block."""
    level = None
    out = {}
    for ln in read_text(path).split("\n"):
        m = re.match(r"^\s*;\s*castle\s+level\s+(\d+)", ln, re.I)
        if m:
            level = int(m.group(1))
            continue
        m = SECTION_RE.match(ln.strip())
        if m and m.group(1) != "/" and level is not None:
            out[m.group(2).strip()] = level
    return out


BONUS_KEYS = OrderedDict([
    ("base_bonus", "town"), ("zones_bonus", "all_rural_areas"),
    ("villages_bonus", "villages"), ("farms_bonus", "farms"),
    ("monasteries_bonus", "monasteries"), ("harbours_bonus", "coastal_villages"),
])


def build_buildings(D, T, base):
    path = os.path.join(D, "economy", "buildings.in2")
    root = load_def(path)
    levels = castle_level_map(path)
    assets = [c.name for c in load_def(os.path.join(D, "economy", "assets.in2")).children
              if c.name != "format"]
    goods = [c.name for c in load_def(os.path.join(D, "economy", "valuables.in2")).children
             if c.name != "format"]
    units_req = load_def(os.path.join(D, "economy", "units.in2"))
    out = []
    ids = [c.name for c in root.children if c.name != "format"]
    for c in root.children:
        if c.name == "format":
            continue
        req = split_list(c.get("req"))
        rec = OrderedDict()
        rec["id"] = c.name
        rec["name"] = T.get("buildings", c.name)
        rec["description"] = clean_markup(T.get("buildings", c.name + "_desc"))
        rec["castle_level"] = levels.get(c.name)
        rec["cost"] = res_amounts(c.get("cost"))
        rec["requires_buildings"] = [r for r in req if r in ids]
        rec["requires_feature"] = [r for r in req if r in assets]
        rec["requires_good"] = [r for r in req if r in goods]
        rec["requires_unknown"] = [r for r in req if r not in ids and r not in assets
                                   and r not in goods]
        rec["upgrade_of"] = c.get("override")
        rec["religion"] = split_list(c.get("relreq")) or None
        rec["produces_good"] = c.get("produce")
        bon = OrderedDict()
        for k, where in BONUS_KEYS.items():
            v = c.get(k)
            if v is None:
                # BALANCE file spelling variants are not used here
                continue
            bon[where] = res_amounts(v)
        rec["bonus"] = bon
        for k, nk in (("happiness", "happiness"), ("foodstoragebonus", "food_storage"),
                      ("siegedefencebonus", "siege_defence"), ("attritionbonus", "siege_attrition")):
            if c.get(k) is not None:
                rec[nk] = num(c.get(k))
        if c.get("group") is not None:
            rec["ui_group"] = num(c.get("group"))
        if c.get("index") is not None:
            rec["ui_index"] = num(c.get("index"))
        rec["unknown_keys"] = {k: v for k, v in c.kv.items() if k not in (
            "req", "cost", "override", "relreq", "produce", "happiness", "foodstoragebonus",
            "siegedefencebonus", "attritionbonus", "group", "index") and k not in BONUS_KEYS}
        if not rec["unknown_keys"]:
            del rec["unknown_keys"]
        rec["_source"] = "Defs/economy/buildings.in2 [%s]" % c.name
        out.append(rec)
    by_id = {b["id"]: b for b in out}
    for b in out:
        b["allows"] = [o["id"] for o in out if b["id"] in o["requires_buildings"]]
        b["upgrades_to"] = [o["id"] for o in out if o["upgrade_of"] == b["id"]]
        b["unlocks_units"] = [u.name for u in units_req.children
                              if b["id"] in split_list(u.get("req"))]
    # town levels
    tpath = os.path.join(D, "economy", "townlevels.in2")
    tl = load_def(tpath)
    tlevels = castle_level_map(tpath)
    towns = []
    for c in tl.children:
        if c.name == "format":
            continue
        towns.append(OrderedDict([
            ("id", c.name),
            ("name", T.get("townlevels", c.name)),
            ("castle_level", tlevels.get(c.name)),
            ("cost", res_amounts(c.get("cost"))),
            ("requires", c.get("req")),
            ("town_bonus", res_amounts(c.get("base_bonus"))),
            ("food_storage", num(c.get("foodstoragebonus"))),
            ("_source", "Defs/economy/townlevels.in2 [%s]" % c.name),
        ]))
    # town templates (AI / map start presets)
    tt = load_def(os.path.join(D, "economy", "town templates.ini"))
    templates = OrderedDict()
    for c in tt.children:
        templates[c.name] = OrderedDict((k, v) for k, v in c.kv.items())
    # AI build lists
    ai = load_def(os.path.join(D, "economy", "ai_build.in2"))
    ai_lists = OrderedDict()
    for c in ai.children:
        ai_lists[c.name] = OrderedDict((k, split_list(v)) for k, v in c.kv.items())
    # legacy "manufactures" design (tm.in2) - not referenced by Texts
    tm_path = os.path.join(D, "economy", "tm.in2")
    tm = []
    if os.path.exists(tm_path):
        for c in load_def(tm_path).children:
            if c.name == "format":
                continue
            tm.append(OrderedDict([("id", c.name), ("requires", split_list(c.get("req"))),
                                   ("produces", c.get("produce"))]))
    # differences vs the BALANCE copy
    bal_path = os.path.join(D, "economy", "BALANCE 1 - ask Veso.in2")
    bal_note = None
    if os.path.exists(bal_path):
        bal = load_def(bal_path)
        bal_ids = [c.name for c in bal.children if c.name != "format"]
        bal_note = OrderedDict([
            ("file", "Defs/economy/BALANCE 1 - ask Veso.in2"),
            ("missing_vs_buildings_in2", [i for i in ids if i not in bal_ids]),
            ("note", "Older copy of buildings.in2; differs only by key spellings "
                     "(harbor_bonus/harbors_bonus) and lacks [grand mosque]."),
        ])
    return OrderedDict([
        ("_resource_letters", RES),
        ("buildings", out),
        ("town_levels", towns),
        ("town_templates", templates),
        ("town_templates_source", "Defs/economy/town templates.ini"),
        ("ai_build_lists", ai_lists),
        ("ai_build_lists_source", "Defs/economy/ai_build.in2"),
        ("legacy_manufactures_tm_in2", tm),
        ("balance_copy", bal_note),
    ])


# ---------------------------------------------------------------------------
# Units
# ---------------------------------------------------------------------------

UNITS_TXT_COLS = [
    "id", "hp", "defence", "ctk_melee", "ctk_ranged", "dmg_melee", "dmg_ranged",
    "attrition", "squad_size", "gold", "food", "exp_cost", "mp_cost", "range",
    "walk_speed", "run_speed", "stamina", "morale", "require", "engineering_level",
    "special", "voice",
]

UNIT_FLAG_KEYS = ["class", "walk_speed", "capture", "canattack", "attackable", "mounted",
                  "groundonly", "nomorale", "nocommand", "noselect", "noplace", "hashealth",
                  "archer", "spear", "siege", "minrange", "maxrange", "maxforce",
                  "shootdispersion", "projectileid", "fire_projectileid", "battle_form",
                  "battle_pos", "kill_with_map", "min_projectiles", "max_projectiles",
                  "spawn"]

# economy/units.in2 and army_units.in2 use a few different ids
UNIT_ALIASES = {
    "steppe horseman": "steppe cavalry",
    "sipahi": "spahia",
    "pronoi cavalry": "pronoi",
    "catapult_siege": "catapult",
}


def build_units(D, T, M):
    udir = os.path.join(D, "Units", "Military")
    # 1. design table
    table_path = os.path.join(udir, "Units.txt")
    rows = list(csv.reader(io.StringIO(read_text(table_path)), delimiter="\t"))
    header = rows[0]
    stats = OrderedDict()
    for r in rows[1:]:
        if not r or not r[0].strip():
            continue
        rec = OrderedDict()
        for i, col in enumerate(UNITS_TXT_COLS):
            v = r[i].strip() if i < len(r) else ""
            if col in ("require",):
                rec[col] = split_list(v)
            elif col in ("attrition", "range"):
                rec[col] = nums(v) if v else None
            elif col in ("id", "special", "voice"):
                rec[col] = v or None
            else:
                rec[col] = num(v) if v != "" else None
        stats[rec["id"]] = rec
    # 2. army_units.in2 slots
    au = load_def(os.path.join(udir, "army_units.in2"))
    slots = OrderedDict()
    for c in au.children:
        tid = c.get("typeid")
        if not tid:
            continue
        slots[tid] = OrderedDict([
            ("slot", c.name),
            ("label", c.get("label")),
            ("def_id", c.get("def_id")),
            ("choices", [v for k, v in c.kv.items() if k.startswith("choice_")]),
            ("add", num(c.get("add"))),
            ("cost", res_amounts(c.get("cost"))),
            ("require_category", c.get("require")),
            ("list_in_ui", num(c.get("ListInUI"))),
        ])
    # 3. economy/units.in2 building requirements
    ur = load_def(os.path.join(D, "economy", "units.in2"))
    reqs = OrderedDict((c.name, split_list(c.get("req"))) for c in ur.children)
    # 4. .unit files
    flags = OrderedDict()
    for f in sorted(os.listdir(udir)):
        if not f.endswith(".unit"):
            continue
        n = load_def(os.path.join(udir, f))
        obj = n.child("object") or n
        uid = obj.get("id")
        rec = OrderedDict([("file", "Defs/Units/Military/" + f)])
        for k in UNIT_FLAG_KEYS:
            if obj.get(k) is not None:
                rec[k] = num(obj.get(k))
        rec["name_ref"] = obj.get("name")
        flags[uid] = rec
    # 5. bonuses.ini
    bon = load_def(os.path.join(udir, "bonuses.ini"))
    groups = OrderedDict()
    bonuses = []
    for c in bon.children:
        if c.name == "groups":
            groups = OrderedDict((k, v) for k, v in c.kv.items())
        elif c.name == "dump":
            continue
        else:
            for k, v in c.kv.items():
                m = re.match(r"([+-]?\d+)\s*([a-z])", v)
                bonuses.append(OrderedDict([
                    ("attacker_group", c.name), ("target_group", k),
                    ("percent", int(m.group(1)) if m else v),
                    ("kind", {"m": "melee", "r": "ranged"}.get(m.group(2), m.group(2)) if m else None),
                    ("_source", "Defs/Units/Military/bonuses.ini [%s]" % c.name),
                ]))
    # 6. MP groups
    mp = OrderedDict()
    for fn in ("mp_metagroups.ini", "mp_metagroupsdemo.ini"):
        p = os.path.join(udir, fn)
        if os.path.exists(p):
            g = load_def(p).child("groups")
            if g:
                mp[fn] = OrderedDict((k, split_list(v)) for k, v in g.kv.items())
    # 7. TrainUnits (cultural units per kingdom / province)
    train = build_train_units(M)
    culture_units = {}
    for name, rec in train["kingdom_cultures"].items():
        for u in rec["units"]:
            culture_units.setdefault(u, []).append("kingdom culture '%s'" % name)
    for name, rec in train["province_cultures"].items():
        for u in rec["units"]:
            culture_units.setdefault(u, []).append("province culture '%s'" % name)
    # merge
    all_ids = list(stats.keys())
    for k in list(slots.keys()) + list(flags.keys()):
        kk = UNIT_ALIASES.get(k, k)
        if kk not in all_ids and kk not in ("army", "squad", "test_unit", "prisoner", "wagon",
                                            "towerunit", "reserved", "reserved1", "nobletent"):
            all_ids.append(kk)
    units = []
    for uid in all_ids:
        rec = OrderedDict()
        rec["id"] = uid
        nm = T.get("units", uid)
        rec["name_units_table"] = nm
        hn = T.get("ui_help", uid)
        rec["name"] = hn if hn else (nm if nm and nm != "BUG" else None)
        rec["description"] = clean_markup(T.get("ui_help", uid + "_d") or T.get("units", uid + "_d"))
        rec["design_table"] = stats.get(uid)
        slot = slots.get(uid) or next((v for k, v in slots.items()
                                       if UNIT_ALIASES.get(k) == uid), None)
        rec["army_units_in2"] = slot
        req = reqs.get(uid)
        req_key = uid
        if req is None:
            for k, v in reqs.items():
                if UNIT_ALIASES.get(k) == uid:
                    req, req_key = v, k
        rec["economy_units_in2_req"] = req
        if req is not None and req_key != uid:
            rec["economy_units_in2_id"] = req_key
        fl = flags.get(uid)
        if fl is None:
            fl = next((v for k, v in flags.items() if UNIT_ALIASES.get(k) == uid), None)
        rec["unit_file"] = fl
        rec["culture_lists"] = sorted(set(culture_units.get(uid, [])))
        rec["mp_groups"] = [g for fn, gg in mp.items() for g, lst in gg.items() if uid in lst]
        src = []
        if stats.get(uid):
            src.append("Defs/Units/Military/Units.txt")
        if slot:
            src.append("Defs/Units/Military/army_units.in2 [%s]" % slot["slot"])
        if req is not None:
            src.append("Defs/economy/units.in2 [%s]" % req_key)
        if fl:
            src.append(fl["file"])
        rec["_source"] = src
        units.append(rec)
    for name in reqs:
        if name not in all_ids and UNIT_ALIASES.get(name) not in all_ids:
            units.append(OrderedDict([("id", name), ("name", T.get("units", name)),
                                      ("economy_units_in2_req", reqs[name]),
                                      ("note", "only in Defs/economy/units.in2"),
                                      ("_source", ["Defs/economy/units.in2 [%s]" % name])]))
    return OrderedDict([
        ("_units_txt_header", header),
        ("_units_txt_columns", UNITS_TXT_COLS),
        ("units", units),
        ("unit_groups", groups),
        ("bonuses", bonuses),
        ("mp_groups", mp),
        ("train_units", train),
    ])


def build_train_units(M):
    p = os.path.join(M, "Europe", "map", "TrainUnits.txt")
    out = OrderedDict([("_source", "Maps/Europe/map/TrainUnits.txt"),
                       ("kingdom_cultures", OrderedDict()),
                       ("province_cultures", OrderedDict()),
                       ("kingdoms", OrderedDict()), ("provinces", OrderedDict())])
    if not os.path.exists(p):
        return out
    rows = list(csv.reader(io.StringIO(read_text(p)), delimiter="\t"))
    mode = None
    for r in rows[1:]:
        r = [c.strip().strip('"') for c in r] + [""] * 16
        if r[3] == "KINGDOMS":
            mode = "kc"
            continue
        if r[3] == "REALMS":
            mode = "rc"
            continue
        if not any(r):
            continue

        def units_of(cells):
            return [c for c in cells if c and c != "n/a"]
        if r[1] and mode in ("rc", "kc", "k"):
            mode = "k"
        if r[2] and mode in ("k", "rc", "r"):
            mode = "r"
        if mode == "kc" and r[3]:
            out["kingdom_cultures"][r[3]] = OrderedDict([("units", units_of(r[4:12]))])
        elif mode == "rc" and r[3]:
            out["province_cultures"][r[3]] = OrderedDict([("units", units_of(r[4:12]))])
        elif mode == "k" and r[1]:
            out["kingdoms"][r[1]] = OrderedDict([
                ("culture", r[3]), ("extra_units", units_of(r[4:12])),
                ("row_tag", r[0] or None),
                ("periods", OrderedDict([("800", r[12]), ("1000", r[13]), ("1200", r[14])]))])
        elif mode == "r" and r[2]:
            out["provinces"][r[2]] = OrderedDict([
                ("culture", r[3]), ("extra_units", units_of(r[4:12])),
                ("row_tag", r[0] or None),
                ("owner_by_period", OrderedDict([("800", r[12] or None), ("1000", r[13] or None),
                                                 ("1200", r[14] or None)]))])
    return out


# ---------------------------------------------------------------------------
# Goods, advantages
# ---------------------------------------------------------------------------


def build_goods_and_advantages(D, T, buildings):
    econ = os.path.join(D, "economy")
    val = load_def(os.path.join(econ, "valuables.in2"))
    exo = load_def(os.path.join(econ, "exotics.in2"))
    ass = load_def(os.path.join(econ, "assets.in2"))
    adv = load_def(os.path.join(econ, "advantages.in2"), keep_comments=True)
    producers = {}
    for b in buildings["buildings"]:
        if b.get("produces_good"):
            producers.setdefault(b["produces_good"], []).append(b["id"])
    used_by = {}
    for c in adv.children:
        if c.name == "format":
            continue
        for g in split_list(c.get("req")):
            used_by.setdefault(g, []).append(c.name)
    goods = []
    for c in val.children:
        if c.name == "format":
            continue
        goods.append(OrderedDict([
            ("id", c.name), ("name", T.get("valuables", c.name)),
            ("description", clean_markup(T.get("valuablesdesc", c.name + "_desc"))),
            ("produced_by", producers.get(c.name, [])),
            ("used_by_advantages", used_by.get(c.name, [])),
            ("_source", "Defs/economy/valuables.in2 [%s]" % c.name)]))
    exotics = []
    for c in exo.children:
        if c.name == "format":
            continue
        exotics.append(OrderedDict([
            ("id", c.name), ("name", T.get("exotics", c.name)),
            ("description", clean_markup(T.get("exoticsdesc", c.name + "_desc"))),
            ("cost", res_amounts(c.get("cost"))), ("import_time_ms", num(c.get("importtime"))),
            ("requires", split_list(c.get("req"))),
            ("used_by_advantages", used_by.get(c.name, [])),
            ("_source", "Defs/economy/exotics.in2 [%s]" % c.name)]))
    feats = []
    for c in ass.children:
        if c.name == "format":
            continue
        feats.append(OrderedDict([
            ("id", c.name), ("name", T.get("assets", c.name)),
            ("description", clean_markup(T.get("assets", c.name + "_desc"))),
            ("enables_buildings", [b["id"] for b in buildings["buildings"]
                                   if c.name in b["requires_feature"]]),
            ("_source", "Defs/economy/assets.in2 [%s]" % c.name)]))
    advs = []
    for c in adv.children:
        if c.name == "format":
            continue
        advs.append(OrderedDict([
            ("id", c.name), ("name", T.get("advantages", c.name)),
            ("description", clean_markup(T.get("advantages", c.name + "_desc"))),
            ("requires", split_list(c.get("req"))),
            ("params", nums(c.get("params"))),
            ("designer_comment", " ".join(x.lstrip("; ") for x in c.comments_before) or None),
            ("_source", "Defs/economy/advantages.in2 [%s]" % c.name)]))
    # inline comments sit after the section header: re-read them
    text = read_text(os.path.join(econ, "advantages.in2"))
    for a in advs:
        m = re.search(r"\[" + re.escape(a["id"]) + r"\]\s*\n(.*?)(?=\n\[|\Z)", text, re.S)
        if m:
            com = [ln.strip().lstrip(";").strip() for ln in m.group(1).split("\n")
                   if ln.strip().startswith(";")]
            a["designer_comment"] = " | ".join(com) or None
    # legacy design in Defs/Misc (names not present in Texts)
    legacy = OrderedDict()
    for fn in ("advantages.in2", "valuables.in2", "exotics.in2", "assets.in2"):
        p = os.path.join(D, "Misc", fn)
        if not os.path.exists(p):
            continue
        n = load_def(p)
        lst = []
        for c in n.children:
            if c.name == "format":
                continue
            rec = OrderedDict([("id", c.name)])
            for k, v in c.kv.items():
                rec[k] = nums(v) if k == "params" else (split_list(v) if k == "req" else num(v))
            lst.append(rec)
        legacy["Defs/Misc/" + fn] = lst
    return (OrderedDict([("goods", goods), ("exotics", exotics), ("province_features", feats),
                         ("legacy_misc_design", OrderedDict((k, v) for k, v in legacy.items()
                                                            if "advantages" not in k))]),
            OrderedDict([("advantages", advs),
                         ("legacy_misc_advantages", legacy.get("Defs/Misc/advantages.in2"))]))


# ---------------------------------------------------------------------------
# Knights, skills, spies
# ---------------------------------------------------------------------------


def build_skills(D, T, M):
    K = os.path.join(D, "Knights")
    sk = load_def(os.path.join(K, "skills.in2"), keep_comments=True)
    text = read_text(os.path.join(K, "skills.in2"))
    marshal = []
    common = None
    for c in sk.children:
        if c.name == "common":
            common = OrderedDict((k, nums(v)) for k, v in c.kv.items())
            continue
        m = re.search(r"\[" + re.escape(c.name) + r"\]\s*\n(.*?)(?=\n\[|\Z)", text, re.S)
        com = []
        if m:
            com = [ln.strip().lstrip(";").strip() for ln in m.group(1).split("\n")
                   if ln.strip().startswith(";")]
        marshal.append(OrderedDict([
            ("id", c.name), ("name", T.get("skills", c.name)),
            ("params", nums(c.get("params"))),
            ("tooltip_template", clean_markup(T.get("skillsdescr", c.name))),
            ("designer_comment", " | ".join(com) or None),
            ("_source", "Defs/Knights/skills.in2 [%s]" % c.name)]))
    ks = load_def(os.path.join(K, "kingskills.in2"))
    king = []
    for i, c in enumerate(ks.children, 1):
        king.append(OrderedDict([
            ("id", c.name), ("name", T.get("king_info", "ks_%d" % i)),
            ("params", nums(c.get("params"))), ("_source", "Defs/Knights/kingskills.in2 [%s]" % c.name)]))
    edu = load_def(os.path.join(K, "educatecosts.in2")).child("costs")
    educ = OrderedDict((k, nums(v)) for k, v in edu.kv.items()) if edu else None
    perks = []
    pp = os.path.join(D, "Misc", "perks.in2")
    if os.path.exists(pp):
        for c in load_def(pp).children:
            rec = OrderedDict([("id", c.name)])
            for k, v in c.kv.items():
                rec[k] = num(v)
            perks.append(rec)
    pers = []
    for c in load_def(os.path.join(D, "Misc", "personalities.in2")).children:
        rec = OrderedDict([("id", c.name)])
        for k, v in c.kv.items():
            rec[k] = num(v)
        pers.append(rec)
    menu = load_def(os.path.join(K, "menu.in2"))
    menus = OrderedDict((c.name, list(c.items)) for c in menu.children)
    # royal families per kingdom/period (start skills)
    fam = OrderedDict()
    kdir = os.path.join(M, "Europe", "kings")
    if os.path.isdir(kdir):
        for f in sorted(os.listdir(kdir)):
            if not f.endswith(".txt"):
                continue
            stem = f[:-4]
            kname, _, period = stem.partition(";")
            n = load_def(os.path.join(kdir, f))
            members = []
            for c in n.children:
                members.append(OrderedDict([("role", c.name)] + [(k, v) for k, v in c.kv.items()]))
            fam.setdefault(period or "?", OrderedDict())[kname] = members
    return OrderedDict([
        ("common", common), ("common_source", "Defs/Knights/skills.in2 [common]"),
        ("marshal_skills", marshal), ("king_skills", king),
        ("education_costs_books", educ), ("education_source", "Defs/Knights/educatecosts.in2 [costs]"),
        ("king_personality_names", T.tables.get("pers")),
        ("legacy_perks_misc", perks), ("ai_personalities", pers),
        ("ai_personalities_source", "Defs/Misc/personalities.in2"),
        ("knight_menus", menus), ("knight_menus_source", "Defs/Knights/menu.in2"),
        ("royal_families_by_period", fam),
        ("royal_families_source", "Maps/Europe/kings/<kingdom>;<period>.txt"),
    ])


def build_spies(D, T):
    K = os.path.join(D, "Knights")
    path = os.path.join(K, "spies.ini")
    text = read_text(path)
    n = parse_def(text)
    menu = load_def(os.path.join(K, "menu.in2"))
    acts = []
    for c in n.children:
        m = re.search(r"\[" + re.escape(c.name) + r"\]\s*\n(.*?)(?=\n\[|\Z)", text, re.S)
        com = []
        if m:
            com = [ln.strip().lstrip(";").strip() for ln in m.group(1).split("\n")
                   if ln.strip().startswith(";") and ln.strip().strip(";").strip()]
            # drop the banner of the next section (e.g. '; HAND TOWN KEYS')
            com = [x for x in com if not re.fullmatch(r"[A-Z ]+", x)]
        rec = OrderedDict([("id", c.name)])
        for k, v in c.kv.items():
            rec[k] = num(v)
        rec["name"] = T.get("ui_help", c.name)
        rec["tooltip"] = clean_markup(T.get("ui_help", c.name + "_d"))
        rec["available_when_spy_is"] = [m.name[4:] for m in menu.children
                                         if m.name.startswith("spy_") and c.name in m.items]
        rec["formula_comments"] = com
        rec["texts_file_exists"] = c.name.lower() in T.tables
        rec["_source"] = "Defs/Knights/spies.ini [%s]" % c.name
        acts.append(rec)
    legacy = []
    sdir = os.path.join(D, "Spies")
    if os.path.isdir(sdir):
        for f in sorted(os.listdir(sdir)):
            nn = load_def(os.path.join(sdir, f))
            for c in nn.children:
                rec = OrderedDict([("file", f), ("section", c.name)])
                for k, v in c.kv.items():
                    rec[k] = nums(v) if k in ("prob", "interval", "amount", "gold_chance") else num(v)
                legacy.append(rec)
    return OrderedDict([("actions", acts), ("legacy_defs_spies", legacy)])


# ---------------------------------------------------------------------------
# Other systems
# ---------------------------------------------------------------------------


def build_constants(D, base):
    out = OrderedDict()
    p = os.path.join(D, "Misc", "econst.in2")
    out["econst"] = OrderedDict([("_source", "Defs/Misc/econst.in2 [constants]")])
    out["econst"].update(flat_constants(load_def(p)))
    p = os.path.join(D, "Misc", "relation.ini")
    out["relation_ini"] = OrderedDict([("_source", "Defs/Misc/relation.ini [constants]")])
    if os.path.exists(p):
        out["relation_ini"].update(flat_constants(load_def(p)))
    else:
        # the retail 1.05 packs no longer ship relation.ini (econst.in2 is the live copy)
        out["relation_ini"]["_absent"] = True
    inf = load_def(os.path.join(D, "Misc", "inflation.in2"))
    out["inflation"] = OrderedDict([
        ("_source", "Defs/Misc/inflation.in2"),
        ("caps_income_to_target_treasury", [[num(k), num(v)] for k, v in inf.child("caps").kv.items()]),
        ("inflation_pct_of_cap_to_inflation_pct",
         [[num(k), num(v)] for k, v in inf.child("inflation").kv.items()]),
    ])
    for key, rp in (("globals", "globals.in2"), ("difficulty", "difficulty.in2")):
        n = load_def(os.path.join(D, rp))
        out[key] = OrderedDict([("_source", "Defs/" + rp)])
        for c in n.children:
            out[key][c.name] = OrderedDict((k, nums(v) if "," in v else num(v)) for k, v in c.kv.items())
    defs = load_def(os.path.join(D, "defs.in2"))
    out["defs_in2_file_globs"] = defs.child("files").items if defs.child("files") else []
    mo = load_def(os.path.join(D, "Misc", "morale.in2"))
    out["morale"] = OrderedDict([("_source", "Defs/Misc/morale.in2")])
    for c in mo.children:
        out["morale"][c.name] = OrderedDict((k, num(v)) for k, v in c.kv.items())
    for fn in ("morale.csv", "-morale.csv"):
        p = os.path.join(D, "Misc", fn)
        if os.path.exists(p):
            rows = list(csv.DictReader(io.StringIO(read_text(p))))
            out["morale_events_" + ("live" if fn == "morale.csv" else "alt_dash_file")] = OrderedDict([
                ("_source", "Defs/Misc/" + fn),
                ("rows", [OrderedDict((k, num(v) if v != "" else None) for k, v in r.items()) for r in rows])])
    ui = load_def(os.path.join(D, "Misc", "uiconst.in2"))
    out["uiconst"] = flat_constants(ui)
    g = load_def(os.path.join(D, "Spies", "general.in2")) if os.path.exists(os.path.join(D, "Spies", "general.in2")) else None
    if g:
        out["spies_general_legacy"] = OrderedDict((k, nums(v)) for c in g.children for k, v in c.kv.items())
    return out


def build_happiness_rebels(D, T):
    h = load_def(os.path.join(D, "Happiness", "hconst.in2"))
    r = load_def(os.path.join(D, "Rebels", "rconst.in2"))
    hc = h.child("constants")
    text = read_text(os.path.join(D, "Happiness", "hconst.in2"))
    obsolete_at = text.find("----------------------obsolete")
    live, obsolete = OrderedDict(), OrderedDict()
    # split by position of the 'obsolete' marker
    seen_obsolete = False
    for ln in text.split("\n"):
        if "obsolete" in ln and ln.strip().startswith(";"):
            seen_obsolete = True
        body, _ = strip_comment(ln)
        m = KV_RE.match(body) if body.strip() and not SECTION_RE.match(body.strip()) else None
        if m:
            (obsolete if seen_obsolete else live)[m.group(1).strip()] = num(m.group(2).strip())
    factor_names = OrderedDict()
    tab = T.tables.get("happiness") or {}
    for k, v in tab.items():
        if k.startswith("wndtxt0") and not k.endswith("_desc"):
            factor_names[k] = v
        if k.startswith("parenttxt") and not k.endswith("_desc"):
            factor_names[k] = v
    return OrderedDict([
        ("happiness_live", live), ("happiness_obsolete_block", obsolete),
        ("happiness_source", "Defs/Happiness/hconst.in2 [constants] (keys after the "
                             "';----obsolete' comment are listed separately)"),
        ("happiness_factor_names", factor_names),
        ("happiness_factor_names_source", "Texts/economy/happiness.ini"),
        ("rebels", flat_constants(r.child("constants") or r)),
        ("rebels_source", "Defs/Rebels/rconst.in2 [constants]"),
    ])


def build_religion(D, T):
    m = load_def(os.path.join(D, "religion", "modifiers.in2"))
    mods = OrderedDict()
    for c in m.children:
        if c.name in ("format", "wv_icons"):
            continue
        p = nums(c.get("params"))
        mods[c.name] = OrderedDict([
            ("name", T.get("relig", c.name)),
            ("gold_pct", p[0]), ("books_pct", p[1]), ("piety_pct", p[2]), ("morale", p[3]),
            ("_source", "Defs/religion/modifiers.in2 [%s]" % c.name)])
    mir = []
    p = os.path.join(D, "Misc", "religion.in2")
    if os.path.exists(p):
        for c in load_def(p).children:
            if c.name == "format":
                continue
            rec = OrderedDict([("id", c.name)])
            for k, v in c.kv.items():
                rec[k] = nums(v) if k == "params" else (res_amounts(v) if k == "cost" else num(v))
            rec["text_found"] = T.get("miracles", c.name) is not None
            mir.append(rec)
    popes = load_def(os.path.join(D, "Knights", "popes.ini")).child("names")
    return OrderedDict([("modifiers", mods), ("legacy_miracles_misc_religion_in2", mir),
                        ("pope_names", popes.items if popes else []),
                        ("pope_names_source", "Defs/Knights/popes.ini")])


def build_diplomacy(D, T):
    c = load_def(os.path.join(D, "Misc", "claim.in2"))
    return OrderedDict([("claims", c.to_dict()), ("claims_source", "Defs/Misc/claim.in2")])


def build_quests(D):
    Q = os.path.join(D, "Quests")
    qi = load_def(os.path.join(Q, "questinfo.ini"))
    quests = OrderedDict()
    for c in qi.children:
        quests[c.name] = OrderedDict((k, num(v)) for k, v in c.kv.items())
    unite = []
    for f in sorted(os.listdir(Q)):
        if not f.startswith("unite_"):
            continue
        n = load_def(os.path.join(Q, f))
        rec = OrderedDict([("file", "Defs/Quests/" + f)])
        info = n.child("info")
        cond = n.child("conditions")
        ans = n.child("answer_1")
        rec["info"] = OrderedDict((k, split_list(v) if "," in v else v) for k, v in info.kv.items()) if info else None
        rec["conditions"] = OrderedDict((k, split_list(v)) for k, v in cond.kv.items()) if cond else None
        if ans:
            a = OrderedDict()
            for k, v in ans.kv.items():
                a[k] = split_list(v) if k == "join_realms" else num(v)
            for ch in ans.children:
                a[ch.name] = OrderedDict((k, num(v)) for k, v in ch.kv.items())
            rec["reward"] = a
        unite.append(rec)
    return OrderedDict([("quest_timers", quests), ("quest_timers_source", "Defs/Quests/questinfo.ini"),
                        ("unite_events", unite)])


# ---------------------------------------------------------------------------
# Map
# ---------------------------------------------------------------------------

RELIGION_IDS = {0: "orthodox", 1: "catholic", 2: "muslim", 3: "pagan"}


def build_map(M, T):
    E = os.path.join(M, "Europe", "map")
    realms_root = load_def(os.path.join(E, "realms.ini"))
    realms = OrderedDict()
    for c in realms_root.children:
        if not c.name.isdigit():
            continue
        rid = int(c.name)
        if c.get("name") is None:
            continue
        castle = c.child("castle")
        squads = []
        if castle and castle.child("army"):
            for sq in castle.child("army").children:
                squads.append(OrderedDict((k, num(v)) for k, v in sq.kv.items()))
        realms[rid] = OrderedDict([
            ("id", rid), ("name", c.get("name")),
            ("display_name", T.get("eu_realms", c.get("name"))),
            ("castle_type", c.get("castle_type")),
            ("castle_level", num(castle.get("level")) if castle else None),
            ("start_garrison_squads", squads),
            ("surface", num(c.get("surface"))), ("population", num(c.get("population"))),
        ])
    towns = load_def(os.path.join(E, "towns.ini")).child("names")
    tnames = OrderedDict((k, v) for k, v in towns.kv.items()) if towns else {}
    clim = load_def(os.path.join(E, "realms_climate.ini")).child("climate")
    relo = load_def(os.path.join(E, "realms_religion.ini")).child("religion")
    zones = load_def(os.path.join(E, "zones.ini"))
    zc = {}
    for c in zones.children:
        zid = c.get("id")
        r = num(c.get("realm"))
        if zid and isinstance(r, int) and r < 61440:
            kind = re.sub(r"_zone.*$", "", zid)
            zc.setdefault(r, Counter())[kind] += 1
    for rid, rec in realms.items():
        n = rec["name"]
        rec["town_name"] = tnames.get(n)
        rec["climate"] = clim.get(n) if clim else None
        rr = relo.get(n) if relo else None
        rec["religion_override"] = RELIGION_IDS.get(num(rr), rr) if rr is not None else None
        rec["rural_areas"] = OrderedDict(sorted(zc.get(rid, Counter()).items()))
        rec["_source"] = "Maps/Europe/map/realms.ini [%d]; zones.ini; towns.ini; realms_*.ini" % rid
    periods = OrderedDict()
    vass = load_def(os.path.join(E, "vassals.ini"))
    for per in ("800", "1000", "1200"):
        p = os.path.join(E, "kingdoms_%s.ini" % per)
        if not os.path.exists(p):
            continue
        root = load_def(p)
        ks = []
        rel_counts = Counter()
        special_rel = []
        for c in root.children:
            if c.name.isdigit():
                rl = [int(x) for x in re.split(r"[;,\s]+", c.get("realms", "")) if x.strip().isdigit()]
                relg = nums(c.get("religion"))
                ks.append(OrderedDict([
                    ("id", int(c.name)), ("name", c.get("name")),
                    ("display_name", T.get("eu_realms", c.get("name")) or T.get("eu_realms", c.get("name", "").title())),
                    ("capital_realm", num(c.get("capital"))),
                    ("capital_name", realms.get(num(c.get("capital")), {}).get("name")),
                    ("religion_raw", c.get("religion")),
                    ("religion", RELIGION_IDS.get(relg[0]) if relg else None),
                    ("fame", num(c.get("fame"))), ("human_flag", num(c.get("human"))),
                    ("realm_ids", rl),
                    ("realm_names", [realms.get(x, {}).get("name") for x in rl]),
                ]))
            elif re.fullmatch(r"\d+,\d+", c.name):
                st = c.get("state")
                rel_counts[(st, c.get("relation"), c.get("trade"))] += 1
                if st != "3":
                    special_rel.append(OrderedDict([("pair", c.name)] + list(c.kv.items())))
        kv = root.child("kingdoms")
        vs = vass.child("%s_vassal_of" % per)
        periods[per] = OrderedDict([
            ("_source", "Maps/Europe/map/kingdoms_%s.ini" % per),
            ("header", OrderedDict(kv.kv) if kv else None),
            ("kingdoms", ks),
            ("relations_state_relation_trade_counts",
             [[list(k), v] for k, v in rel_counts.most_common()]),
            ("relations_non_default", special_rel),
            ("vassals", OrderedDict(vs.kv) if vs else {}),
        ])
    labels = OrderedDict()
    for per, idx in (("800", 0), ("1000", 1), ("1200", 2)):
        labels[per] = OrderedDict([
            ("ui_name", T.get("ui_help", "euromapwnd_" + per)),
            ("ui_date", T.get("start_europe", "map_title_%d" % idx)),
        ])
    return OrderedDict([
        ("_note", "Internal period keys are 800/1000/1200; the UI calls them Early Medieval "
                  "(around 1000 AD), High Medieval (around 1200 AD) and Late Medieval "
                  "(around 1350 AD) (Texts/help/ui_help;11KingdomSelec.ini euromapwnd_*, "
                  "Texts/ui/start_europe.txt map_title_*). The demo is playable only with "
                  "Scotland or Bohemia in the High period (Texts/newsf/demo.ini), i.e. the "
                  "'1000' setup; all three setups ship in the data."),
        ("period_labels", labels),
        # demo-only facts; the retail build has no Texts/newsf/demo.ini
        ("demo_period_key", "1000" if T.source("demo", "playeurope_trailer") else None),
        ("demo_playable_kingdoms",
         ["Scotland", "Bohemia"] if T.source("demo", "playeurope_trailer") else None),
        ("realms", list(realms.values())),
        ("periods", periods),
        ("map_ini", OrderedDict(load_def(os.path.join(E, "map.ini")).child("map").kv)),
        ("difficulty_levels_ini", OrderedDict(load_def(os.path.join(E, "diff_levels.ini")).child("levels").kv)),
        ("devlevels", OrderedDict((c.name, OrderedDict((k, nums(v)) for k, v in c.kv.items()))
                                  for c in load_def(os.path.join(E, "devlevels.ini")).children)),
    ])


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def dump(obj, path):
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(obj, fh, ensure_ascii=False, indent=1)
        fh.write("\n")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("extracted", help="extracted demo folder holding Defs/, Texts/, Maps/")
    ap.add_argument("--out", default=None, help="output folder for JSON files")
    ap.add_argument("--encoding", default=None,
                    help="8-bit fallback encoding (default: cp1251 if Texts/settings.ini "
                         "says RUS, else cp1252)")
    a = ap.parse_args(argv)
    base = os.path.abspath(a.extracted)
    D = os.path.join(base, "Defs")
    Tdir = os.path.join(base, "Texts")
    M = os.path.join(base, "Maps")
    for p in (D, Tdir, M):
        if not os.path.isdir(p):
            sys.exit("missing folder: %s" % p)
    out = a.out or os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                                "docs", "data", "json")
    os.makedirs(out, exist_ok=True)
    global LEGACY_ENCODING
    LEGACY_ENCODING = a.encoding or detect_legacy_encoding(Tdir)
    print("8-bit fallback encoding:", LEGACY_ENCODING)
    T = Texts(Tdir)
    buildings = build_buildings(D, T, base)
    goods, advantages = build_goods_and_advantages(D, T, buildings)
    files = OrderedDict([
        ("constants.json", build_constants(D, base)),
        ("buildings.json", buildings),
        ("units.json", build_units(D, T, M)),
        ("goods.json", goods),
        ("advantages.json", advantages),
        ("skills.json", build_skills(D, T, M)),
        ("spies.json", build_spies(D, T)),
        ("religion.json", build_religion(D, T)),
        ("diplomacy.json", build_diplomacy(D, T)),
        ("quests.json", build_quests(D)),
        ("happiness_rebels.json", build_happiness_rebels(D, T)),
        ("kingdoms_provinces.json", build_map(M, T)),
        ("texts_index.json", OrderedDict((t, len(v)) for t, v in sorted(T.tables.items()))),
    ])
    for name, obj in files.items():
        dump(obj, os.path.join(out, name))
        print("wrote", os.path.join(out, name))


if __name__ == "__main__":
    main()

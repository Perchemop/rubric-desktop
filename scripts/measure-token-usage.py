#!/usr/bin/env python3
"""Measure token usage for a release from the local jcode session store.

Guide §6.4 / §24.1: release notes must carry *measured* per-release and
cumulative token usage. The NVIDIA integrate API has no public usage/metering
endpoint (probed 2026-12-15: /v1/usage, /v1/me/usage, /v1/billing, ... all
404), so the honest measured source is the agent runtime's own per-message
usage records.

Source: ``~/.jcode/sessions/*.json`` — every assistant message carries a
``token_usage`` object (``input_tokens``/``prompt_tokens`` + ``output_tokens``
from the provider response). This script sums:

- per-release: messages inside the release-tag window (previous release
  publication date .. this release publication date) in the project sessions
- cumulative: all recorded messages in the project sessions

Project sessions are those whose ``id`` is listed in ``PROJECT_SESSIONS``
below (the sessions that worked on this repo). Dates default to the published
timestamps of the surrounding GitHub releases and can be overridden via CLI.

Usage:
    measure-token-usage.py <version> [--since YYYY-MM-DDTHH:MM:SSZ] [--until ...] [--sessions-dir PATH]

Prints two lines:
    per_release=<int>
    cumulative=<int>
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import sys
from datetime import datetime, timezone

# Sessions that worked on this repository (coordinator + swarm workers).
# Add new worker session ids here when a release is staffed by new agents.
PROJECT_SESSIONS = {
    "session_dromedary_1797240516429_8804f2ab6b6b54a1",
    "session_hog_1797241721454_03a676c79081125d",
    "session_hare_1797319488749_4de6dddddff7da63",
    "session_vole_1797326074498_8724599955e793b2",
    "session_dragon_1797329945343_51cecfc2faa06388",
    "session_humpback_1797331201619_f8c76f59ddd0ca97",
    "session_guppy_1797364589320_66d943a53826f276",
    "session_nautilus_1797367488796_0fc3d2f1c9de6a77",
    "session_hatchling_1797367500789_3cba76194ca1862a",
    "session_calf_1797418894834_1f61aef076f8af34",
    "session_stallion_1797499062178_7649c198a952060e",
    "session_poodle_1797507714227_95ea511727d4b112",
    "session_rabbit_1797839781922_8da62cb2be71125a",
    "session_elephant_1797920702566_b109300df848d217",
    "session_rhino_1797921344466_21a445163fd2824c",
    "session_hippo_1797926517197_a90dd78b78e630cb",
    "session_boar_1797934932862_70d8c8c944524649",
    # v0.8.11 train (window 2026-12-26T09:07:38Z -> 2026-12-31T01:09:18Z).
    "session_vole_1798273589484_b306ad4a2e9335d0",
    "session_dragon_1798273623827_a641f8db926dc8c8",
    "session_humpback_1798282118212_f06ba9cbefb274c0",
    "session_nautilus_1798285429566_4cd31e452955c6da",
    "session_guppy_1798345639213_facbc960748aeb04",
    "session_humpback_1798345524703_b26d9ca7ce5a40ef",
    "session_fish_1798349179786_0f2149d7f9d5922d",
    "session_dove_1798349178918_deeaf76b1c16b6b0",
    "session_giraffe_1798352820014_d114f2659baffa83",
    "session_dog_1798347864230_15dd398205dbf810",
    "session_eagle_1798349179514_408129d36e9f39a4",
    "session_fox_1798350175447_6efe277a99ae62a1",
    "session_hamster_1798352835940_bcd0ff7f03beccd8",
    "session_ladybug_1798361077069_1f5ab48b526908d7",
    "session_cricket_1798347811081_cd5f9a18ddfd1c5b",
    "session_macaque_1798487324149_04696bf162ec2551",
    "session_wyvern_1798487059869_01186e80e9547374",
    "session_calf_1798487060619_e53ee249af004431",
    "session_hatchling_1798486330892_b1ce7a2e8bb73527",
    "session_guppy_1798485828497_d2e0db8535fff6a4",
    "session_nautilus_1798486065628_d60c49977ae0ebab",
    "session_whale_1798512433148_2699d38fcbbb8c68",
    "session_jaguar_1798532010502_67c31cb160f6406c",
    "session_rabbit_1798531977772_15bd2e375c6a4882",
    "session_parrot_1798532002017_5dbf4ece7cf048d7",
    "session_monkey_1798533876694_d55c003b0701209f",
    "session_lizard_1798532345490_f18fc0eacb2bc7b3",
    "session_turtle_1798530171959_43e08733ffb147de",
    "session_gorilla_1798534839203_30b2128cc9132b6b",
    "session_duck_1798580607080_5830855e5780afd4",
    "session_goat_1798580712189_0a2d4786c0b915b6",
    "session_frog_1798580621031_1632b3feaabfb7e9",
    "session_crab_1798545011427_07015a9febafff3d",
    # v0.8.13 train (window 2027-01-01T10:55:00Z -> TODO end bound at publish time).
    "session_shark_1798846092192_377e42b9f37e1827",
    "session_herb_1798847111256_1ce54aa6a267bf64",
    "session_ant_1798859696989_4161c12b182d2a4c",
    "session_bat_1798859889532_02171048b9da1421",
    "session_bird_1798860823586_e75996ad26c47f6d",
    "session_bug_1798861009110_cc602c9f413dc120",
    "session_cat_1798865262611_1477eea181a4b375",
    "session_chicken_1798865279273_3a7cc94c4db2d8ea",
    # v0.8.14 fix train (window 2027-01-02T05:36:18Z -> TODO end bound at publish time).
    # Coordinator (ant) is already listed under the v0.8.13 train block.
    "session_chick_1798870148312_e1a5f467e244a499",
}

DEFAULT_SESSIONS_DIR = os.path.expanduser("~/.jcode/sessions")

# Release publication boundaries (GitHub releases, UTC). v0.8.0 -> v0.8.1
# -> v0.8.2 -> v0.8.3 -> v0.8.4 -> v0.8.5 -> v0.8.6. The 0.8.6 end bound is a
# placeholder until the release is published: fill in the v0.8.6 publish
# time (GitHub release timestamp, UTC) and run `measure-token-usage.py 0.8.6`
# for the release notes token block.
RELEASE_WINDOWS = {
    "0.8.1": ("2026-12-13T12:00:07Z", "2026-12-14T11:55:03Z"),
    "0.8.2": ("2026-12-14T11:55:03Z", "2026-12-15T10:01:10Z"),
    "0.8.3": ("2026-12-15T10:01:10Z", "2026-12-15T12:18:42Z"),
    "0.8.4": ("2026-12-15T12:18:42Z", "2026-12-16T10:34:30Z"),
    "0.8.5": ("2026-12-16T10:34:30Z", "2026-12-17T10:29:21Z"),
    "0.8.6": ("2026-12-17T10:29:21Z", "2026-12-19T09:57:47Z"),
    "0.8.11": ("2026-12-26T09:07:38Z", "2026-12-31T01:09:18Z"),
    # v0.8.12 train (window 2026-12-31T01:09:18Z -> TODO end bound at publish time).
    "0.8.12": ("2026-12-31T01:09:18Z", "2027-01-01T10:55:00Z"),
    # v0.8.13 train (window 2027-01-01T10:55:00Z -> v0.8.13 publish 2027-01-02T05:36:18Z).
    "0.8.13": ("2027-01-01T10:55:00Z", "2027-01-02T05:36:18Z"),
    # v0.8.14 train (window 2027-01-02T05:36:18Z -> TODO end bound at publish time).
    "0.8.14": ("2027-01-02T05:36:18Z", "TODO end bound at publish time"),
}


def parse_ts(s: str) -> datetime:
    return datetime.fromisoformat(s.replace("Z", "+00:00"))


def msg_tokens(tu: dict) -> int:
    return (tu.get("prompt_tokens") or tu.get("input_tokens") or 0) + (
        tu.get("output_tokens") or 0
    )


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("version")
    p.add_argument("--since")
    p.add_argument("--until")
    p.add_argument("--sessions-dir", default=DEFAULT_SESSIONS_DIR)
    args = p.parse_args(argv[1:])

    since = parse_ts(args.since) if args.since else None
    until = parse_ts(args.until) if args.until else None
    if since is None or until is None:
        window = RELEASE_WINDOWS.get(args.version)
        if window is None:
            print(f"error: no known release window for {args.version}; "
                  "pass --since/--until", file=sys.stderr)
            return 2
        since = since or parse_ts(window[0])
        until = until or parse_ts(window[1])

    per_release = 0
    cumulative = 0
    for path in sorted(glob.glob(os.path.join(args.sessions_dir, "*.json"))):
        try:
            with open(path, encoding="utf-8") as fh:
                data = json.load(fh)
        except Exception:
            continue
        if data.get("id") not in PROJECT_SESSIONS:
            continue
        for m in data.get("messages", []):
            if not isinstance(m, dict):
                continue
            tu = m.get("token_usage")
            if not tu:
                continue
            t = msg_tokens(tu)
            cumulative += t
            ts = m.get("timestamp")
            try:
                when = parse_ts(ts)
            except Exception:
                when = None
            if when is not None and since <= when <= until:
                per_release += t

    print(f"per_release={per_release}")
    print(f"cumulative={cumulative}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

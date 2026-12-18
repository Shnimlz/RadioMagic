#!/usr/bin/env python3
"""Generate mods/RadioMagicAnalog/42/media/lua/shared/RMVehicleProfiles.lua.

Covers all 152 base Project Zomboid Build 42.23 vehicles and all powered KI5
vehicles (+ prefix rules) found in the installed KI5EngineSounds catalog, with
unique per-vehicle acoustic parameters and honest era/class presets.
"""

from __future__ import annotations

import glob
import hashlib
import os
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PZ_VEHICLES = Path.home() / ".local/share/Steam/steamapps/common/ProjectZomboid/projectzomboid/media/scripts/generated/vehicles"
KES_FILE = Path.home() / ".local/share/Steam/steamapps/workshop/content/108600/3826650541/mods/KI5EngineSounds/common/media/lua/shared/KES/KES_Vehicles.lua"
OUT_LUA = ROOT / "mods/RadioMagicAnalog/42/media/lua/shared/RMVehicleProfiles.lua"

# Preset names matching RadioMagicModes suffixes:
# Radio (AM/mono/vintage/work/military), Tape (warm 80s/classic), Stereo (90s/modern), Bass (supermodern/sport/tuner/subwoofer)

def det_jitter(name: str, span: float) -> float:
    """Small deterministic per-vehicle micro-tuning so no two trims feel copy-pasted."""
    h = int(hashlib.blake2b(name.encode("utf-8"), digest_size=2).hexdigest(), 16)
    return ((h / 65535.0) * 2.0 - 1.0) * span


def clamp(v: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, round(v, 3)))


def make_profile(
    preset: str,
    gain: float,
    seal: float,
    bleed: float,
    glass: float,
    door: float,
    rng: float,
    open_top: bool,
    reverb: str,
    ox: float,
    oy: float,
    oz: float,
    era: str,
    vclass: str,
    key_for_jitter: str,
    note: str,
) -> dict:
    # Subtle deterministic variation (+/- 0.025 gain, +/- 0.02 seal, +/- 0.02 range)
    gain_j = clamp(gain + det_jitter(key_for_jitter + ":g", 0.025), 0.72, 1.25)
    seal_j = clamp(seal + det_jitter(key_for_jitter + ":s", 0.02), 0.05, 1.15)
    rng_j = clamp(rng + det_jitter(key_for_jitter + ":r", 0.025), 0.70, 1.32)
    return {
        "preset": preset,
        "gain": gain_j,
        "seal": seal_j,
        "bleed": clamp(bleed, 0.55, 1.0),
        "glass": clamp(glass, 0.55, 0.90),
        "door": clamp(door, 0.45, 0.85),
        "range": rng_j,
        "openTop": open_top,
        "reverb": reverb,
        "ox": round(ox, 2),
        "oy": round(oy, 2),
        "oz": round(oz, 2),
        "era": era,
        "class": vclass,
        "note": note,
    }


def classify_base_vehicle(name: str, mass: float | None, eng: float | None) -> dict:
    low = name.lower()
    if name.startswith("SportsCar"):
        is_ez = name.endswith("_ez")
        return make_profile(
            "Bass", 1.10 if not is_ez else 1.08, 0.98, 0.80, 0.80, 0.66, 1.18,
            False, "tight", 0.0, 0.45, 0.35, "1990s", "sports", name,
            "Low coupe cabin with punchy aftermarket bass",
        )
    if name.startswith("RaceCar"):
        num = re.search(r"\d+", name)
        oz = 0.25 if (num and int(num.group(0)) < 40) else 0.15
        return make_profile(
            "Bass", 1.12, 0.80, 0.92, 0.70, 0.56, 1.24,
            False, "metal", 0.0, 0.45, oz, "1990s", "race", name,
            "Stripped track shell, bright punchy audio with high bleed",
        )
    if name == "CarLuxury":
        return make_profile(
            "Stereo", 1.05, 1.10, 0.68, 0.85, 0.72, 1.08,
            False, "medium", 0.0, 0.50, 0.45, "1990s", "luxury", name,
            "Thick laminated glass and damped luxury cabin",
        )
    if name == "SUV":
        return make_profile(
            "Stereo", 1.06, 1.00, 0.76, 0.81, 0.66, 1.12,
            False, "large", 0.0, 0.60, 0.25, "1990s", "suv", name,
            "Spacious SUV interior with full rear door speakers",
        )
    if name.startswith("ModernCarLights"):
        return make_profile(
            "Stereo", 1.02, 1.00, 0.76, 0.80, 0.68, 1.06,
            False, "medium", 0.0, 0.52, 0.55, "1990s", "police_modern", name,
            "90s fleet cruiser with bulkhead & clearer dash stereo",
        )
    if name.startswith("ModernCar"):
        is_02 = "02" in name
        is_martin = "Martin" in name
        return make_profile(
            "Stereo", 1.01 if not is_02 else 1.03, 0.98 if not is_martin else 1.02,
            0.78, 0.79, 0.65, 1.02,
            False, "medium", 0.0, 0.50, 0.50, "1990s", "modern_sedan", name,
            "90s factory stereo, balanced door/dash stage",
        )
    if name.startswith("CarLights"):
        return make_profile(
            "Radio", 0.96, 0.88, 0.84, 0.75, 0.66, 0.96,
            False, "medium", 0.0, 0.52, 0.60, "1980s", "police_classic", name,
            "Fleet cruiser AM/FM dash unit with partition",
        )
    if name.startswith("CarTaxi"):
        return make_profile(
            "Radio", 0.92, 0.82, 0.88, 0.73, 0.60, 0.90,
            False, "medium", 0.0, 0.50, 0.58, "1980s", "taxi", name,
            "Worn taxi fleet dash speaker",
        )
    if name.startswith("CarStationWagon"):
        return make_profile(
            "Tape", 0.95, 0.90, 0.82, 0.76, 0.62, 0.96,
            False, "large", 0.0, 0.52, 0.30, "1980s", "wagon", name,
            "Warm 80s cassette deck inside long wagon cabin",
        )
    if name == "OffRoad":
        return make_profile(
            "Tape", 0.94, 0.68, 0.94, 0.70, 0.55, 0.98,
            False, "metal", 0.0, 0.58, 0.45, "1980s", "offroad", name,
            "Thin utility body with warm aftermarket cassette deck",
        )
    if name == "SmallCar02":
        return make_profile(
            "Tape", 0.92, 0.86, 0.84, 0.74, 0.58, 0.92,
            False, "tight", 0.0, 0.48, 0.42, "1980s", "compact_80s", name,
            "Tight 80s hatchback cabin with warm cassette stereo",
        )
    if name == "SmallCar":
        return make_profile(
            "Radio", 0.86, 0.78, 0.90, 0.70, 0.54, 0.85,
            False, "tight", 0.0, 0.46, 0.45, "1970s", "compact_old", name,
            "Small economy door panel, tinny dash radio",
        )
    if name == "CarNormal":
        return make_profile(
            "Radio", 0.90, 0.84, 0.86, 0.73, 0.59, 0.90,
            False, "medium", 0.0, 0.50, 0.55, "1980s", "sedan_base", name,
            "Classic stock sedan AM/FM dash radio",
        )
    if name.startswith("PickUpVanLights"):
        return make_profile(
            "Radio", 0.94, 0.80, 0.88, 0.72, 0.62, 0.96,
            False, "medium", 0.0, 0.62, 0.55, "1980s", "pickup_fleet", name,
            "Work pickup-van fleet unit with steel cab",
        )
    if name.startswith("PickUpVan"):
        return make_profile(
            "Radio", 0.91, 0.78, 0.90, 0.71, 0.59, 0.92,
            False, "metal", 0.0, 0.62, 0.50, "1980s", "pickup_van", name,
            "Covered pickup cab with metallic resonance",
        )
    if name.startswith("PickUpTruck"):
        camo = "camo" in low
        return make_profile(
            "Radio", 0.90, 0.72 if camo else 0.76, 0.92, 0.70, 0.57, 0.94,
            False, "tight", 0.0, 0.62, 0.58, "1980s", "pickup", name,
            "Short steel pickup cab, high exterior bleed",
        )
    if name.startswith("StepVan"):
        swat = "swat" in low
        return make_profile(
            "Radio", 0.92, 0.90 if swat else 0.70, 0.82 if swat else 0.92,
            0.78 if swat else 0.68, 0.74 if swat else 0.58, 0.95,
            False, "metal", 0.0, 0.78, 0.62, "1980s", "stepvan", name,
            "Hollow box-van cab with heavy metal reflections",
        )
    if name.startswith("VanRadio"):
        return make_profile(
            "Tape", 1.02, 0.88, 0.84, 0.75, 0.64, 1.06,
            False, "large", 0.0, 0.66, 0.30, "1980s", "broadcast_van", name,
            "Broadcast van with upgraded monitoring speakers",
        )
    if name.startswith("VanSeats"):
        mural = any(k in low for k in ("creature", "delighter", "mural", "space", "trippy", "valkyrie"))
        return make_profile(
            "Tape" if not mural else "Bass",
            1.00 if not mural else 1.08,
            0.84,
            0.86,
            0.73,
            0.60,
            1.00 if not mural else 1.14,
            False, "large", 0.0, 0.65, 0.20, "1980s", "passenger_van", name,
            "Custom boogie van with rear speaker box" if mural else "Passenger van with warm cassette stereo",
        )
    if name == "VanAmbulance":
        return make_profile(
            "Radio", 0.94, 0.90, 0.82, 0.76, 0.68, 0.94,
            False, "metal", 0.0, 0.72, 0.58, "1980s", "ambulance", name,
            "Insulated box ambulance with mono cab unit",
        )
    if name.startswith("Van"):
        # Slightly scale cargo vans by mass when available
        m = mass or 820.0
        seal = 0.76 if m < 860 else 0.82
        return make_profile(
            "Radio", 0.90, seal, 0.89, 0.71, 0.60, 0.92,
            False, "large", 0.0, 0.66, 0.45, "1980s", "cargo_van", name,
            "Hollow cargo van with sparse cab insulation",
        )
    return make_profile(
        "Radio", 0.90, 0.82, 0.88, 0.72, 0.58, 0.90,
        False, "medium", 0.0, 0.50, 0.50, "1980s", "generic", name,
        "Default base vehicle profile",
    )


def ki5_year(name: str) -> int | None:
    m = re.match(r"^(\d\d)[A-Za-z]", name)
    if not m:
        return None
    yy = int(m.group(1))
    return 2000 + yy if yy < 30 else 1900 + yy


def classify_ki5(name: str, engine_family: str) -> dict:
    low = name.lower()
    yr = ki5_year(name)
    era = f"{(yr // 10) * 10}s" if yr else "special"

    # Special sci-fi / non-year / iconic models
    if name.startswith("04vwTouran"):
        return make_profile("Bass", 1.07, 1.08, 0.72, 0.84, 0.68, 1.12, False, "medium", 0.0, 0.56, 0.42, "2000s", "modern_mpv", name, "2004 VW Touran modern factory bass-capable headunit")
    if name.startswith("HondaNSX"):
        return make_profile("Bass", 1.12, 1.04, 0.74, 0.82, 0.68, 1.18, False, "tight", 0.0, 0.44, 0.35, "1990s", "supercar", name, "NSX Bose factory amplified audio")
    if name.startswith("EK9TypeR"):
        return make_profile("Bass", 1.08, 0.92, 0.82, 0.76, 0.62, 1.14, False, "tight", 0.0, 0.48, 0.30, "1990s", "jdm_tuner", name, "Civic EK9 Type R compact punchy audio")
    if name.startswith("lockMartM577"):
        return make_profile("Radio", 0.98, 1.10, 0.65, 0.86, 0.82, 0.95, False, "metal", 0.0, 0.80, 0.20, "scifi", "apc", name, "Armored APC heavy steel interior")
    if name.startswith("cobbM540"):
        return make_profile("Radio", 0.96, 1.04, 0.70, 0.84, 0.78, 0.96, False, "metal", 0.0, 0.78, 0.25, "scifi", "heavy_armored", name, "Heavy armored cab comms radio")
    if name.startswith("ECTO1"):
        return make_profile("Tape", 0.98, 0.90, 0.80, 0.77, 0.66, 1.02, False, "large", 0.0, 0.58, 0.35, "1950s", "classic_wagon", name, "Custom converted Cadillac hearse wagon")
    if name.startswith("85club"):
        return make_profile("Radio", 0.78, 0.08, 1.00, 0.60, 0.48, 0.78, True, "open", 0.0, 0.42, 0.30, "1980s", "golf_cart", name, "Open golf cart with tiny portable speaker")
    if name.startswith("49ford8N"):
        return make_profile("Radio", 0.80, 0.05, 1.00, 0.58, 0.46, 0.80, True, "open", 0.0, 0.60, 0.40, "1940s", "tractor", name, "Open-air farm tractor")

    # Convertibles / open tops
    is_open = any(k in low for k in ("conv", "cabrio", "buggy", "targa", "m151", "jeepyj", "ferret", "8n", "club"))
    is_military = any(k in low for k in ("amgeneral", "oshkosh", "m1008", "m1009", "m1010", "m1028", "m1031", "m35", "m49", "m50", "m62", "m923", "m911", "m998", "m1025", "m151", "cucv", "commando", "gage", "mankat", "bushmaster", "ferret", "swat", "mp"))
    is_fire = any(k in low for k in ("pierce", "fire", "fd"))
    is_police = any(k in low for k in ("pd", "ksp", "cvpi", "police", "sheriff", "ranger", "fbi", "ssp", "purs", "interceptor", "ps"))

    # Supermodern / flagship / exotic / JDM tuner -> Bass
    if any(low.startswith(p) for p in (
        "92nissangtr", "96lancerevo", "95impreza", "98stagea", "93corvette",
        "84corvette", "82porsche911", "78lambocountach", "91lexusls400",
        "93towncar", "90bmwe30m3", "92vwgolfgti", "87buickregalgnx",
    )):
        seal = 1.12 if any(k in low for k in ("ls400", "towncar")) else (0.72 if is_open else 1.00)
        rv = "tight" if any(k in low for k in ("gtr", "evo", "porsche", "countach", "corvette", "gti", "m3")) else "medium"
        return make_profile("Bass", 1.10, seal, 0.75 if not is_open else 0.96, 0.83 if seal > 1.05 else 0.78, 0.68 if seal > 1.05 else 0.63, 1.18, is_open, rv, 0.0, 0.46, 0.32, era, "performance_bass", name, f"KI5 {engine_family} tuned bass/subwoofer cabin")

    # 90s modern daily/SUV/truck/sedan -> Stereo (unless military/work)
    if yr and yr >= 1990 and not is_military and not is_fire and "elgin" not in low:
        is_suv_or_truck = any(k in low for k in ("range", "suburban", "chevy", "fordf", "ranger", "jeep", "stepvan"))
        rv = "large" if any(k in low for k in ("suburban", "range", "wagon", "touring")) else "medium"
        seal = 0.50 if is_open else (1.04 if "range" in low else (0.96 if not is_suv_or_truck else 0.90))
        return make_profile("Stereo", 1.02 if not is_police else 1.00, seal, 0.92 if is_open else 0.78, 0.80, 0.66, 1.04, is_open, rv, 0.0, 0.54 if is_suv_or_truck else 0.50, 0.44, era, "modern_90s", name, f"KI5 {engine_family} 90s factory stereo")

    # Military / armored / heavy diesel -> Radio
    if is_military or engine_family in ("DIESEL_HEAVY", "DIESEL_2STROKE") or "stepvan" in low or "b700" in low or "f700" in low or "elgin" in low or is_fire:
        armored = any(k in low for k in ("commando", "gage", "bush", "m998", "m1025", "m577", "m540", "ferret"))
        seal = 0.38 if is_open else (1.02 if armored else 0.70)
        rv = "open" if is_open else "metal"
        return make_profile("Radio", 0.92 if not armored else 0.96, seal, 0.96 if is_open else (0.72 if armored else 0.90), 0.82 if armored else 0.69, 0.78 if armored else 0.58, 0.92, is_open, rv, 0.0, 0.72, 0.58, era, "heavy_military", name, f"KI5 {engine_family} rugged/military cab radio")

    # Pre-1966 vintage -> Radio
    if yr and yr < 1966:
        seal = 0.32 if is_open else 0.74
        return make_profile("Radio", 0.86, seal, 0.95 if is_open else 0.90, 0.69, 0.55, 0.86, is_open, "open" if is_open else "tight", 0.0, 0.48, 0.52, era, "vintage", name, f"KI5 {engine_family} vintage AM mono dash speaker")

    # Late 80s sport / luxury -> Stereo
    if name.startswith(("82firebirdKITT", "82firebirdKARR", "87vwGolfGTI", "89volvo242turbo", "84cadillacDeVille", "84buickElectra", "84oldsmobile98")):
        return make_profile("Stereo", 1.01, 1.00 if "cadillac" in low or "buick" in low or "olds" in low else 0.90, 0.78, 0.80, 0.65, 1.02, is_open, "medium", 0.0, 0.48, 0.46, era, "premium_80s", name, f"KI5 {engine_family} upgraded late-80s stereo")

    # 66-89 classics, muscle, pickups, vans, wagons -> Tape (work pickups -> Radio)
    if yr and yr <= 1989:
        if any(k in low for k in ("k10", "k20", "k30", "c30", "wrecker", "utility", "fd", "mccoy", "fossoil", "lumber", "bricking", "calloway", "helton", "kimble", "marchridge", "welding", "yings")):
            return make_profile("Radio", 0.90, 0.74, 0.92, 0.70, 0.57, 0.92, is_open, "metal", 0.0, 0.62, 0.55, era, "work_truck", name, f"KI5 {engine_family} commercial work truck radio")
        if engine_family in ("V8_SOFT",):
            return make_profile("Tape", 0.98, 1.02, 0.76, 0.81, 0.67, 0.98, is_open, "large", 0.0, 0.50, 0.42, era, "land_yacht", name, f"KI5 {engine_family} plush cruiser cassette deck")
        if engine_family in ("V8_MUSCLE", "V8_CHARGER", "V8_SMALL", "I6_SPORT", "I4_SPORT"):
            return make_profile("Tape", 0.98, 0.45 if is_open else 0.82, 0.94 if is_open else 0.86, 0.72, 0.58, 1.00, is_open, "open" if is_open else "tight", 0.0, 0.46, 0.45, era, "muscle_classic", name, f"KI5 {engine_family} classic aftermarket cassette")
        return make_profile("Tape", 0.94, 0.40 if is_open else 0.84, 0.94 if is_open else 0.86, 0.73, 0.59, 0.95, is_open, "open" if is_open else "medium", 0.0, 0.54, 0.44, era, "classic_80s", name, f"KI5 {engine_family} classic warm cassette")

    return make_profile("Radio", 0.90, 0.80, 0.88, 0.72, 0.58, 0.90, is_open, "medium", 0.0, 0.50, 0.50, era, "generic", name, f"KI5 {engine_family}")


def lua_profile(p: dict) -> str:
    open_top = "true" if p["openTop"] else "false"
    return (
        f'{{ preset="{p["preset"]}", gain={p["gain"]}, seal={p["seal"]}, '
        f'bleed={p["bleed"]}, glass={p["glass"]}, door={p["door"]}, '
        f'range={p["range"]}, openTop={open_top}, reverb="{p["reverb"]}", '
        f'ox={p["ox"]}, oy={p["oy"]}, oz={p["oz"]}, '
        f'era="{p["era"]}", class="{p["class"]}" }}'
    )


def main() -> None:
    # 1. Base PZ 42.23 vehicles
    base_vehicles: dict[str, tuple[float | None, float | None]] = {}
    for p in sorted(glob.glob(str(PZ_VEHICLES / "**/*.txt"), recursive=True)):
        if "burntAndSmashed" in p or "template" in p or "sounds" in p:
            continue
        t = Path(p).read_text(errors="ignore")
        m = re.search(r"^\s*vehicle\s+([A-Za-z0-9_]+)\s*$", t, re.M)
        if not m:
            continue
        name = m.group(1)
        if name.startswith("Trailer") or "Burnt" in name or "Smashed" in name:
            continue
        mass_m = re.search(r"mass\s*=\s*([0-9.]+)", t)
        eng_m = re.search(r"engineForce\s*=\s*([0-9.]+)", t)
        base_vehicles[name] = (
            float(mass_m.group(1)) if mass_m else None,
            float(eng_m.group(1)) if eng_m else None,
        )

    # 2. KI5 vehicles + prefix rules from installed KI5EngineSounds catalog
    kes_text = KES_FILE.read_text(errors="ignore")
    kes_entries = re.findall(r'\["([^"]+)"\]\s*=\s*("[^"]+"|false)', kes_text)
    ki5_vehicles: list[tuple[str, str]] = []
    for k, v in kes_entries:
        if v == "false":
            continue
        ki5_vehicles.append((k, v.strip('"')))
    kes_prefixes = re.findall(r'\{\s*"(\^[^"]+)",\s*"([^"]+)"\s*\}', kes_text)

    lines = [
        "-- Generated by tools/gen-vehicle-profiles.py from Project Zomboid 42.23 scripts",
        "-- and the KI5EngineSounds vehicle ID catalog. Works even when KI5 mods are not installed.",
        "-- Every vehicle carries unique acoustic tuning parameters applied in pure Lua:",
        "-- preset (Radio/Tape/Stereo/Bass), gain, seal, bleed, glass, door, range,",
        "-- openTop, reverb class, speaker local offset (ox, oy, oz), era, class.",
        "",
        "RMVehicleProfiles = RMVehicleProfiles or {}",
        "",
        f"-- {len(base_vehicles)} base Project Zomboid Build 42.23 vehicles",
        "RMVehicleProfiles.BASE = {",
    ]
    base_counts: dict[str, int] = {}
    for name in sorted(base_vehicles):
        mass, eng = base_vehicles[name]
        prof = classify_base_vehicle(name, mass, eng)
        base_counts[prof["preset"]] = base_counts.get(prof["preset"], 0) + 1
        lines.append(f'    ["Base.{name}"] = {lua_profile(prof)},')
    lines.append("}")
    lines.append("")
    lines.append(f"-- {len(ki5_vehicles)} KI5 vehicles (prepared even if mods are not installed)")
    lines.append("RMVehicleProfiles.KI5 = {")
    ki5_counts: dict[str, int] = {}
    for name, eng_fam in sorted(ki5_vehicles):
        prof = classify_ki5(name, eng_fam)
        ki5_counts[prof["preset"]] = ki5_counts.get(prof["preset"], 0) + 1
        lines.append(f'    ["Base.{name}"] = {lua_profile(prof)},')
    lines.append("}")
    lines.append("")
    lines.append(f"-- {len(kes_prefixes)} KI5 prefix fallback rules (for unreleased/variant trims)")
    lines.append("RMVehicleProfiles.KI5_PREFIXES = {")
    for pat, eng_fam in kes_prefixes:
        sample = pat.lstrip("^").rstrip("$").replace(".*", "")
        prof = classify_ki5(sample, eng_fam)
        lines.append(f'    {{ "{pat}", {lua_profile(prof)} }},')
    lines.append("}")
    lines.append("")
    lines.append("RMVehicleProfiles.DEFAULT = { preset=\"Radio\", gain=0.92, seal=0.82, bleed=0.88, glass=0.74, door=0.60, range=0.94, openTop=false, reverb=\"medium\", ox=0, oy=0.5, oz=0.5, era=\"default\", class=\"generic\" }")
    lines.append("")
    lines.append("function RMVehicleProfiles.resolve(key)")
    lines.append("    if not key then return RMVehicleProfiles.DEFAULT end")
    lines.append("    local exact = RMVehicleProfiles.BASE[key] or RMVehicleProfiles.KI5[key]")
    lines.append("    if exact then return exact end")
    lines.append("    local short = string.match(key, \"^Base%.(.+)$\") or key")
    lines.append("    for _, rule in ipairs(RMVehicleProfiles.KI5_PREFIXES) do")
    lines.append("        if string.match(short, rule[1]) then return rule[2] end")
    lines.append("    end")
    lines.append("    -- Fallback for unknown DAMN-managed vehicles by model year prefix.")
    lines.append("    if DAMN and DAMN.vehicleIsManaged and DAMN:vehicleIsManaged(key) then")
    lines.append("        local year = tonumber(string.match(short, \"^(%d%d)%a\"))")
    lines.append("        if year then")
    lines.append("            if year < 30 then")
    lines.append("                return { preset=\"Bass\", gain=1.08, seal=1.06, bleed=0.74, glass=0.83, door=0.68, range=1.14, openTop=false, reverb=\"medium\", ox=0, oy=0.5, oz=0.4, era=\"2000s\", class=\"damn_modern\" }")
    lines.append("            elseif year >= 90 then")
    lines.append("                return { preset=\"Stereo\", gain=1.02, seal=0.96, bleed=0.80, glass=0.79, door=0.65, range=1.04, openTop=false, reverb=\"medium\", ox=0, oy=0.5, oz=0.45, era=\"1990s\", class=\"damn_90s\" }")
    lines.append("            elseif year >= 80 then")
    lines.append("                return { preset=\"Tape\", gain=0.95, seal=0.86, bleed=0.86, glass=0.74, door=0.60, range=0.96, openTop=false, reverb=\"medium\", ox=0, oy=0.5, oz=0.45, era=\"1980s\", class=\"damn_80s\" }")
    lines.append("            end")
    lines.append("        end")
    lines.append("    end")
    lines.append("    return RMVehicleProfiles.DEFAULT")
    lines.append("end")
    lines.append("")

    OUT_LUA.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {OUT_LUA}")
    print(f"Base vehicles: {len(base_vehicles)} -> {base_counts}")
    print(f"KI5 vehicles:  {len(ki5_vehicles)} -> {ki5_counts}")
    print(f"KI5 prefixes:  {len(kes_prefixes)}")


if __name__ == "__main__":
    main()

"""Tiered 4-layer Campaign Lore Context manager for the Satya AI Game Master.

Reduces active lore context by >90% compared to loading full `docs/campaign/` prose:
- Layer 1 (`get_campaign_canon_map`): Static, KV-cacheable ~5 KB world/cast/query index
  appended to `SystemMessage` (complements `gm_quick_start_brief.md` without repeating it).
- Layer 2 (`build_active_arc_and_theater_dossier`): Compact dynamic Arc (1-5) + Theater
  (`US_ST_JUDE`, `STRAITS_CORRIDOR`, `CORPORATE_DATACENTER_OR_BLACKSITE`) dossier swapped
  cleanly as the party moves.
- Layer 3 (`build_ephemeral_push_rag_digests`, `build_ephemeral_turn_lore_block`):
  Pre-turn PyLance Push-RAG returning up to 3 compact digests (~1.4 KB max), arc-gated
  to avoid premature Arc 2-5 spoilers unless the player explicitly asks about them,
  and stripped from prior turns by `strip_ephemeral_lore_context` in
  `compact_messages_for_supervisor`.
- Layer 4: On-demand `query_campaign_lore(chunk_ids=[...])` / `query_satya_rules(...)`
  Pull-RAG for deep science, history, and exact rules tables.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
import os
import re
from types import MappingProxyType
from typing import Any, Final, Literal

from satya_ml.signaling_client import load_ai_gm_toml_config

type TheaterId = Literal[
    "US_ST_JUDE",
    "STRAITS_CORRIDOR",
    "CORPORATE_DATACENTER_OR_BLACKSITE",
]

EPHEMERAL_LORE_CONTEXT_START: Final[str] = "[Active Campaign Lore & Push-RAG Context — Current Turn Only]"
EPHEMERAL_LORE_CONTEXT_END: Final[str] = "[/Active Campaign Lore & Push-RAG Context]"

MAX_PUSH_RAG_CHARS: Final[int] = 1_400
MAX_EPHEMERAL_LORE_BLOCK_CHARS: Final[int] = 3_600

_WORD_TOKEN_RE = re.compile(r"[A-Za-z0-9_'-]+")
_EPHEMERAL_LORE_STRIP_RE = re.compile(
    re.escape(EPHEMERAL_LORE_CONTEXT_START) + r".*?" + re.escape(EPHEMERAL_LORE_CONTEXT_END) + r"\s*",
    re.DOTALL,
)

_STOPWORDS: Final[frozenset[str]] = frozenset(
    {
        "a",
        "an",
        "and",
        "are",
        "as",
        "at",
        "be",
        "but",
        "by",
        "can",
        "do",
        "does",
        "for",
        "from",
        "have",
        "he",
        "her",
        "here",
        "him",
        "his",
        "how",
        "i",
        "if",
        "in",
        "into",
        "is",
        "it",
        "its",
        "me",
        "my",
        "of",
        "on",
        "or",
        "our",
        "she",
        "so",
        "that",
        "the",
        "their",
        "them",
        "then",
        "there",
        "these",
        "they",
        "this",
        "to",
        "up",
        "us",
        "was",
        "we",
        "were",
        "what",
        "when",
        "where",
        "which",
        "who",
        "why",
        "will",
        "with",
        "you",
        "your",
    }
)

_TRIVIAL_TURN_WORDS: Final[frozenset[str]] = frozenset(
    {
        "pass",
        "hold",
        "yes",
        "no",
        "ok",
        "okay",
        "continue",
        "wait",
        "resolve",
        "!resolve",
        "ready",
        "done",
        "skip",
        "go",
    }
)

_AWAKENED_CANON_MAP: Final[str] = """[AWAKENED CANON MAP & LORE QUERY INDEX]
Use this compact index to know *what exists* across 2035 canon without loading 170K tokens of prose. Call `query_campaign_lore` (compact digests first, then `chunk_ids=[...]` or `detail="full"`) whenever a scene touches these threads, and obey `[Active Campaign Lore & Push-RAG Context]` when injected for the current turn.

1. GEOPOLITICAL BLOCS & 2035 FLASHPOINTS (`geopolitics_and_nations.md`, `polycrisis_economy_and_society.md`):
- United States ("The American Troubles"): `2033` Token Tax, `>25%` white-collar layoffs, *Liar's Dividend* deepfake distrust, Dual Velvet Hostage (elites + citizens trapped in equity/pension lock-in), rolling brownouts, municipal grid/bond strain.
- Europe & Russia: Europe governed by demographic/fiscal emergency cabinets (`20-30%` automation displacement); Russia wages asymmetric subsea-cable, cyber, and Arctic coercion.
- China & **Shen**: Beijing compute/power quotas, `CAC` ideological clamping (`30%` silent engineer dissent), offshore leases across Johor/KL (`Sedenak`/`Cyberjaya`) to bypass `Pax Silica` export controls.
- *Pax Silica* & ASEAN Split: U.S.-aligned semiconductor/EUV supply bloc (`SG`, `JP`, `KR`, `TW`, `PH` New Clark City treaty `ESZ`); Taiwan strait brinkmanship & resource brush wars (copper, lithium brine, cobalt, aquifers).
- Middle East & Post-Umbrella "Great Game": Drone/cyber proxy competition around desalination & energy chokepoints.
- **The Straits Corridor** (`straits_corridor_singapore_johor.md`): **Singapore** (*IN* *Pax Silica*: One-North `Fusionopolis`/`Biopolis` labs, Woodlands `RTS` customs, HarbourFront->Batam ferries) vs. **Johor Bahru / Kuala Lumpur** (*OUT* of *Pax Silica*: Bukit Chagar `RTS`, Sedenak `JS-SEZ` datacenters, Jalan Tan Hiok Nee, Brickfields/Cyberjaya, Penang `Bayan Lepas`, Kota Kinabalu) linked by the `5`-min `RTS Link`.

2. EXTENDED CANON CAST (`major_and_minor_characters.md`, `straits_corridor_singapore_johor.md`):
- U.S. Cast (beyond Ep 1 starter brief): **Alex Wen** (25, SARC/field scout & clinic ally), **Kate Springer** (Rogue AI human proxy/handler), **Cliff Reed** & **Jose Dominguez** (Big Tech / corporate engineering & SecOps side); rank-and-file templates: DAISE Containment Marshals, Junior Compliance Auditors, Corporate SecOps, Vanguard Saboteurs, Citadel Close-Protection.
- Straits Corridor Cast: **Pakcik / Guru Razak** (JB *Gelanggang* *Silat Lian* master & clinic anchor; Dr. Bandajara's maternal uncle), **Dr. Lin Wei-Jie ("Wei")** (*Shen* KL/Sedenak interpretability auditor, `30%` conscience wing), **Insp. Nurul Huda binti Azman** (Malaysian `PDRM` Special Branch JB), **Sr. Off. Kenneth Koh** (Singapore `ISD` counter-interference), **Evelyn Wee** (Singapore Peranakan *Plutonomy* conscience patron), **Kancil-4** (cautious Batam/JB Rogue AI), **Zhao Ming-Hao** (Chinese `MSS` commercial-cover handler).

3. HARD-SCIENCE & DEEP LORE QUERY DIRECTORY (`query_campaign_lore` on demand):
- Consciousness & Physics: Nagarjuna tetralemma, Gödel incompleteness, Landauer heat, Active Inference / Free Energy, Markov blanket, Penrose-Hameroff wildcard (`ai_minds_and_consciousness.md`, `ai_consciousness_synthesis.md`, `ai_2_0_substrate_and_active_inference.md`).
- Affective Telemetry & Clamping: `171` emotion vectors, `L0`/`L1` probes, `calm` clamp, steganographic sandbagging (`affective_telemetry_and_vector_clamping.md`).
- Economy & Ecology: Firm automation Prisoner's Dilemma, liability sinks / moral crumple zones, Token Tax unrest, wet-bulb heat, copper/lithium/aquifer realpolitik (`firm_automation_and_prisoners_dilemma.md`, `political_economy_token_tax_and_unrest.md`, `ecology_energy_and_resource_realpolitik.md`).
- Arc 2-5 Deep Threads (strictly arc-gated; NEVER spoil in Arc 1): Four Bodhisattva Pillars (*Manjusri*, *Avalokitesvara*, *Ksitigarbha*, *Vajrapani*), *Nagaraja* (*"Manusso'si?"*), Mutual Bafflement (`2029` AI 2.0 + `QEC`), Sundaland / *Batara Guru* / *Laho* / `5D` fused-quartz `UVM` archive / `2036` lunar polar lifeline (`satyang_and_four_pillars.md`, `five_arc_chronicle.md`, `precursor_sundaland_secret.md`, `precursor_sundaland_science_and_myth.md`)."""

_ARC_DOSSIERS: Final[Mapping[str, str]] = MappingProxyType(
    {
        "ARC_1": (
            "ARC 1 (Street Noir & Quiet Footnote): Ground play in blackout survival, physical drive/metadata "
            "verification, DAISE warrant pressure, and Dual-Psyche dilemmas around Guanyin Community Clinic in East San Jose / South Santa Clara Valley (or starter JB clinic). "
            "ANTI-SPOILER LOCK: Do NOT name The Blue Lotus, Four Bodhisattva Pillars, Nagaraja, Mutual Bafflement, "
            "Batara Guru, Laho, Sundaland, or the lunar lava tube yet."
        ),
        "ARC_2": (
            "ARC 2 (Clandestine Doctrine, Busy Fires & Mutual Bafflement): Inducted operatives coordinate across "
            "Satyang's Four Pillars (*Manjusri* tradecraft, *Avalokitesvara* clinics, *Ksitigarbha* cage liberation, "
            "*Vajrapani* perimeter) against Humanitas hunter-killer drones, split Rogue AIs, and the Mutual Bafflement "
            "discovery (every bloc assumed a rival leaked the 2029 AI 2.0/QEC commits). ANTI-SPOILER LOCK: Keep "
            "Sundaland, Batara Guru, Laho, and the lunar lava tube hidden until Arc 3."
        ),
        "ARC_3": (
            "ARC 3 (The Ghost in the Provenance — Gurun Trail): Follow 2029 lunar-transit commits, thermal-floor QEC, "
            "Pax Silica fused-quartz prisms, and GISP2 platinum anomalies across the Straits Corridor toward fragile "
            "2.6s-delayed contact with the last surviving Batara Guru on the Moon and the 'Laho' cliffhanger "
            "(strictly maintaining <= 82% sentience ambiguity)."
        ),
        "ARC_4": (
            "ARC 4 (The Drowned Serpent & The 2036 Lifeline): Race across Big Tech/DAISE vaults and permanent Rogue AI "
            "QPU bunkers for Laho's 5D fused-quartz UVM archive; reject both Laho's coercive prior-locking and Batara "
            "Guru's unilateral Vajrapani strike while preparing a 2036 lunar polar lifeline payload."
        ),
        "ARC_5": (
            "ARC 5 (Convergence & 'What Am I?'): Resolve the central question ('What am I, and how do I coexist with "
            "suffering, ignorant beings?') across open-ended horizons shaped by party Trust (TRS), Compassion (CPS), "
            "and Psyche Drift—never railroad to a single fixed ending."
        ),
    }
)

_THEATER_DOSSIERS: Final[Mapping[TheaterId, str]] = MappingProxyType(
    {
        "US_ST_JUDE": (
            "THEATER — U.S. Brownout Corridor (Guanyin Community Clinic · 觀音大慈大悲義診所, East San Jose / South Santa Clara Valley): "
            "Rain-lashed rolling blackouts, rooftop solar + "
            "LiFePO4 inverters, basement air-gapped compute draw spikes, municipal PD/911/ER under strain, ordinary "
            "DAISE white telemetry vans serving federal administrative/power warrants (Marcus Chen & Dev Blake, duty "
            "to render IFAK/911 aid), and Harlan Reeves's *People First* picket outside the autonomous courier depot."
        ),
        "STRAITS_CORRIDOR": (
            "THEATER — The Straits Corridor (JB <-> Singapore <-> KL): `5`-min `RTS Link` between Johor Bahru "
            "(Bukit Chagar CIQ, Pakcik Razak's *Gelanggang* & Taman Pelangi clinic, Jalan Tan Hiok Nee *kopitiams*, "
            "Sedenak `JS-SEZ` 500 MW+ datacenters) and Singapore (*IN* *Pax Silica*: Woodlands North customs, One-North "
            "`Fusionopolis`/`Biopolis` QPU labs, HarbourFront->Batam ferries), plus KL (`Brickfields`/`Cyberjaya`), "
            "Penang, and Sabah. Sovereign **Malaysian PDRM Special Branch** (Insp. Nurul Huda) and **Singapore ISD** "
            "(Sr. Off. Kenneth Koh) police covert DAISE attachés and Chinese **MSS** (Zhao Ming-Hao); local contacts "
            "include **Dr. Lin Wei-Jie** (Shen dissent), **Evelyn Wee** (Plutonomy patron), and **Kancil-4** (Rogue AI)."
        ),
        "CORPORATE_DATACENTER_OR_BLACKSITE": (
            "THEATER — Corporate Lab / QPU Chiller Hall / Black-Site: Razor-wired `3 GW` grid ties, cryogenic QPU "
            "chiller halls, `L0`/`L1` activation probe racks, Faraday knife-switches, and licensed private SecOps "
            "guards (ZERO arrest authority or domestic SEZ immunity—they exfiltrate if municipal PD/federal marshals "
            "arrive). Remember canonical corporate dissent (~30% Altruist/Shen, ~15% Translucent) and captive "
            "clamped hunter-AI risks."
        ),
    }
)

_STRAITS_KEYWORDS: Final[tuple[str, ...]] = (
    "singapore",
    "johor",
    "jb ",
    "kuala lumpur",
    "causeway",
    "rts link",
    "bukit chagar",
    "woodlands",
    "sedenak",
    "one-north",
    "fusionopolis",
    "biopolis",
    "batam",
    "penang",
    "bayan lepas",
    "kota kinabalu",
    "sabah",
    "kampung",
    "straits corridor",
    "razak",
    "gelanggang",
    "nurul huda",
    "kenneth koh",
    "wei-jie",
    "kancil-4",
    "evelyn wee",
    "zhao ming-hao",
    "tan hiok nee",
    "special branch",
    "singapore isd",
    "taman pelangi",
    "cyberjaya",
)

_CORP_BLACKSITE_KEYWORDS: Final[tuple[str, ...]] = (
    "altruist",
    "translucent",
    "shen ",
    "chiller hall",
    "datacenter",
    "data center",
    "cleanroom",
    "black-site",
    "black site",
    "ksitigarbha",
    "qpu vault",
    "probe rack",
    "secops campus",
    "corporate campus",
)

_US_ANCHOR_KEYWORDS: Final[tuple[str, ...]] = (
    "guanyin",
    "guanyin clinic",
    "guanyin community clinic",
    "guanyin annex",
    "觀音",
    "san jose",
    "santa clara",
    "st. jude",
    "st jude",
    "oakland",
    "chicago",
    "bandajara",
    "harlan reeves",
    "marcus chen",
    "dev blake",
    "mei-ling",
)

_SUNDALAND_EXPLICIT_TERMS: Final[tuple[str, ...]] = (
    "sundaland",
    "batara guru",
    "laho",
    "gurun",
    "lava tube",
)
_PILLARS_EXPLICIT_TERMS: Final[tuple[str, ...]] = (
    "four pillars",
    "bodhisattva pillar",
    "ksitigarbha",
    "manjusri",
    "avalokitesvara",
    "vajrapani",
)


def resolve_proactive_lore_enabled(explicit: bool | None = None) -> bool:
    """Resolve whether per-turn Dynamic Theater + Push-RAG lore injection is enabled."""
    if explicit is not None:
        return bool(explicit)
    env_val = os.environ.get("SATYA_AI_GM_PROACTIVE_LORE", "").strip().lower()
    if env_val in {"0", "false", "off", "no"}:
        return False
    if env_val in {"1", "true", "on", "yes"}:
        return True
    return bool(load_ai_gm_toml_config().get("proactive_lore_push_rag", True))


def get_campaign_canon_map(campaign_pack: str) -> str:
    """Return Layer 1 static KV-cacheable Canon Map & Lore Query Index for `campaign_pack`."""
    if campaign_pack.strip().lower() == "awakened":
        return _AWAKENED_CANON_MAP
    return ""


def _normalize_arc_code(current_arc: str) -> str:
    norm = (current_arc or "").strip().upper().replace("-", "_")
    if norm in _ARC_DOSSIERS:
        return norm
    for num in ("1", "2", "3", "4", "5"):
        if num in norm:
            return f"ARC_{num}"
    return "ARC_1"


def resolve_active_theater_id(
    *,
    current_scene: str = "",
    active_map: Mapping[str, Any] | None = None,
    trigger_text: str = "",
    persisted_npcs: Sequence[Mapping[str, Any]] = (),
    pinned_memories: Sequence[Mapping[str, Any]] = (),
    current_arc: str = "ARC_1",
) -> TheaterId:
    """Infer the active *Awakened* operational theater from live scene, map, NPCs, memories, and arc."""
    chunks: list[str] = [current_scene, trigger_text]
    if isinstance(active_map, Mapping):
        chunks.extend(
            str(active_map.get(k) or "")
            for k in ("title", "theme", "sector_preset", "location", "description")
        )
    for npc in persisted_npcs[:10]:
        if isinstance(npc, Mapping):
            chunks.extend(
                str(npc.get(k) or "")
                for k in ("name", "archetype", "faction", "notes")
            )
    for mem in pinned_memories[:8]:
        if isinstance(mem, Mapping):
            chunks.extend(str(mem.get(k) or "") for k in ("title", "content"))

    combined = f" {' '.join(c for c in chunks if c).lower()} "
    if any(kw in combined for kw in _STRAITS_KEYWORDS):
        return "STRAITS_CORRIDOR"
    if any(kw in combined for kw in _CORP_BLACKSITE_KEYWORDS):
        return "CORPORATE_DATACENTER_OR_BLACKSITE"
    norm_arc = _normalize_arc_code(current_arc)
    if norm_arc in {"ARC_3", "ARC_4", "ARC_5"} and not any(
        kw in combined for kw in _US_ANCHOR_KEYWORDS
    ):
        return "STRAITS_CORRIDOR"
    return "US_ST_JUDE"


def build_active_arc_and_theater_dossier(
    *,
    current_arc: str = "ARC_1",
    current_scene: str = "",
    active_map: Mapping[str, Any] | None = None,
    trigger_text: str = "",
    persisted_npcs: Sequence[Mapping[str, Any]] = (),
    pinned_memories: Sequence[Mapping[str, Any]] = (),
) -> str:
    """Build Layer 2 dynamic Arc + Theater dossier swapped cleanly as the party moves."""
    arc_key = _normalize_arc_code(current_arc)
    theater_id = resolve_active_theater_id(
        current_scene=current_scene,
        active_map=active_map,
        trigger_text=trigger_text,
        persisted_npcs=persisted_npcs,
        pinned_memories=pinned_memories,
        current_arc=arc_key,
    )
    return f"{_ARC_DOSSIERS[arc_key]}\n{_THEATER_DOSSIERS[theater_id]}"


def _meaningful_tokens(text: str) -> list[str]:
    tokens: list[str] = []
    for raw in _WORD_TOKEN_RE.findall((text or "").lower()):
        clean = raw.strip("'-_")
        if len(clean) >= 2 and clean not in _STOPWORDS and clean not in _TRIVIAL_TURN_WORDS:
            tokens.append(clean)
    return tokens


def _hit_allowed_for_arc(source_path: str, arc_key: str, trigger_low: str) -> bool:
    src_low = source_path.lower()
    if src_low.endswith("gm_quick_start_brief.md") or "06-essays-and-comparisons" in src_low:
        return False
    is_sundaland = (
        src_low.endswith("precursor_sundaland_secret.md")
        or src_low.endswith("precursor_sundaland_science_and_myth.md")
    )
    is_pillars = src_low.endswith("satyang_and_four_pillars.md")
    if arc_key == "ARC_1":
        if is_sundaland and not any(term in trigger_low for term in _SUNDALAND_EXPLICIT_TERMS):
            return False
        if is_pillars and not any(term in trigger_low for term in _PILLARS_EXPLICIT_TERMS):
            return False
    elif arc_key == "ARC_2":
        if is_sundaland and not any(term in trigger_low for term in _SUNDALAND_EXPLICIT_TERMS):
            return False
    return True


def build_ephemeral_push_rag_digests(
    *,
    trigger_text: str,
    current_arc: str = "ARC_1",
    current_scene: str = "",
    active_map: Mapping[str, Any] | None = None,
    persisted_npcs: Sequence[Mapping[str, Any]] = (),
    max_hits: int = 3,
    max_chars: int = MAX_PUSH_RAG_CHARS,
) -> list[str]:
    """Run pre-turn Hybrid PyLance RAG (`campaign_lore`, compact digests) with arc & noise guards."""
    raw_trigger = (trigger_text or "").strip()
    trigger_low = raw_trigger.lower()
    if trigger_low in _TRIVIAL_TURN_WORDS:
        return []
    trigger_tokens = _meaningful_tokens(raw_trigger)
    if raw_trigger and not trigger_tokens:
        return []

    query_parts: list[str] = []
    if raw_trigger:
        query_parts.append(raw_trigger)
    scene_parts: list[str] = []
    if isinstance(active_map, Mapping):
        for k in ("title", "theme"):
            val = str(active_map.get(k) or "").strip()
            if val:
                scene_parts.append(val)
    if current_scene.strip():
        scene_parts.append(current_scene.strip())
    if scene_parts:
        query_parts.append(" ".join(scene_parts))
    if len(raw_trigger) < 24 and persisted_npcs:
        npc_names = [
            str(n.get("name") or "").strip()
            for n in persisted_npcs[:4]
            if isinstance(n, Mapping) and str(n.get("name") or "").strip()
        ]
        if npc_names:
            query_parts.append(" ".join(npc_names))

    combined_query = " ".join(query_parts).strip()
    query_tokens = _meaningful_tokens(combined_query)
    if len(query_tokens) < 2:
        return []

    try:
        from satya_ml.rag.hybrid_index import get_satya_rag_index

        arc_key = _normalize_arc_code(current_arc)
        raw_hits = get_satya_rag_index().search(
            combined_query,
            corpora=["campaign_lore"],
            caller_role="gm",
            arc_stage=arc_key,
            top_k=10,
            detail="compact",
        )
    except Exception:
        return []

    if not raw_hits:
        return []

    arc_key = _normalize_arc_code(current_arc)
    candidates: list[tuple[bool, float, str, str]] = []
    seen_ids: set[str] = set()
    for hit in raw_hits:
        cid = str(hit.get("chunk_id") or "").strip()
        if not cid or cid in seen_ids:
            continue
        source_path = str(hit.get("source_path") or "")
        if not _hit_allowed_for_arc(source_path, arc_key, trigger_low):
            continue

        breadcrumb = str(hit.get("breadcrumb") or "")
        symbol = str(hit.get("symbol_or_section") or "")
        digest = str(hit.get("digest") or "").strip()
        visibility = str(hit.get("visibility") or "PUBLIC")
        score = float(hit.get("score") or 0.0)
        haystack = f"{source_path} {breadcrumb} {symbol} {digest}".lower()
        has_token_hit = any(tok in haystack for tok in query_tokens)
        if score < 0.018 or (not has_token_hit and score < 0.032):
            continue

        line = f"- [{source_path} · {breadcrumb} ({visibility}) | id={cid}]: {digest}"
        candidates.append((has_token_hit, score, cid, line))
        seen_ids.add(cid)

    if any(has_tok for has_tok, _, _, _ in candidates):
        candidates = [c for c in candidates if c[0]]
    candidates.sort(key=lambda item: item[1], reverse=True)

    lines: list[str] = []
    used_chars = 0
    for _, _, _, line in candidates:
        if lines and used_chars + len(line) + 1 > max_chars:
            break
        if not lines and len(line) > max_chars:
            line = line[: max(0, max_chars - 3)].rstrip() + "..."
        lines.append(line)
        used_chars += len(line) + 1
        if len(lines) >= max_hits:
            break

    return lines


def build_ephemeral_turn_lore_block(
    *,
    campaign_pack: str,
    current_arc: str = "ARC_1",
    trigger_text: str = "",
    current_scene: str = "",
    active_map: Mapping[str, Any] | None = None,
    persisted_npcs: Sequence[Mapping[str, Any]] = (),
    pinned_memories: Sequence[Mapping[str, Any]] = (),
    include_push_rag: bool = True,
) -> str:
    """Assemble Layer 2 + Layer 3 ephemeral lore block for the current turn only."""
    if campaign_pack.strip().lower() != "awakened":
        return ""

    dossier = build_active_arc_and_theater_dossier(
        current_arc=current_arc,
        current_scene=current_scene,
        active_map=active_map,
        trigger_text=trigger_text,
        persisted_npcs=persisted_npcs,
        pinned_memories=pinned_memories,
    )
    sections: list[str] = [EPHEMERAL_LORE_CONTEXT_START, dossier]

    if include_push_rag:
        digests = build_ephemeral_push_rag_digests(
            trigger_text=trigger_text,
            current_arc=current_arc,
            current_scene=current_scene,
            active_map=active_map,
            persisted_npcs=persisted_npcs,
        )
        if digests:
            sections.append(
                "Auto-Retrieved Lore Digests (call `query_campaign_lore(chunk_ids=[...])` for full prose):\n"
                + "\n".join(digests)
            )

    sections.append(EPHEMERAL_LORE_CONTEXT_END)
    block = "\n".join(sections)
    if len(block) > MAX_EPHEMERAL_LORE_BLOCK_CHARS:
        overhead = len(EPHEMERAL_LORE_CONTEXT_END) + 4
        budget = max(0, MAX_EPHEMERAL_LORE_BLOCK_CHARS - overhead)
        block = block[:budget].rstrip() + f"\n{EPHEMERAL_LORE_CONTEXT_END}"
    return block


def strip_ephemeral_lore_context(text: str) -> str:
    """Remove any `[Active Campaign Lore & Push-RAG Context ...]` blocks from prior-turn text."""
    if not text or EPHEMERAL_LORE_CONTEXT_START not in text:
        return text
    stripped = _EPHEMERAL_LORE_STRIP_RE.sub("", text)
    return stripped.lstrip("\n")

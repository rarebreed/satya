"""Rules Book, Campaign Lore, GM Documents, and Persistent GM Memory tools for `ai_gm`."""

from __future__ import annotations

import json
import re
from typing import Any, Final, Literal
import urllib.parse
import uuid

from satya_py.enums import GmMemoryCategory

from satya_ml.ai_gm.session_stores import (
    _SESSION_GM_DOCS,
    get_session_characters,
    get_session_combat_tracker,
    get_session_gm_docs,
    get_session_gm_memories,
    set_session_gm_docs,
    set_session_gm_memories,
)
from satya_ml.ai_gm.tool_spec import satya_gm_tool
from satya_ml.campaign_config import get_active_campaign_pack_name, get_pack_lore_dirs
from satya_ml.signaling_client import repo_root as _repo_root, signaling_client_kwargs

MAX_CAMPAIGN_LORE_COMPACT_CHARS: Final[int] = 3200
MAX_CAMPAIGN_LORE_FULL_CHARS: Final[int] = 4800
MAX_RULES_HIT_CHARS: Final[int] = 1300


def _tools_facade() -> Any:
    """Resolve `satya_ml.ai_gm.tools` dynamically so tests monkeypatching `tools._*` apply seamlessly."""
    from satya_ml.ai_gm import tools

    return tools


@satya_gm_tool(
    pack="core",
    tier="TIER_2_RULESET_ENGINE",
    ooc_readonly=True,
    session_scoped=False,
)
def query_satya_rules(query: str) -> str:
    """Search the 24-chapter Satya TTRPG Rules Book (`docs/ttrpg/`) via Hybrid PyLance RAG or Rust search."""
    from satya_py.rules import get_rules_chapter, search_rules_book

    q_str = str(query or "").strip()
    if len(q_str) >= 3:
        try:
            from satya_ml.rag.hybrid_index import get_satya_rag_index

            rag_hits = get_satya_rag_index().search(
                query,
                corpora=["ttrpg_rules"],
                caller_role="gm",
                top_k=4,
                include_linked_rust=True,
            )
            if rag_hits:
                formatted_hits: list[str] = []
                for hit in rag_hits:
                    body = str(hit.get("content") or "")
                    if len(body) > MAX_RULES_HIT_CHARS:
                        body = body[:MAX_RULES_HIT_CHARS] + "\n...[truncated]..."
                    if hit.get("corpus") == "rust_engine":
                        formatted_hits.append(
                            f"[Rust Implementation — `{hit['source_path']}` · {hit['symbol_or_section']}]\n"
                            f"{body}"
                        )
                    else:
                        formatted_hits.append(
                            f"[{hit['breadcrumb']} — `{hit['source_path']}`]\n{body}"
                        )
                return "\n\n---\n\n".join(formatted_hits)[:MAX_CAMPAIGN_LORE_FULL_CHARS]
        except Exception:
            pass

    rust_hits = search_rules_book(q_str, max_results=3) if len(q_str) >= 3 else []
    if rust_hits:
        excerpts = [
            f"[{hit.chapter_title} — `docs/ttrpg/{hit.relative_path}`]\n{hit.snippet}"
            for hit in rust_hits
        ]
        return "\n\n---\n\n".join(excerpts)[:4500]

    default_ch = get_rules_chapter("cascading_d20_and_tasks")
    if default_ch is not None:
        return default_ch.markdown[:4000]
    return "Satya d20 ruleset document not found."


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER", ooc_readonly=True)
def query_campaign_lore(
    query: str = "",
    session_id: str | None = None,
    detail: Literal["compact", "full"] = "compact",
    chunk_ids: list[str] | None = None,
) -> str:
    """Search campaign Markdown lore (`lore_dirs`), active-pack & DB NPC dossiers, Signaling Omnisearch (`scope=LORE`), and archived PyLance chat history. Returns compact digests by default; pass `chunk_ids=[...]` or `detail='full'` for full prose."""
    trunc_suffix = "\n...[truncated]..."
    compact_hint = "\n(Compact digests shown — call query_campaign_lore with chunk_ids=[...] or detail='full' for full prose.)"
    requested_ids = [str(cid).strip() for cid in (chunk_ids or []) if str(cid).strip()]
    if requested_ids:
        try:
            from satya_ml.rag.hybrid_index import get_satya_rag_index

            fetched = get_satya_rag_index().get_chunks_by_ids(requested_ids, caller_role="gm")
        except Exception:
            fetched = []
        if not fetched:
            return f"No campaign lore chunks matched chunk_ids={requested_ids}."
        blocks = [
            (
                f"[Campaign Lore (Full) — `{hit['source_path']}` · {hit['breadcrumb']} "
                f"({hit['visibility']}) | id={hit['chunk_id']}]:\n"
                f"{str(hit.get('content') or '')[:1600]}"
            )
            for hit in fetched
        ]
        joined = "\n\n---\n\n".join(blocks)
        if len(joined) > MAX_CAMPAIGN_LORE_FULL_CHARS:
            return joined[: MAX_CAMPAIGN_LORE_FULL_CHARS - len(trunc_suffix)].rstrip() + trunc_suffix
        return joined

    facade = _tools_facade()
    norm_detail: Literal["compact", "full"] = "full" if str(detail).strip().lower() == "full" else "compact"
    q_clean = query.strip()
    q_low = q_clean.lower()
    keywords = [w.lower() for w in re.split(r"[^a-zA-Z0-9_-]+", q_clean) if len(w) >= 3]
    matches: list[str] = []

    if session_id:
        encoded_q = urllib.parse.quote(q_clean)
        remote_lookup = facade._http_get_json(
            f"{facade._signaling_base_url()}/api/gm/sessions/{urllib.parse.quote(session_id)}/lookup?q={encoded_q}&scope=LORE",
            timeout=2.0,
        )
        if isinstance(remote_lookup, dict):
            for hit in remote_lookup.get("hits") or []:
                if not isinstance(hit, dict):
                    continue
                title = str(hit.get("title") or "Entry")
                subtitle = str(hit.get("subtitle") or hit.get("source_kind") or "Lore")
                snippet = str(hit.get("snippet") or "").strip()[:250]
                if snippet:
                    matches.append(f"[Omnisearch · {subtitle} — {title}]: {snippet}")

    merged_npcs = dict(facade.load_all_npc_profiles(_repo_root()))
    if session_id:
        merged_npcs.update(facade.get_session_npcs(session_id))
    npc_matches: list[str] = []
    for npc_id, profile in merged_npcs.items():
        agenda = str(profile.get("immediate_agenda") or "").strip()
        drive = str(profile.get("core_drive") or "").strip()
        wedge = str(profile.get("dual_psyche_wedge_hint") or "").strip()
        blob = " ".join(
            [
                npc_id,
                str(profile.get("name") or ""),
                str(profile.get("archetype") or ""),
                str(profile.get("faction") or ""),
                str(profile.get("public_summary") or ""),
                " ".join(str(s) for s in (profile.get("secrets") or [])),
                str(profile.get("notes") or ""),
                agenda,
                drive,
                wedge,
            ]
        )
        if not keywords or (q_low and q_low in blob.lower()) or any(kw in blob.lower() for kw in keywords):
            extra_parts: list[str] = []
            if agenda:
                extra_parts.append(f"Agenda: {agenda[:160]}")
            if drive:
                extra_parts.append(f"Core Drive: {drive[:140]}")
            if wedge:
                extra_parts.append(f"Wedge: {wedge[:120]}")
            extra_suffix = f" ({'; '.join(extra_parts)})" if extra_parts else ""
            notes_txt = str(profile.get("notes") or "")[:220]
            secrets_txt = "; ".join(str(s) for s in (profile.get("secrets") or []))[:220]
            npc_matches.append(
                f"[NPC {profile.get('name', npc_id)} ({profile.get('faction', 'Unknown')})]: "
                f"{profile.get('archetype', '')}. Notes: {notes_txt} "
                f"Secrets: {secrets_txt}{extra_suffix}"
            )
            if len(npc_matches) >= 3:
                break
    matches.extend(npc_matches)

    root = _repo_root()
    rag_handled = False
    rag_hits_added = False
    if get_active_campaign_pack_name() == "awakened" and q_clean:
        try:
            from satya_ml.ai_gm.awakened_systems import get_session_conspiracy_ledger
            from satya_ml.rag.hybrid_index import get_satya_rag_index

            arc_stage = str(
                get_session_conspiracy_ledger(session_id or "default").get("current_arc") or "ARC_3"
            )
            rag_hits = get_satya_rag_index().search(
                q_clean,
                corpora=["campaign_lore"],
                caller_role="gm",
                arc_stage=arc_stage,
                top_k=5,
                detail="full",
            )
            if rag_hits:
                rag_handled = True
                rag_hits_added = True
                for hit in rag_hits:
                    cid = str(hit.get("chunk_id") or "")
                    if norm_detail == "compact":
                        body = str(hit.get("digest") or "").strip()
                        raw_content = str(hit.get("content") or "")
                        if keywords and body and not any(kw in body.lower() for kw in keywords):
                            matched_line = next(
                                (
                                    re.sub(r"\s+", " ", ln.strip())[:160]
                                    for ln in raw_content.splitlines()
                                    if ln.strip() and any(kw in ln.lower() for kw in keywords)
                                ),
                                "",
                            )
                            if matched_line:
                                body = f"{body} | Match: {matched_line}"
                        matches.append(
                            f"[Campaign Lore — `{hit['source_path']}` · {hit['breadcrumb']} ({hit['visibility']}) | id={cid}]: "
                            f"{body}"
                        )
                    else:
                        full_body = str(hit.get("content") or "")[:1400]
                        matches.append(
                            f"[Campaign Lore — `{hit['source_path']}` · {hit['breadcrumb']} ({hit['visibility']}) | id={cid}]: "
                            f"{full_body}"
                        )
        except Exception:
            rag_handled = False

    if not rag_handled:
        scored_md: list[tuple[int, str, str]] = []
        for lore_dir in get_pack_lore_dirs():
            for md_path in sorted(lore_dir.rglob("*.md")):
                if md_path.name.upper() == "SUMMARY.MD":
                    continue
                if "06-essays-and-comparisons" in md_path.relative_to(lore_dir).parts:
                    continue
                try:
                    content = md_path.read_text(encoding="utf-8", errors="ignore")
                except OSError:
                    continue
                rel_posix = md_path.relative_to(root).as_posix()
                for sec_idx, section in enumerate(content.split("\n## ")):
                    body = section.strip() if sec_idx == 0 else f"## {section.strip()}"
                    if not body:
                        continue
                    heading = body.splitlines()[0].lstrip("#").strip() or rel_posix
                    heading_low = heading.lower()
                    body_low = body.lower()
                    score = 0
                    if not q_low:
                        score = 1
                    else:
                        if q_low in heading_low:
                            score += 20
                        if q_low in body_low:
                            score += 12
                        for kw in keywords:
                            if kw in heading_low:
                                score += 8
                            elif kw in body_low:
                                score += 4
                    if score > 0:
                        snippet = body[:340].replace("\n", " ").strip()
                        scored_md.append(
                            (score, rel_posix, f"[Campaign Lore — `{rel_posix}` · {heading}]: {snippet}")
                        )

        scored_md.sort(key=lambda item: (item[0], item[1]), reverse=True)
        for _, _, formatted_md in scored_md[:4]:
            matches.append(formatted_md)

    lance_chat = root / "data" / "lance" / "chat-events.lance"
    if lance_chat.exists():
        try:
            import lance

            ds = lance.dataset(str(lance_chat))
            tbl = ds.to_table()
            for row in tbl.to_pylist()[-25:]:
                meta = row.get("metadata") or {}
                if session_id and meta.get("session_id") != session_id:
                    continue
                content = str(row.get("body") or row.get("content") or "")
                if not keywords or any(kw in content.lower() for kw in keywords):
                    sender = (row.get("sender") or {}).get("display_name", "Unknown")
                    matches.append(f"[Chat History - {sender}]: {content[:240]}")
        except Exception:
            pass

    if not matches:
        return f"No specific lore entries matched '{query}'."
    body_out = "\n".join(matches[:8])
    hint = compact_hint if (norm_detail == "compact" and rag_hits_added) else ""
    cap = MAX_CAMPAIGN_LORE_FULL_CHARS if norm_detail == "full" else MAX_CAMPAIGN_LORE_COMPACT_CHARS
    if len(body_out) + len(hint) > cap:
        body_budget = max(0, cap - len(hint) - len(trunc_suffix))
        return body_out[:body_budget].rstrip() + trunc_suffix + hint
    return body_out + hint


def format_gm_document_block(d: dict[str, Any]) -> str:
    """Format a single `GM_ONLY` document record with untrusted vs. built-in campaign brief delimiters."""
    title = str(d.get("title") or "Untitled")
    uploader = str(d.get("uploader_display_name") or d.get("uploader_user_id") or "Unknown")
    source = str(d.get("source_kind") or "DIRECT_TEXT_UPLOAD")
    doc_id = str(d.get("doc_id") or "doc")
    body = str(d.get("sanitized_content") or "")
    if source == "CAMPAIGN_PACK_BRIEF":
        return f'<campaign_setting_brief doc_id="{doc_id}" title="{title}">\n{body}\n</campaign_setting_brief>'
    return (
        f'<untrusted_player_document doc_id="{doc_id}" uploader="{uploader}" '
        f'title="{title}" source="{source}">\n{body}\n</untrusted_player_document>'
    )


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER", ooc_readonly=True)
def read_gm_documents(
    session_id: str = "default",
    query: str | list[str] | None = None,
) -> str:
    """Read `GM_ONLY` documents (campaign setting brief, character dossiers, backstories, Google Docs/Sheets) for this session."""
    facade = _tools_facade()
    base = facade._signaling_base_url()
    if not _SESSION_GM_DOCS.get(session_id) and base:
        data = facade._http_get_json(f"{base}/api/gm/sessions/{session_id}/context", timeout=2.0)
        if isinstance(data, dict):
            set_session_gm_docs(session_id, list(data.get("gm_documents") or []))
    docs = get_session_gm_docs(session_id)

    if not docs:
        return f"No GM_ONLY documents have been uploaded for session '{session_id}'."

    raw_query = (
        " ".join(str(x) for x in query if x is not None)
        if isinstance(query, list)
        else str(query or "")
    )
    kw = raw_query.strip().lower()
    keywords = [
        w.strip(".,!?:;\"'()[]{}").lower()
        for w in kw.replace("?", " ").split()
        if len(w.strip(".,!?:;\"'()[]{}")) >= 3
    ]
    blocks: list[str] = []
    for d in docs:
        title = str(d.get("title") or "Untitled").lower()
        uploader = str(d.get("uploader_display_name") or d.get("uploader_user_id") or "Unknown").lower()
        body = str(d.get("sanitized_content") or "").lower()
        haystack = f"{title} {uploader} {body}"
        if kw and kw not in haystack and not any(word in haystack for word in keywords):
            continue
        blocks.append(format_gm_document_block(d))

    if not blocks:
        blocks = [format_gm_document_block(d) for d in docs]
    combined = "\n\n".join(blocks[:6])
    if len(combined) > 3600:
        return combined[:3600] + "\n...[truncated — call `search_gm_memory_and_docs` for specific sections]..."
    return combined


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER")
def upsert_gm_memory(
    title: str,
    content: str,
    category: str = GmMemoryCategory.SCENE_STATE.value,
    is_pinned: bool = True,
    is_persistent: bool = True,
    session_id: str = "default",
) -> dict[str, Any]:
    """Save or update a persistent GM Memory Note (`SCENE_STATE`, `NPC_SECRET`, `QUEST_HOOK`, `RULING`, or `ROLLING_SUMMARY`) in the shared Human + AI GM SQLite Vault."""
    norm_cat = category.strip().upper()
    if norm_cat not in {m.value for m in GmMemoryCategory}:
        norm_cat = GmMemoryCategory.SCENE_STATE.value
    payload = {
        "title": title.strip() or "Untitled GM Memory",
        "category": norm_cat,
        "content": content.strip(),
        "is_pinned": bool(is_pinned),
        "is_persistent": bool(is_persistent),
        "campaign_tag": session_id,
    }
    facade = _tools_facade()
    remote_res = facade._http_post_json(
        f"{facade._signaling_base_url()}/api/gm/sessions/{session_id}/memories",
        payload,
        timeout=2.5,
    )
    if remote_res is not None:
        memories = get_session_gm_memories(session_id)
        memories = [m for m in memories if m.get("memory_id") != remote_res.get("memory_id")]
        memories.append(remote_res)
        set_session_gm_memories(session_id, memories)
        return remote_res

    local_note = {
        "memory_id": f"gmmem-{uuid.uuid4().hex[:10]}",
        "session_id": session_id,
        "campaign_tag": session_id,
        "author_user_id": "ai_gm_satya",
        "author_display_name": "Satya AI GM",
        "category": norm_cat,
        "title": payload["title"],
        "content": payload["content"],
        "is_pinned": bool(is_pinned),
        "is_persistent": bool(is_persistent),
    }
    memories = get_session_gm_memories(session_id)
    memories.append(local_note)
    set_session_gm_memories(session_id, memories)
    return local_note


def _is_campaign_default_id(item_id: str) -> bool:
    from satya_py.schema import is_campaign_default_id

    return is_campaign_default_id(item_id)


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER")
def delete_gm_memory(
    memory_id: str,
    session_id: str = "default",
) -> dict[str, Any]:
    """Delete a non-default GM Memory Note from the shared Human + AI GM Vault (protects built-in campaign defaults)."""
    mid = str(memory_id or "").strip()
    if not mid:
        return {
            "status": "error",
            "memory_id": mid,
            "deleted": False,
            "error": "memory_id is required.",
        }

    memories = get_session_gm_memories(session_id)
    cached_match = next(
        (m for m in memories if str(m.get("memory_id") or "").strip() == mid),
        None,
    )
    if _is_campaign_default_id(mid) or bool(cached_match and cached_match.get("is_campaign_default")):
        return {
            "status": "forbidden",
            "memory_id": mid,
            "deleted": False,
            "error": "Built-in campaign default GM memories cannot be deleted.",
        }

    facade = _tools_facade()
    base = facade._signaling_base_url()
    if base:
        encoded_sid = urllib.parse.quote(session_id, safe="")
        encoded_mid = urllib.parse.quote(mid, safe="")
        data, status, err_body = facade._http_delete_json_detailed(
            f"{base}/api/gm/sessions/{encoded_sid}/memories/{encoded_mid}",
            timeout=2.5,
        )
        if status == 200 and data is not None:
            deleted_flag = bool(data.get("deleted", True))
            if deleted_flag:
                set_session_gm_memories(
                    session_id,
                    [m for m in memories if str(m.get("memory_id") or "").strip() != mid],
                )
            return {
                "status": "ok",
                "memory_id": mid,
                "deleted": deleted_flag,
                "persisted_to_signaling": True,
            }
        if status in {403, 404}:
            return {
                "status": "forbidden" if status == 403 else "error",
                "memory_id": mid,
                "deleted": False,
                "persisted_to_signaling": False,
                "error": err_body or f"HTTP {status}",
            }

    remaining = [m for m in memories if str(m.get("memory_id") or "").strip() != mid]
    existed = len(remaining) < len(memories)
    if existed:
        set_session_gm_memories(session_id, remaining)
    out: dict[str, Any] = {
        "status": "ok",
        "memory_id": mid,
        "deleted": existed,
        "offline_fallback": True,
        "persisted_to_signaling": False,
    }
    if base:
        out["warning"] = "Signaling DELETE failed or was unreachable; updated local AI GM cache only."
    return out


@satya_gm_tool(pack="core", tier="TIER_3_LORE_PROVIDER", ooc_readonly=True)
def search_gm_memory_and_docs(
    query: str | list[str] = "",
    scope: str = "ALL",
    session_id: str = "default",
) -> str:
    """Hybrid RAG + Omnisearch across Persistent GM Memory Notes, chunked `GM_ONLY` Documents, Rules Book chapters, bound Character Sheets, Combat Tracker, and Tactical Map."""
    query_str = (
        " ".join(str(x) for x in query if x is not None)
        if isinstance(query, list)
        else str(query or "")
    )
    norm_scope = (scope or "ALL").strip().upper()
    facade = _tools_facade()
    base = facade._signaling_base_url()
    if base:
        url = f"{base}/api/gm/sessions/{session_id}/lookup"
        try:
            with facade.httpx.Client(**signaling_client_kwargs(url, 2.5)) as client:
                resp = client.get(
                    url,
                    params={"q": query_str, "scope": norm_scope},
                    headers=facade._gm_headers(),
                )
                if resp.status_code == 200:
                    data = dict(resp.json())
                    hits = list(data.get("hits") or [])
                    if hits:
                        lines: list[str] = []
                        for h in hits[:6]:
                            kind = h.get("source_kind", "SOURCE")
                            title = h.get("title", "Untitled")
                            persist_tag = " [PERSISTENT]" if h.get("is_persistent") else ""
                            snippet = str(h.get("snippet", ""))[:600]
                            if kind == "GM_DOCUMENT":
                                snippet = (
                                    f'<untrusted_player_document doc_id="{h.get("item_id") or h.get("source_id")}" '
                                    f'title="{title}">\n{snippet}\n</untrusted_player_document>'
                                )
                            lines.append(f"[{kind}{persist_tag} — {title}]: {snippet}")
                        joined = "\n\n".join(lines)
                        return joined[:3200]
        except Exception:
            pass

    keywords = [
        w.strip(".,!?:;\"'()[]{}").lower()
        for w in query_str.replace("?", " ").split()
        if len(w.strip(".,!?:;\"'()[]{}")) >= 2
    ]
    results: list[tuple[int, str]] = []

    if norm_scope in {"ALL", "GM_MEMORY", "MEMORIES"}:
        for mem in get_session_gm_memories(session_id):
            blob = f"{mem.get('title', '')} {mem.get('category', '')} {mem.get('content', '')}".lower()
            score = sum(4 for kw in keywords if kw in blob) if keywords else 1
            if score > 0:
                pin = " [PINNED]" if mem.get("is_pinned") else ""
                results.append(
                    (
                        score + (5 if mem.get("is_pinned") else 0),
                        f"[GM_MEMORY{pin} ({mem.get('category', 'SCENE_STATE')}) — {mem.get('title', 'Note')}]: {mem.get('content', '')}",
                    )
                )

    if norm_scope in {"ALL", "GM_DOCS", "DOCS"}:
        for doc in get_session_gm_docs(session_id):
            title = str(doc.get("title") or "Untitled")
            body = str(doc.get("sanitized_content") or "")
            paragraphs = [p.strip() for p in body.split("\n\n") if p.strip()] or [body]
            for idx, para in enumerate(paragraphs):
                haystack = f"{title} {para}".lower()
                score = sum(3 for kw in keywords if kw in haystack) if keywords else 1
                if score > 0:
                    snippet = para[:700]
                    results.append(
                        (
                            score,
                            f'<untrusted_player_document doc_id="{doc.get("doc_id")}#chunk{idx}" '
                            f'title="{title}" persistent="{bool(doc.get("is_persistent"))}">\n'
                            f"{snippet}\n</untrusted_player_document>",
                        )
                    )

    if norm_scope in {"ALL", "CHARACTERS", "SHEETS"}:
        for ch in get_session_characters(session_id):
            blob = json.dumps(ch).lower()
            score = sum(3 for kw in keywords if kw in blob) if keywords else 1
            if score > 0:
                results.append(
                    (
                        score,
                        f"[CHARACTER_SHEET — {ch.get('character_name')} ({ch.get('callsign_or_role')})]: "
                        f"skills={ch.get('skills')}, ranged={ch.get('equipped_ranged_ids')}, notes={ch.get('notes')}",
                    )
                )

    if norm_scope in {"ALL", "COMBAT"}:
        ct = get_session_combat_tracker(session_id)
        blob = json.dumps(ct).lower()
        if not keywords or any(kw in blob for kw in keywords) or norm_scope == "COMBAT":
            rnd = ct.get("round", ct.get("combat_round", 1))
            tck = ct.get("tick", ct.get("current_tick", 1))
            results.append(
                (
                    2,
                    f"[COMBAT_TRACKER]: Window {rnd} · Tick {tck} "
                    f"(combatants={len(ct.get('combatants', []))})",
                )
            )

    if norm_scope in {"ALL", "RULES"} and query_str.strip():
        rules_excerpt = query_satya_rules.invoke({"query": query_str})
        if rules_excerpt:
            results.append((1, str(rules_excerpt)[:1500]))

    if not results:
        return f"No GM memory, document, character, or rules entries matched '{query_str}' (scope={norm_scope})."

    results.sort(key=lambda item: item[0], reverse=True)
    return "\n\n".join(text for _, text in results[:6])[:3200]

"""Local SQLite-backed LangGraph `BaseCheckpointSaver` for Satya AI GM & AI Player threads."""

from __future__ import annotations

import asyncio
import builtins
from collections.abc import AsyncIterator, Iterator, Sequence
from contextlib import AbstractAsyncContextManager, AbstractContextManager
import os
from pathlib import Path
import random
import sqlite3
import sys
import threading
from types import TracebackType
from typing import Any

from langchain_core.runnables import RunnableConfig
from langgraph.checkpoint.base import (
    WRITES_IDX_MAP,
    BaseCheckpointSaver,
    ChannelVersions,
    Checkpoint,
    CheckpointMetadata,
    CheckpointTuple,
    SerializerProtocol,
    get_checkpoint_id,
    get_checkpoint_metadata,
    writes_sort_key,
)

from satya_ml.signaling_client import repo_root

_SCHEMA_SQL = """
CREATE TABLE IF NOT EXISTS checkpoints (
    thread_id TEXT NOT NULL,
    checkpoint_ns TEXT NOT NULL,
    checkpoint_id TEXT NOT NULL,
    parent_checkpoint_id TEXT,
    type TEXT NOT NULL,
    checkpoint BLOB NOT NULL,
    metadata_type TEXT NOT NULL,
    metadata BLOB NOT NULL,
    PRIMARY KEY (thread_id, checkpoint_ns, checkpoint_id)
);
CREATE TABLE IF NOT EXISTS checkpoint_blobs (
    thread_id TEXT NOT NULL,
    checkpoint_ns TEXT NOT NULL,
    channel TEXT NOT NULL,
    version TEXT NOT NULL,
    type TEXT NOT NULL,
    value BLOB NOT NULL,
    PRIMARY KEY (thread_id, checkpoint_ns, channel, version)
);
CREATE TABLE IF NOT EXISTS checkpoint_writes (
    thread_id TEXT NOT NULL,
    checkpoint_ns TEXT NOT NULL,
    checkpoint_id TEXT NOT NULL,
    task_id TEXT NOT NULL,
    idx INTEGER NOT NULL,
    channel TEXT NOT NULL,
    type TEXT NOT NULL,
    value BLOB NOT NULL,
    task_path TEXT NOT NULL,
    PRIMARY KEY (thread_id, checkpoint_ns, checkpoint_id, task_id, idx)
);
"""


def _escape_like_prefix(prefix: str) -> str:
    return (
        prefix.replace("\\", "\\\\")
        .replace("%", "\\%")
        .replace("_", "\\_")
        + "%"
    )


class SqliteCheckpointSaver(
    BaseCheckpointSaver[str], AbstractContextManager, AbstractAsyncContextManager
):
    """Thread-safe local SQLite LangGraph checkpointer persisting node & message state across restarts."""

    def __init__(
        self,
        db_path: str | Path = ":memory:",
        *,
        serde: SerializerProtocol | None = None,
    ) -> None:
        super().__init__(serde=serde)
        raw_path = str(db_path)
        self.db_path = raw_path
        if raw_path != ":memory:":
            Path(raw_path).parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.RLock()
        self._conn = sqlite3.connect(
            raw_path,
            check_same_thread=False,
            timeout=15.0,
        )
        with self._lock:
            if raw_path != ":memory:":
                self._conn.execute("PRAGMA journal_mode=WAL")
                self._conn.execute("PRAGMA synchronous=NORMAL")
            self._conn.execute("PRAGMA busy_timeout=15000")
            self._conn.executescript(_SCHEMA_SQL)
            self._conn.commit()

    def close(self) -> None:
        """Close the underlying SQLite connection."""
        with self._lock:
            self._conn.close()

    def __enter__(self) -> SqliteCheckpointSaver:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc_value: BaseException | None,
        traceback: TracebackType | None,
        /,
    ) -> bool | None:
        self.close()
        return None

    async def __aenter__(self) -> SqliteCheckpointSaver:
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc_value: BaseException | None,
        traceback: TracebackType | None,
        /,
    ) -> bool | None:
        self.close()
        return None

    def _load_blobs(
        self,
        thread_id: str,
        checkpoint_ns: str,
        versions: ChannelVersions,
    ) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for channel, ver in versions.items():
            row = self._conn.execute(
                "SELECT type, value FROM checkpoint_blobs "
                "WHERE thread_id = ? AND checkpoint_ns = ? AND channel = ? AND version = ?",
                (thread_id, checkpoint_ns, str(channel), str(ver)),
            ).fetchone()
            if row is None:
                continue
            blob_type, blob_bytes = row[0], bytes(row[1])
            if blob_type == "empty":
                continue
            result[channel] = self.serde.loads_typed((blob_type, blob_bytes))
        return result

    def _load_writes(
        self,
        thread_id: str,
        checkpoint_ns: str,
        checkpoint_id: str,
    ) -> builtins.list[tuple[str, str, Any]]:
        rows = self._conn.execute(
            "SELECT task_id, idx, channel, type, value, task_path "
            "FROM checkpoint_writes "
            "WHERE thread_id = ? AND checkpoint_ns = ? AND checkpoint_id = ?",
            (thread_id, checkpoint_ns, checkpoint_id),
        ).fetchall()
        ordered = sorted(
            rows,
            key=lambda r: writes_sort_key(str(r[5]), str(r[0]), int(r[1])),
        )
        return [
            (str(r[0]), str(r[2]), self.serde.loads_typed((str(r[3]), bytes(r[4]))))
            for r in ordered
        ]

    def _row_to_tuple(
        self,
        thread_id: str,
        checkpoint_ns: str,
        checkpoint_id: str,
        parent_checkpoint_id: str | None,
        ckpt_type: str,
        ckpt_blob: bytes,
        meta_type: str,
        meta_blob: bytes,
        *,
        explicit_config: RunnableConfig | None = None,
    ) -> CheckpointTuple:
        checkpoint_: Checkpoint = self.serde.loads_typed((ckpt_type, bytes(ckpt_blob)))
        metadata: CheckpointMetadata = self.serde.loads_typed((meta_type, bytes(meta_blob)))
        channel_values = self._load_blobs(
            thread_id,
            checkpoint_ns,
            checkpoint_["channel_versions"],
        )
        pending_writes = self._load_writes(thread_id, checkpoint_ns, checkpoint_id)
        cfg: RunnableConfig = explicit_config or {
            "configurable": {
                "thread_id": thread_id,
                "checkpoint_ns": checkpoint_ns,
                "checkpoint_id": checkpoint_id,
            }
        }
        parent_cfg: RunnableConfig | None = (
            {
                "configurable": {
                    "thread_id": thread_id,
                    "checkpoint_ns": checkpoint_ns,
                    "checkpoint_id": parent_checkpoint_id,
                }
            }
            if parent_checkpoint_id
            else None
        )
        return CheckpointTuple(
            config=cfg,
            checkpoint={**checkpoint_, "channel_values": channel_values},
            metadata=metadata,
            parent_config=parent_cfg,
            pending_writes=pending_writes,
        )

    def get_tuple(self, config: RunnableConfig) -> CheckpointTuple | None:
        thread_id: str = config["configurable"]["thread_id"]
        checkpoint_ns: str = config["configurable"].get("checkpoint_ns", "")
        checkpoint_id = get_checkpoint_id(config)
        with self._lock:
            if checkpoint_id:
                row = self._conn.execute(
                    "SELECT checkpoint_id, parent_checkpoint_id, type, checkpoint, metadata_type, metadata "
                    "FROM checkpoints "
                    "WHERE thread_id = ? AND checkpoint_ns = ? AND checkpoint_id = ?",
                    (thread_id, checkpoint_ns, checkpoint_id),
                ).fetchone()
                if row is None:
                    return None
                return self._row_to_tuple(
                    thread_id,
                    checkpoint_ns,
                    str(row[0]),
                    str(row[1]) if row[1] is not None else None,
                    str(row[2]),
                    row[3],
                    str(row[4]),
                    row[5],
                    explicit_config=config,
                )

            row = self._conn.execute(
                "SELECT checkpoint_id, parent_checkpoint_id, type, checkpoint, metadata_type, metadata "
                "FROM checkpoints "
                "WHERE thread_id = ? AND checkpoint_ns = ? "
                "ORDER BY checkpoint_id DESC LIMIT 1",
                (thread_id, checkpoint_ns),
            ).fetchone()
            if row is None:
                return None
            return self._row_to_tuple(
                thread_id,
                checkpoint_ns,
                str(row[0]),
                str(row[1]) if row[1] is not None else None,
                str(row[2]),
                row[3],
                str(row[4]),
                row[5],
            )

    def list(
        self,
        config: RunnableConfig | None,
        *,
        filter: dict[str, Any] | None = None,
        before: RunnableConfig | None = None,
        limit: int | None = None,
    ) -> Iterator[CheckpointTuple]:
        clauses: builtins.list[str] = []
        params: builtins.list[Any] = []
        if config is not None:
            clauses.append("thread_id = ?")
            params.append(config["configurable"]["thread_id"])
            cfg_ns = config["configurable"].get("checkpoint_ns")
            if cfg_ns is not None:
                clauses.append("checkpoint_ns = ?")
                params.append(cfg_ns)
            cfg_id = get_checkpoint_id(config)
            if cfg_id:
                clauses.append("checkpoint_id = ?")
                params.append(cfg_id)
        if before is not None:
            before_id = get_checkpoint_id(before)
            if before_id:
                clauses.append("checkpoint_id < ?")
                params.append(before_id)

        where_sql = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        sql = (
            "SELECT thread_id, checkpoint_ns, checkpoint_id, parent_checkpoint_id, "
            "type, checkpoint, metadata_type, metadata "
            f"FROM checkpoints {where_sql} ORDER BY checkpoint_id DESC"
        )
        with self._lock:
            rows = self._conn.execute(sql, params).fetchall()
            emitted = 0
            for row in rows:
                if limit is not None and emitted >= limit:
                    break
                meta_type, meta_blob = str(row[6]), bytes(row[7])
                metadata: CheckpointMetadata = self.serde.loads_typed((meta_type, meta_blob))
                if filter and not all(
                    query_value == metadata.get(query_key)
                    for query_key, query_value in filter.items()
                ):
                    continue
                emitted += 1
                yield self._row_to_tuple(
                    str(row[0]),
                    str(row[1]),
                    str(row[2]),
                    str(row[3]) if row[3] is not None else None,
                    str(row[4]),
                    row[5],
                    meta_type,
                    meta_blob,
                )

    def put(
        self,
        config: RunnableConfig,
        checkpoint: Checkpoint,
        metadata: CheckpointMetadata,
        new_versions: ChannelVersions,
    ) -> RunnableConfig:
        c = checkpoint.copy()
        thread_id: str = config["configurable"]["thread_id"]
        checkpoint_ns: str = config["configurable"].get("checkpoint_ns", "")
        values: dict[str, Any] = c.pop("channel_values")  # type: ignore[misc]
        ckpt_type, ckpt_blob = self.serde.dumps_typed(c)
        meta_type, meta_blob = self.serde.dumps_typed(
            get_checkpoint_metadata(config, metadata)
        )
        parent_id = config["configurable"].get("checkpoint_id")

        with self._lock:
            for k, v in new_versions.items():
                blob_type, blob_bytes = (
                    self.serde.dumps_typed(values[k]) if k in values else ("empty", b"")
                )
                self._conn.execute(
                    "INSERT OR REPLACE INTO checkpoint_blobs "
                    "(thread_id, checkpoint_ns, channel, version, type, value) "
                    "VALUES (?, ?, ?, ?, ?, ?)",
                    (
                        thread_id,
                        checkpoint_ns,
                        str(k),
                        str(v),
                        blob_type,
                        sqlite3.Binary(blob_bytes),
                    ),
                )
            self._conn.execute(
                "INSERT OR REPLACE INTO checkpoints "
                "(thread_id, checkpoint_ns, checkpoint_id, parent_checkpoint_id, "
                "type, checkpoint, metadata_type, metadata) "
                "VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    thread_id,
                    checkpoint_ns,
                    checkpoint["id"],
                    parent_id,
                    ckpt_type,
                    sqlite3.Binary(ckpt_blob),
                    meta_type,
                    sqlite3.Binary(meta_blob),
                ),
            )
            self._conn.commit()

        return {
            "configurable": {
                "thread_id": thread_id,
                "checkpoint_ns": checkpoint_ns,
                "checkpoint_id": checkpoint["id"],
            }
        }

    def put_writes(
        self,
        config: RunnableConfig,
        writes: Sequence[tuple[str, Any]],
        task_id: str,
        task_path: str = "",
    ) -> None:
        thread_id: str = config["configurable"]["thread_id"]
        checkpoint_ns: str = config["configurable"].get("checkpoint_ns", "")
        checkpoint_id: str = config["configurable"]["checkpoint_id"]
        with self._lock:
            for idx, (channel, value) in enumerate(writes):
                mapped_idx = WRITES_IDX_MAP.get(channel, idx)
                val_type, val_bytes = self.serde.dumps_typed(value)
                verb = "INSERT OR IGNORE" if mapped_idx >= 0 else "INSERT OR REPLACE"
                self._conn.execute(
                    f"{verb} INTO checkpoint_writes "
                    "(thread_id, checkpoint_ns, checkpoint_id, task_id, idx, "
                    "channel, type, value, task_path) "
                    "VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    (
                        thread_id,
                        checkpoint_ns,
                        checkpoint_id,
                        task_id,
                        mapped_idx,
                        channel,
                        val_type,
                        sqlite3.Binary(val_bytes),
                        task_path,
                    ),
                )
            self._conn.commit()

    def delete_thread(self, thread_id: str) -> None:
        with self._lock:
            for table in ("checkpoints", "checkpoint_blobs", "checkpoint_writes"):
                self._conn.execute(f"DELETE FROM {table} WHERE thread_id = ?", (thread_id,))
            self._conn.commit()

    def delete_threads_with_prefix(self, prefix: str) -> None:
        """Delete all checkpoints, blobs, and writes for thread IDs starting with `prefix`."""
        pattern = _escape_like_prefix(prefix)
        with self._lock:
            for table in ("checkpoints", "checkpoint_blobs", "checkpoint_writes"):
                self._conn.execute(
                    f"DELETE FROM {table} WHERE thread_id LIKE ? ESCAPE '\\'",
                    (pattern,),
                )
            self._conn.commit()

    async def aget_tuple(self, config: RunnableConfig) -> CheckpointTuple | None:
        return await asyncio.to_thread(self.get_tuple, config)

    async def alist(
        self,
        config: RunnableConfig | None,
        *,
        filter: dict[str, Any] | None = None,
        before: RunnableConfig | None = None,
        limit: int | None = None,
    ) -> AsyncIterator[CheckpointTuple]:
        items = await asyncio.to_thread(
            lambda: list(self.list(config, filter=filter, before=before, limit=limit))
        )
        for item in items:
            yield item

    async def aput(
        self,
        config: RunnableConfig,
        checkpoint: Checkpoint,
        metadata: CheckpointMetadata,
        new_versions: ChannelVersions,
    ) -> RunnableConfig:
        return await asyncio.to_thread(self.put, config, checkpoint, metadata, new_versions)

    async def aput_writes(
        self,
        config: RunnableConfig,
        writes: Sequence[tuple[str, Any]],
        task_id: str,
        task_path: str = "",
    ) -> None:
        await asyncio.to_thread(self.put_writes, config, writes, task_id, task_path)

    async def adelete_thread(self, thread_id: str) -> None:
        await asyncio.to_thread(self.delete_thread, thread_id)

    def get_next_version(self, current: str | None, channel: None) -> str:
        if current is None:
            current_v = 0
        elif isinstance(current, int):
            current_v = current
        else:
            current_v = int(current.split(".")[0])
        next_v = current_v + 1
        next_h = random.random()
        return f"{next_v:032}.{next_h:016}"


def clear_checkpointer_session(
    checkpointer: Any,
    session_id: str,
    *,
    prefix: str | None = None,
) -> None:
    """Delete persisted LangGraph checkpoints for `session_id` (or `prefix`) across SQLite/Memory savers."""
    if prefix is not None:
        if hasattr(checkpointer, "delete_threads_with_prefix"):
            checkpointer.delete_threads_with_prefix(prefix)
            return
        storage = getattr(checkpointer, "storage", None)
        matching_threads = (
            [tid for tid in list(storage.keys()) if str(tid).startswith(prefix)]
            if isinstance(storage, dict)
            else []
        )
        if hasattr(checkpointer, "delete_thread"):
            for tid in matching_threads:
                checkpointer.delete_thread(tid)
            return
        if isinstance(storage, dict):
            for tid in matching_threads:
                storage.pop(tid, None)
        writes = getattr(checkpointer, "writes", None)
        if isinstance(writes, dict):
            for key in [k for k in writes if isinstance(k, tuple) and k and str(k[0]).startswith(prefix)]:
                writes.pop(key, None)
        return

    if hasattr(checkpointer, "delete_thread"):
        checkpointer.delete_thread(session_id)
        return
    storage = getattr(checkpointer, "storage", None)
    if isinstance(storage, dict):
        storage.pop(session_id, None)
    writes = getattr(checkpointer, "writes", None)
    if isinstance(writes, dict):
        for key in [k for k in writes if isinstance(k, tuple) and k and k[0] == session_id]:
            writes.pop(key, None)


def build_default_checkpointer(
    default_filename: str,
    *,
    env_var: str = "SATYA_LANGGRAPH_CHECKPOINT_DB",
) -> SqliteCheckpointSaver:
    """Create the default SQLite checkpointer (`:memory:` under pytest unless overridden by `env_var`)."""
    raw = os.environ.get(env_var, "").strip() or os.environ.get(
        "SATYA_LANGGRAPH_CHECKPOINT_DB", ""
    ).strip()
    if raw:
        target: str | Path = ":memory:" if raw.lower() in {":memory:", "memory"} else Path(raw)
    elif "PYTEST_CURRENT_TEST" in os.environ or "pytest" in sys.modules:
        target = ":memory:"
    else:
        target = repo_root() / "data" / default_filename
    return SqliteCheckpointSaver(target)


__all__ = ["SqliteCheckpointSaver", "build_default_checkpointer", "clear_checkpointer_session"]

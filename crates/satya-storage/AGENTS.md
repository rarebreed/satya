# `satya-storage` Agent Coding & Architecture Rules

Activate [`satya-rust-workspace`](../../.agents/skills/satya-rust-workspace/SKILL.md) before modifying `crates/satya-config` or `crates/satya-storage`.

1. **Single Source of Truth with `satya-schema`, `satya-config`, & Offline `StorageConfig::default()`**:
   - Runtime configuration (`StorageConfig`, `AiGmConfig`, and companion TOML loaders for `config/storage.toml` and `config/ai.toml`) lives in lightweight [`crates/satya-config`](../satya-config/Cargo.toml) (zero `apache-avro`, `object_store`, or `tokio`) and is re-exported cleanly by `satya-storage`.
   - Consume `satya_schema::{topics, subjects}`, 15-byte `WireFrameHeader` (`WIRE_HEADER_LEN`), and domain events directly from `satya-schema`—never duplicate schema IDs or topic strings locally.
   - Keep `#[serde(default)]` deserialization on `StorageConfig` and `AiGmConfig` so `StorageConfig::default()` runs deterministically offline without external services.
2. **Offset-Tracked Embedded Iggy WAL & Snappy `.avro` Batch Invariants**:
   - Encode every published event with `SchemaRegistry::encode_framed`, publish chat events as `ChatMessageEventV2` (Avro v2), append to the embedded Apache Iggy WAL (`partition_0.iggylog`), group `flush_topic` micro-batches by `schema_id`, and flush into Snappy `.avro` Object Containers (`batch_{start_offset:010}_{end_offset:010}.avro`) carrying `satya.stream`, `satya.topic`, `satya.partition_id`, `satya.start_offset`, `satya.end_offset`, `satya.schema_id`, `satya.schema_version`, and `satya.schema_fingerprint_crc64` file metadata.
   - Derive active topic schema versions dynamically from `SchemaRegistry` rather than hardcoding version integers, and keep `flush_topic` grouping buffered records by `schema_id` so in-flight schema upgrades (e.g., `v1` -> `v2`) never emit mixed-schema `.avro` containers.

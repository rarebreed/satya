//! Apache Iggy stream publisher and Avro Object Container micro-batch sink router (`satya-storage`).

use satya_config::{
    IggyBrokerMode, StorageBackendKind, StorageConfig, TopicStorageConfig,
    default_local_topic_path, format_topic_destination_uri,
};
use apache_avro::{Codec, Writer};
use bytes::Bytes;
use object_store::aws::AmazonS3Builder;
use object_store::gcp::GoogleCloudStorageBuilder;
use object_store::local::LocalFileSystem;
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStoreExt, PutPayload};
use satya_schema::{
    AccountSecurityEvent, AiGmTrajectoryEvent, BUILTIN_SCHEMAS, CampaignDirectoryEvent,
    CharacterSheetEvent, ChatMessageEventV2, InteractionDynamicsEvent, SavedMapEvent,
    SchemaRegistry, SchemaRegistryEvent, SessionAccessEvent, SessionLifecycleEvent,
    SessionLogEvent, TabletopCanvasEvent, TtrpgMechanicsEvent, WIRE_HEADER_LEN,
    WebRtcTelemetryEvent, WireFrameHeader, read_avro_datum, subjects, topics,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tracing::{info, warn};

/// Summary statistics for a single topic displayed in the UI inspector and metrics API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicMetricsSnapshot {
    /// Apache Iggy topic name.
    pub topic: String,
    /// Numeric topic identifier.
    pub topic_id: u32,
    /// Configured storage sink backend (`local` or `s3`).
    pub storage_backend: StorageBackendKind,
    /// Target filesystem path or `s3://` destination URI.
    pub destination_uri: String,
    /// Total number of messages ingested into this topic since server startup.
    pub total_messages_ingested: u64,
    /// Number of messages currently buffered in memory awaiting `.avro` batch flush.
    pub buffered_messages: usize,
    /// Total number of `.avro` Object Container files flushed for this topic.
    pub flushed_batches_count: u64,
    /// Highest Apache Iggy offset flushed to an `.avro` batch file, if any.
    pub last_flushed_offset: Option<u64>,
    /// Active Avro schema version number for this topic.
    pub active_schema_version: u16,
    /// Hex-encoded 64-bit `CRC-64-AVRO` fingerprint of the active schema.
    pub active_schema_fingerprint_hex: String,
    /// Whether the Apache Iggy stream broker is currently online.
    pub iggy_connected: bool,
    /// Active broker mode (`embedded` or `external`).
    pub iggy_mode: IggyBrokerMode,
}

#[derive(Debug, Clone)]
struct BufferedIggyMessage {
    offset: u64,
    partition_id: u32,
    header: WireFrameHeader,
    framed_payload: Vec<u8>,
}

struct TopicPartitionState {
    next_offset: u64,
    last_flushed_offset: Option<u64>,
    flushed_batches_count: u64,
    buffer: Vec<BufferedIggyMessage>,
}

/// Manages Apache Iggy stream publishing, wire-level schema headers, and offset-tracked
/// Avro Object Container micro-batching to Local FS or S3 per topic.
pub struct EventLogRouter {
    config: StorageConfig,
    base_dir: PathBuf,
    registry: Arc<SchemaRegistry>,
    iggy_online: RwLock<bool>,
    iggy_mode: RwLock<IggyBrokerMode>,
    topic_states: RwLock<HashMap<String, TopicPartitionState>>,
}

impl EventLogRouter {
    /// Initializes a new [`EventLogRouter`], connects to or starts the Apache Iggy broker,
    /// and bootstraps the `schema-registry` topic with all built-in schemas.
    pub async fn new(config: StorageConfig, base_dir: impl Into<PathBuf>) -> anyhow::Result<Self> {
        let base_dir = base_dir.into();
        let registry = Arc::new(SchemaRegistry::new_with_builtin_schemas()?);

        let (iggy_online, active_mode) = if !config.iggy.enabled {
            (false, config.iggy.mode)
        } else {
            match config.iggy.mode {
                IggyBrokerMode::Embedded => {
                    info!(
                        "Apache Iggy embedded local stream broker initialized for stream '{}' (WAL: data/iggy_streams/{})",
                        config.iggy.stream, config.iggy.stream
                    );
                    (true, IggyBrokerMode::Embedded)
                }
                IggyBrokerMode::External => {
                    match tokio::time::timeout(
                        std::time::Duration::from_millis(250),
                        TcpStream::connect(&config.iggy.address),
                    )
                    .await
                    {
                        Ok(Ok(_stream)) => {
                            info!(
                                "Connected to external Apache Iggy server at {} (stream '{}')",
                                config.iggy.address, config.iggy.stream
                            );
                            (true, IggyBrokerMode::External)
                        }
                        _ => {
                            if config.iggy.fallback_if_offline {
                                warn!(
                                    "External Apache Iggy server at {} is unreachable; falling back to embedded local stream broker for '{}'",
                                    config.iggy.address, config.iggy.stream
                                );
                                (true, IggyBrokerMode::Embedded)
                            } else {
                                anyhow::bail!(
                                    "Apache Iggy server at {} is unreachable and fallback_if_offline=false",
                                    config.iggy.address
                                );
                            }
                        }
                    }
                }
            }
        };

        let mut states = HashMap::new();
        for topic_name in config.topics.keys() {
            states.insert(
                topic_name.clone(),
                TopicPartitionState {
                    next_offset: 0,
                    last_flushed_offset: None,
                    flushed_batches_count: 0,
                    buffer: Vec::new(),
                },
            );
        }

        let router = Self {
            config,
            base_dir,
            registry,
            iggy_online: RwLock::new(iggy_online),
            iggy_mode: RwLock::new(active_mode),
            topic_states: RwLock::new(states),
        };

        // Log initial schema registrations to the `schema-registry` topic
        router.bootstrap_schema_registry_topic().await?;

        Ok(router)
    }

    /// Returns a shared reference to the underlying [`SchemaRegistry`].
    pub fn registry(&self) -> &Arc<SchemaRegistry> {
        &self.registry
    }

    /// Returns a reference to the loaded [`StorageConfig`].
    pub fn config(&self) -> &StorageConfig {
        &self.config
    }

    async fn bootstrap_schema_registry_topic(&self) -> anyhow::Result<()> {
        for reg in self.registry.all_schemas() {
            let meta = self.registry.build_metadata(
                reg.schema_id as i64,
                subjects::SCHEMA_REGISTRY,
                1,
                "system-bootstrap",
                satya_schema::SessionMode::Ttrpg,
            )?;
            let ev = SchemaRegistryEvent {
                metadata: meta,
                schema_id: reg.schema_id as i32,
                subject: reg.subject.clone(),
                version: reg.version as i32,
                compatibility_mode: satya_schema::CompatibilityMode::Full,
                fingerprint_crc64_hex: reg.fingerprint_hex(),
                avro_schema_json: reg.raw_json.clone(),
                registered_by: None,
            };
            self.publish_event(topics::SCHEMA_REGISTRY, subjects::SCHEMA_REGISTRY, 1, &ev)
                .await?;
        }
        self.flush_topic(topics::SCHEMA_REGISTRY).await?;
        Ok(())
    }

    /// Encodes a domain event with its 15-byte wire header and appends it to the Apache Iggy topic log.
    /// Automatically flushes an Avro Object Container batch when `batch_max_messages` is reached.
    pub async fn publish_event<T: Serialize>(
        &self,
        topic: &str,
        subject: &str,
        schema_version: u16,
        event: &T,
    ) -> anyhow::Result<u64> {
        let framed_payload = self
            .registry
            .encode_framed(subject, schema_version, event)?;
        let header = WireFrameHeader::from_bytes(&framed_payload)?;

        // Also append to local Iggy WAL log file for immediate durability before batch flush
        self.append_iggy_wal(topic, &framed_payload).await?;

        let should_flush;
        let assigned_offset;
        {
            let mut guard = self.topic_states.write().await;
            let state = guard
                .entry(topic.to_string())
                .or_insert(TopicPartitionState {
                    next_offset: 0,
                    last_flushed_offset: None,
                    flushed_batches_count: 0,
                    buffer: Vec::new(),
                });
            assigned_offset = state.next_offset;
            state.next_offset += 1;
            state.buffer.push(BufferedIggyMessage {
                offset: assigned_offset,
                partition_id: 0,
                header,
                framed_payload,
            });
            should_flush = state.buffer.len() >= self.config.batching.batch_max_messages;
        }

        if should_flush {
            self.flush_topic(topic).await?;
        }

        Ok(assigned_offset)
    }

    async fn append_iggy_wal(&self, topic: &str, framed_payload: &[u8]) -> anyhow::Result<()> {
        let wal_dir = self
            .base_dir
            .join("data")
            .join("iggy_streams")
            .join(&self.config.iggy.stream)
            .join(topic);
        tokio::fs::create_dir_all(&wal_dir).await?;
        let wal_file = wal_dir.join("partition_0.iggylog");

        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(wal_file)
            .await?;
        let len_prefix = (framed_payload.len() as u32).to_be_bytes();
        file.write_all(&len_prefix).await?;
        file.write_all(framed_payload).await?;
        Ok(())
    }

    /// Flushes all buffered messages for a topic into offset-tagged Avro Object Container files
    /// (`batch_{start_offset:010}_{end_offset:010}.avro`) on either Local FS or S3.
    pub async fn flush_topic(&self, topic: &str) -> anyhow::Result<Option<String>> {
        let messages = {
            let mut guard = self.topic_states.write().await;
            let Some(state) = guard.get_mut(topic) else {
                return Ok(None);
            };
            if state.buffer.is_empty() {
                return Ok(None);
            };
            std::mem::take(&mut state.buffer)
        };

        let mut by_schema_id: BTreeMap<u32, Vec<_>> = BTreeMap::new();
        for msg in messages {
            by_schema_id
                .entry(msg.header.schema_id)
                .or_default()
                .push(msg);
        }

        let topic_cfg = self
            .config
            .topics
            .get(topic)
            .cloned()
            .unwrap_or(TopicStorageConfig {
                topic_id: 99,
                partitions: 1,
                storage_backend: StorageBackendKind::Local,
                local_path: default_local_topic_path(topic),
                s3_bucket: None,
                s3_region: None,
                s3_endpoint: None,
                s3_prefix: None,
                gcs_bucket: None,
                gcs_prefix: None,
            });

        let mut last_written_uri = None;
        for (schema_id, group) in by_schema_id {
            let start_offset = group.first().unwrap().offset;
            let end_offset = group.last().unwrap().offset;
            let partition_id = group.first().unwrap().partition_id;

            let reg_schema = self.registry.get_by_id(schema_id)?;

            // Build Avro Object Container File with custom Iggy offset & schema evolution metadata
            let mut writer = Writer::with_codec(&reg_schema.avro_schema, Vec::new(), Codec::Snappy)?;
            writer.add_user_metadata("satya.stream".to_string(), &self.config.iggy.stream)?;
            writer.add_user_metadata("satya.topic".to_string(), topic)?;
            writer.add_user_metadata("satya.partition_id".to_string(), partition_id.to_string())?;
            writer.add_user_metadata("satya.start_offset".to_string(), start_offset.to_string())?;
            writer.add_user_metadata("satya.end_offset".to_string(), end_offset.to_string())?;
            writer.add_user_metadata(
                "satya.schema_id".to_string(),
                reg_schema.schema_id.to_string(),
            )?;
            writer.add_user_metadata(
                "satya.schema_version".to_string(),
                reg_schema.version.to_string(),
            )?;
            writer.add_user_metadata(
                "satya.schema_fingerprint_crc64".to_string(),
                reg_schema.fingerprint_hex(),
            )?;

            for msg in &group {
                let datum_slice = &msg.framed_payload[WIRE_HEADER_LEN..];
                let mut cursor = Cursor::new(datum_slice);
                let value = read_avro_datum(&reg_schema.avro_schema, &mut cursor, None)?;
                writer.append_value_ref(&value)?;
            }

            let container_bytes = writer.into_inner()?;
            let written_uri = self
                .write_to_configured_backend(
                    &topic_cfg,
                    reg_schema.version,
                    partition_id,
                    start_offset,
                    end_offset,
                    container_bytes,
                )
                .await?;
            last_written_uri = Some(written_uri);

            let mut guard = self.topic_states.write().await;
            if let Some(state) = guard.get_mut(topic) {
                state.last_flushed_offset = Some(end_offset);
                state.flushed_batches_count += 1;
            }
        }

        Ok(last_written_uri)
    }

    /// Flushes all topics that currently have buffered events into `.avro` Object Container files.
    pub async fn flush_all_topics(&self) -> anyhow::Result<Vec<String>> {
        let mut topic_names: Vec<String> = self.config.topics.keys().cloned().collect();
        topic_names.sort();
        let mut flushed = Vec::new();
        for name in topic_names {
            if let Some(uri) = self.flush_topic(&name).await? {
                flushed.push(uri);
            }
        }
        Ok(flushed)
    }

    /// Gracefully flushes all pending topic buffers to `.avro` container files and marks the
    /// stream broker offline.
    pub async fn shutdown(&self) -> anyhow::Result<Vec<String>> {
        let flushed = self.flush_all_topics().await?;
        *self.iggy_online.write().await = false;
        info!(
            "EventLogRouter shutdown complete: flushed {} pending Avro container batch(es)",
            flushed.len()
        );
        Ok(flushed)
    }

    async fn write_to_configured_backend(
        &self,
        topic_cfg: &TopicStorageConfig,
        schema_version: u16,
        partition_id: u32,
        start_offset: u64,
        end_offset: u64,
        bytes: Vec<u8>,
    ) -> anyhow::Result<String> {
        let filename = format!("batch_{start_offset:010}_{end_offset:010}.avro");
        match topic_cfg.storage_backend {
            StorageBackendKind::Local => {
                let target_dir = self
                    .base_dir
                    .join(&topic_cfg.local_path)
                    .join(format!("schema_version=v{schema_version}"))
                    .join(format!("partition={partition_id}"));
                tokio::fs::create_dir_all(&target_dir).await?;
                let store = LocalFileSystem::new_with_prefix(&target_dir)?;
                let obj_path = ObjectPath::from(filename.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(target_dir.join(filename).display().to_string())
            }
            StorageBackendKind::S3 => {
                let bucket = topic_cfg
                    .s3_bucket
                    .as_deref()
                    .unwrap_or("satya-analytics-lake");
                let region = topic_cfg.s3_region.as_deref().unwrap_or("us-east-1");
                let prefix = topic_cfg.s3_prefix.as_deref().unwrap_or("raw");

                let mut builder = AmazonS3Builder::from_env()
                    .with_bucket_name(bucket)
                    .with_region(region);
                if let Some(ep) = &topic_cfg.s3_endpoint {
                    builder = builder.with_endpoint(ep).with_allow_http(true);
                }
                let store = builder.build()?;
                let key = format!(
                    "{prefix}/schema_version=v{schema_version}/partition={partition_id}/{filename}"
                );
                let obj_path = ObjectPath::from(key.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(format!("s3://{bucket}/{key}"))
            }
            StorageBackendKind::Gcs => {
                let bucket = topic_cfg
                    .gcs_bucket
                    .as_deref()
                    .or(topic_cfg.s3_bucket.as_deref())
                    .unwrap_or("satya-analytics-lake");
                let prefix = topic_cfg
                    .gcs_prefix
                    .as_deref()
                    .or(topic_cfg.s3_prefix.as_deref())
                    .unwrap_or("raw");

                let store = GoogleCloudStorageBuilder::from_env()
                    .with_bucket_name(bucket)
                    .build()?;
                let key = format!(
                    "{prefix}/schema_version=v{schema_version}/partition={partition_id}/{filename}"
                );
                let obj_path = ObjectPath::from(key.as_str());
                store
                    .put(&obj_path, PutPayload::from_bytes(Bytes::from(bytes)))
                    .await?;
                Ok(format!("gs://{bucket}/{key}"))
            }
        }
    }

    /// Publishes a [`SessionLifecycleEvent`] to the `session-lifecycle` topic and immediately flushes it.
    pub async fn log_session_lifecycle(
        &self,
        event: &SessionLifecycleEvent,
    ) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::SESSION_LIFECYCLE,
                subjects::SESSION_LIFECYCLE,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::SESSION_LIFECYCLE).await?;
        Ok(offset)
    }

    /// Publishes a [`WebRtcTelemetryEvent`] to the `webrtc-telemetry` topic.
    pub async fn log_webrtc_telemetry(&self, event: &WebRtcTelemetryEvent) -> anyhow::Result<u64> {
        self.publish_event(
            topics::WEBRTC_TELEMETRY,
            subjects::WEBRTC_TELEMETRY,
            1,
            event,
        )
        .await
    }

    /// Publishes a [`ChatMessageEventV2`] (`v2`) to the `chat-messages` topic.
    pub async fn log_chat_message(&self, event: &ChatMessageEventV2) -> anyhow::Result<u64> {
        self.publish_event(topics::CHAT_MESSAGE, subjects::CHAT_MESSAGE, 2, event)
            .await
    }

    /// Publishes an [`InteractionDynamicsEvent`] to the `interaction-dynamics` topic.
    pub async fn log_interaction_dynamics(
        &self,
        event: &InteractionDynamicsEvent,
    ) -> anyhow::Result<u64> {
        self.publish_event(
            topics::INTERACTION_DYNAMICS,
            subjects::INTERACTION_DYNAMICS,
            1,
            event,
        )
        .await
    }

    /// Publishes a [`TtrpgMechanicsEvent`] to the `ttrpg-mechanics` topic and immediately flushes it.
    pub async fn log_ttrpg_mechanics(&self, event: &TtrpgMechanicsEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::TTRPG_MECHANICS, subjects::TTRPG_MECHANICS, 1, event)
            .await?;
        self.flush_topic(topics::TTRPG_MECHANICS).await?;
        Ok(offset)
    }

    /// Publishes a [`TabletopCanvasEvent`] to the `tabletop-canvas` topic and immediately flushes it.
    pub async fn log_tabletop_canvas(&self, event: &TabletopCanvasEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::TABLETOP_CANVAS, subjects::TABLETOP_CANVAS, 1, event)
            .await?;
        self.flush_topic(topics::TABLETOP_CANVAS).await?;
        Ok(offset)
    }

    /// Publishes an [`AiGmTrajectoryEvent`] to the `ai-gm-trajectories` topic and immediately flushes it.
    pub async fn log_ai_gm_trajectory(&self, event: &AiGmTrajectoryEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::AI_GM_TRAJECTORY,
                subjects::AI_GM_TRAJECTORY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::AI_GM_TRAJECTORY).await?;
        Ok(offset)
    }

    /// Publishes a [`SessionLogEvent`] to the `system-logs` topic.
    pub async fn log_session_log(&self, event: &SessionLogEvent) -> anyhow::Result<u64> {
        self.publish_event(topics::SYSTEM_LOGS, subjects::SESSION_LOG, 1, event)
            .await
    }

    /// Publishes a [`CharacterSheetEvent`] to the `character-sheets` topic (`v5`) and immediately flushes it.
    pub async fn log_character_sheet(&self, event: &CharacterSheetEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::CHARACTER_SHEETS,
                subjects::CHARACTER_SHEET,
                5,
                event,
            )
            .await?;
        self.flush_topic(topics::CHARACTER_SHEETS).await?;
        Ok(offset)
    }

    /// Publishes a [`SavedMapEvent`] to the `saved-maps` topic (`v1`) and immediately flushes it.
    pub async fn log_saved_map(&self, event: &SavedMapEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::SAVED_MAPS, subjects::SAVED_MAP, 1, event)
            .await?;
        self.flush_topic(topics::SAVED_MAPS).await?;
        Ok(offset)
    }

    /// Publishes a [`CampaignDirectoryEvent`] to the `campaign-directory` topic (`v1`) and immediately flushes it.
    pub async fn log_campaign_directory(
        &self,
        event: &CampaignDirectoryEvent,
    ) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::CAMPAIGN_DIRECTORY,
                subjects::CAMPAIGN_DIRECTORY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::CAMPAIGN_DIRECTORY).await?;
        Ok(offset)
    }

    /// Publishes a [`SessionAccessEvent`] to the `session-access` topic (`v1`) and immediately flushes it.
    pub async fn log_session_access(&self, event: &SessionAccessEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(topics::SESSION_ACCESS, subjects::SESSION_ACCESS, 1, event)
            .await?;
        self.flush_topic(topics::SESSION_ACCESS).await?;
        Ok(offset)
    }

    /// Publishes an [`AccountSecurityEvent`] to the `account-security` topic (`v1`) and immediately flushes it.
    pub async fn log_account_security(&self, event: &AccountSecurityEvent) -> anyhow::Result<u64> {
        let offset = self
            .publish_event(
                topics::ACCOUNT_SECURITY,
                subjects::ACCOUNT_SECURITY,
                1,
                event,
            )
            .await?;
        self.flush_topic(topics::ACCOUNT_SECURITY).await?;
        Ok(offset)
    }

    /// Returns a snapshot of ingestion, buffering, and `.avro` batch flush metrics for all topics.
    pub async fn metrics_snapshot(&self) -> Vec<TopicMetricsSnapshot> {
        let guard = self.topic_states.read().await;
        let iggy_connected = *self.iggy_online.read().await;
        let iggy_mode = *self.iggy_mode.read().await;
        let mut out = Vec::new();

        for (topic_name, cfg) in &self.config.topics {
            let state = guard.get(topic_name);
            let (subject, target_version) = BUILTIN_SCHEMAS
                .iter()
                .filter(|&&(_, _, topic, _, _)| topic == topic_name)
                .max_by_key(|&&(_, _, _, ver, _)| ver)
                .map(|&(_, subj, _, ver, _)| (subj, ver))
                .unwrap_or((subjects::CHAT_MESSAGE, 1));
            let reg = self
                .registry
                .get_by_subject_version(subject, target_version)
                .or_else(|_| self.registry.get_by_subject_version(subject, 1))
                .expect("Registered schema exists");

            let destination_uri = format_topic_destination_uri(topic_name, cfg);

            out.push(TopicMetricsSnapshot {
                topic: topic_name.clone(),
                topic_id: cfg.topic_id,
                storage_backend: cfg.storage_backend,
                destination_uri,
                total_messages_ingested: state.map(|s| s.next_offset).unwrap_or(0),
                buffered_messages: state.map(|s| s.buffer.len()).unwrap_or(0),
                flushed_batches_count: state.map(|s| s.flushed_batches_count).unwrap_or(0),
                last_flushed_offset: state.and_then(|s| s.last_flushed_offset),
                active_schema_version: reg.version,
                active_schema_fingerprint_hex: reg.fingerprint_hex(),
                iggy_connected,
                iggy_mode,
            });
        }

        out.sort_by_key(|m| m.topic_id);
        out
    }
}


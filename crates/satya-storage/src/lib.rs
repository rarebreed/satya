//! Durable Apache Iggy stream WAL and offset-tracked Apache Avro Object Container
//! micro-batch storage engine (supporting per-topic Local FS, Amazon S3, and Google Cloud Storage sinks).

pub mod router;

pub use router::*;
pub use satya_config as config;
pub use satya_config::*;

#[cfg(test)]
mod tests {
    use super::*;
    use apache_avro::Reader;
    use satya_schema::{
        ChannelContext, ChatMessageEventV2, MessageVisibility, Participant, SessionMode, SessionRole,
        subjects, topics,
    };
    use uuid::Uuid;

    #[tokio::test]
    async fn test_micro_batch_flush_and_avro_header_watermarks() {
        let temp_dir = std::env::temp_dir().join(format!("satya_storage_test_{}", Uuid::new_v4()));
        let mut cfg = StorageConfig::default();
        cfg.batching.batch_max_messages = 3;

        let router = EventLogRouter::new(cfg, &temp_dir).await.unwrap();
        let sender = Participant::human("u-100", "host_elena", "Elena (Host)", SessionRole::Host);
        let recipient = Participant::human(
            "u-200",
            "mark_dev",
            "Mark (Attendee)",
            SessionRole::Participant,
        );

        for i in 0..3 {
            let meta = router
                .registry()
                .build_metadata(
                    i,
                    subjects::CHAT_MESSAGE,
                    1,
                    "meeting-alpha",
                    SessionMode::Meeting,
                )
                .unwrap();
            let ev = ChatMessageEventV2 {
                metadata: meta,
                message_id: Uuid::now_v7().to_string(),
                sender: sender.clone(),
                visibility: MessageVisibility::Private,
                recipients: vec![recipient.clone()],
                channel_context: ChannelContext::MeetingBackchannel,
                reply_to_message_id: None,
                body: format!("Private message #{i}"),
                char_count: 18,
                word_count: 3,
                composition_time_ms: 950,
                is_edited: false,
                sentiment_score: None,
                detected_intent: None,
            };
            router.log_chat_message(&ev).await.unwrap();
        }

        // Because batch_max_messages == 3, `chat-messages` should have auto-flushed batch_0000000000_0000000002.avro
        let batch_path = temp_dir
            .join("data/topics/chat-messages/schema_version=v2/partition=0/batch_0000000000_0000000002.avro");
        assert!(
            batch_path.exists(),
            "Expected flushed Avro batch file at {:?}",
            batch_path
        );

        let file_bytes = std::fs::read(&batch_path).unwrap();
        let reader = Reader::new(&file_bytes[..]).unwrap();
        let user_meta = reader.user_metadata();

        assert_eq!(
            user_meta
                .get("satya.start_offset")
                .map(|v| String::from_utf8_lossy(v)),
            Some("0".into())
        );
        assert_eq!(
            user_meta
                .get("satya.end_offset")
                .map(|v| String::from_utf8_lossy(v)),
            Some("2".into())
        );
        assert_eq!(
            user_meta
                .get("satya.schema_version")
                .map(|v| String::from_utf8_lossy(v)),
            Some("2".into())
        );

        let records: Vec<_> = reader
            .map(|r| apache_avro::from_value::<ChatMessageEventV2>(&r.unwrap()).unwrap())
            .collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].sender.username, "host_elena");
        assert_eq!(records[0].recipients[0].username, "mark_dev");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn test_campaign_directory_and_session_access_topics_flush_avro() {
        let temp_dir =
            std::env::temp_dir().join(format!("satya_storage_topics_{}", Uuid::new_v4()));
        let router = EventLogRouter::new(StorageConfig::default(), &temp_dir)
            .await
            .unwrap();
        let gm = Participant::human("u-gm", "gm_sean", "Sean (GM)", SessionRole::Gm);
        let dir_meta = router
            .registry()
            .build_metadata(
                100,
                subjects::CAMPAIGN_DIRECTORY,
                1,
                "directory",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let dir_ev = satya_schema::CampaignDirectoryEvent {
            metadata: dir_meta,
            event_type: satya_schema::CampaignDirectoryEventType::CampaignCreated,
            actor: gm.clone(),
            owner_user_id: Some("u-gm".to_string()),
            campaign_id: Some("camp_1".to_string()),
            campaign_title: Some("Satyang".to_string()),
            campaign_slug: Some("satyang".to_string()),
            search_query_sha256: None,
            result_count: 1,
            discoverable: true,
        };
        router.log_campaign_directory(&dir_ev).await.unwrap();

        let acc_meta = router
            .registry()
            .build_metadata(
                101,
                subjects::SESSION_ACCESS,
                1,
                "satyang-ep1",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let acc_ev = satya_schema::SessionAccessEvent {
            metadata: acc_meta,
            event_type: satya_schema::SessionAccessEventType::JoinRequestCreated,
            actor: gm.clone(),
            target_participant: None,
            request_id: Some("jreq_1".to_string()),
            campaign_id: Some("camp_1".to_string()),
            requested_role: Some(SessionRole::Player),
            delivery_channel: Some("INBOX_ONLY".to_string()),
            reason: None,
        };
        router.log_session_access(&acc_ev).await.unwrap();

        let sec_meta = router
            .registry()
            .build_metadata(
                102,
                subjects::ACCOUNT_SECURITY,
                1,
                "account-security",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let sec_ev = satya_schema::AccountSecurityEvent {
            metadata: sec_meta,
            event_type: satya_schema::AccountSecurityEventType::RecoveryRequested,
            actor: gm,
            identifier_sha256: Some("hash_id".to_string()),
            email_sha256: Some("hash_em".to_string()),
            client_ip_sha256: Some("hash_ip".to_string()),
            request_id: Some("rec_1".to_string()),
            delivery_channel: Some("LOCAL_OUTBOX".to_string()),
            revoked_session_count: 0,
            reason: None,
        };
        router.log_account_security(&sec_ev).await.unwrap();

        let metrics = router.metrics_snapshot().await;
        assert_eq!(metrics.len(), 14);
        let dir_m = metrics
            .iter()
            .find(|m| m.topic == topics::CAMPAIGN_DIRECTORY)
            .unwrap();
        assert_eq!(dir_m.total_messages_ingested, 1);
        assert_eq!(dir_m.flushed_batches_count, 1);
        let acc_m = metrics
            .iter()
            .find(|m| m.topic == topics::SESSION_ACCESS)
            .unwrap();
        assert_eq!(acc_m.total_messages_ingested, 1);
        assert_eq!(acc_m.flushed_batches_count, 1);
        let sec_m = metrics
            .iter()
            .find(|m| m.topic == topics::ACCOUNT_SECURITY)
            .unwrap();
        assert_eq!(sec_m.total_messages_ingested, 1);
        assert_eq!(sec_m.flushed_batches_count, 1);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

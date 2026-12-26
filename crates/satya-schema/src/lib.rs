//! # `satya-schema`
//!
//! Apache Avro Schema Registry (`CRC-64-AVRO`), 15-byte binary wire framing,
//! nested `Participant` identity, schema-driven GDPR PII anonymization & DSAR export,
//! and multi-modal research telemetry schemas for the **Satya** WebRTC & TTRPG platform.
//!
//! ## Module Structure
//! - [`wire_enum`]: Canonical `define_wire_enum!` macro for `SCREAMING_SNAKE_CASE` wire enums (`ALL`, `as_str`, `code`, `label`, `from_code_str`).
//! - [`types`]: Shared core identity and envelope types (`SessionMode`, `ParticipantKind`, `SessionRole`, `AiAgentInfo`, `Participant`, `EventMetadata`).
//! - [`events`]: Apache Iggy topic/subject constants and Avro domain event structs (`SchemaRegistryEvent`, `SessionLifecycleEvent`, `WebRtcTelemetryEvent`, `ChatMessageEvent`, `ChatMessageEventV2`, `InteractionDynamicsEvent`, `TtrpgMechanicsEvent`).
//! - [`protocol`]: REST API request/response payloads and WebSocket signaling envelopes (`ClientWsPacket`, `ServerWsPacket`, `StorageMetricsViewResponse`, AI GM, Vault, and NPC DTOs).
//! - [`tactical_map_dto`], [`tactical_map_dressing_dto`], [`tactical_map_surfaces_dto`], & [`tactical_map_world_dto`]: Continuous tactical map DTOs, `WallEdgeKind`, `EdgeSide`, `MaterialClass`, `PropKind`, `PropFootprintM`, `SurfaceFeatureKind`, `MapSurfaceFeature`, `WorldSectorCell`, `TacticalTileKind`, `CoverGrade`, and `TokenVisualSpec`.
//! - [`character`] & [`session_persistence`]: Character sheet records (`.satyachar`) and portable session snapshot bundles (`.satyasession`).
//! - [`registry`]: 15-byte binary wire framing (`WireFrameHeader`), `CRC-64-AVRO` fingerprinting, and `SchemaRegistry` encode/decode with schema evolution.
//! - [`gdpr`]: Schema-driven GDPR Art. 17 right-to-erasure anonymization and Art. 15/20 DSAR subject export powered by custom `satya.*` `.avsc` field attributes.

pub mod billing_dto;
pub mod campaigns_dto;
pub mod character;
pub mod dto_ai_gm;
pub mod dto_auth;
pub mod dto_combat_tracker;
pub mod dto_gm_vault;
pub mod dto_map_requests;
pub mod dto_sessions;
pub mod events;
pub mod gdpr;
pub mod protocol;
pub mod registry;
pub mod roll_rules;
pub(crate) mod serde_defaults;
pub mod session_persistence;
pub mod tactical_map_dressing_dto;
pub mod tactical_map_dto;
pub mod tactical_map_floors_dto;
pub mod tactical_map_surfaces_dto;
pub mod tactical_map_world_dto;
pub mod text_and_hash;
pub mod types;
pub mod wire_enum;
pub mod world_clocks_dto;

pub use character::*;
pub use events::*;
pub use gdpr::*;
pub use protocol::*;
pub use registry::*;
pub use roll_rules::*;
pub use session_persistence::*;
pub use text_and_hash::*;
pub use types::*;
pub use wire_enum::CodedEnum;

#[doc(hidden)]
pub use serde as __serde;

#[cfg(test)]
mod tests {
    use super::*;
    use apache_avro::Schema as AvroSchema;
    use uuid::Uuid;

    fn strip_satya_custom_props(val: &mut serde_json::Value) {
        match val {
            serde_json::Value::Object(map) => {
                map.retain(|k, _| !k.starts_with("satya."));
                for v in map.values_mut() {
                    strip_satya_custom_props(v);
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr.iter_mut() {
                    strip_satya_custom_props(item);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn test_custom_pii_annotations_preserve_crc64_avro_fingerprints_and_manifest() {
        let registry = SchemaRegistry::new_with_builtin_schemas().unwrap();
        for reg in registry.all_schemas() {
            // 1. Verify stripping all "satya.*" custom properties produces the exact same CRC-64-AVRO fingerprint
            let mut stripped_json: serde_json::Value = serde_json::from_str(&reg.raw_json).unwrap();
            strip_satya_custom_props(&mut stripped_json);
            let stripped_schema =
                AvroSchema::parse_str(&serde_json::to_string(&stripped_json).unwrap()).unwrap();
            let stripped_fp = crc64_avro_fingerprint(stripped_schema.canonical_form().as_bytes());
            assert_eq!(
                reg.fingerprint_crc64, stripped_fp,
                "CRC-64-AVRO fingerprint must be unaffected by satya.* custom attributes for {}",
                reg.subject
            );

            // 2. Verify every schema exposes its PII field manifest including metadata.timezone_offset_min and Participant.user_id
            let manifest = reg.extract_pii_field_manifest();
            assert!(
                manifest
                    .iter()
                    .any(|f| f.field_path == "metadata.timezone_offset_min"
                        && f.pii_owner.as_deref() == Some("PRIMARY_ACTOR")),
                "Missing metadata.timezone_offset_min in {}",
                reg.subject
            );
            assert!(
                manifest.iter().any(|f| f.is_gdpr_subject_key
                    && f.field_path.ends_with(".user_id")
                    && f.erasure_action.as_deref() == Some("HMAC_TOMBSTONE")),
                "Missing gdpr_subject_key user_id in {}",
                reg.subject
            );
        }
    }

    #[test]
    fn test_gdpr_primary_actor_vs_secondary_participant_anonymization_and_dsar() {
        let registry = SchemaRegistry::default();
        let sara = Participant::human("u-sara", "sara_v", "Sara (Valkyrie)", SessionRole::Player);
        let sean = Participant::human("u-sean", "gm_sean", "GM Sean", SessionRole::Gm);
        let ai_gm = Participant::ai_gm("sector-4", "qwen2.5:14b", "satya-archivist");

        let meta = registry
            .build_metadata(
                42,
                subjects::CHAT_MESSAGE,
                2,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();

        let msg = ChatMessageEventV2 {
            metadata: meta,
            message_id: "msg-42".to_string(),
            sender: sara.clone(),
            visibility: MessageVisibility::Public,
            recipients: vec![sean.clone(), ai_gm.clone()],
            channel_context: ChannelContext::InCharacter,
            reply_to_message_id: None,
            body: "Hey gm_sean, I open the airlock!".to_string(),
            char_count: 32,
            word_count: 6,
            composition_time_ms: 1500,
            is_edited: false,
            sentiment_score: Some(0.75),
            detected_intent: Some("ACTION_DECLARATION".to_string()),
        };

        let framed = registry
            .encode_framed(subjects::CHAT_MESSAGE, 2, &msg)
            .unwrap();

        // Case A: Secondary participant ("u-sean") requests Art. 17 erasure
        // Only recipients[0] should be anonymized and "gm_sean" scrubbed from body; Sara's sender & sentiment stay intact!
        let (match_sec, anon_sec_bytes) = registry
            .anonymize_framed_for_subject(&framed, "u-sean", "anon-sean999")
            .unwrap();
        assert_eq!(match_sec, GdprSubjectMatchKind::SecondaryParticipantOnly);
        let (_, decoded_sec): (_, ChatMessageEventV2) =
            registry.decode_framed(&anon_sec_bytes, None).unwrap();
        assert_eq!(decoded_sec.sender.user_id, "u-sara");
        assert_eq!(decoded_sec.recipients[0].user_id, "anon-sean999");
        assert_eq!(decoded_sec.recipients[0].username, "deleted_user");
        assert_eq!(
            decoded_sec.recipients[0].display_name,
            "Deleted Participant"
        );
        assert_eq!(decoded_sec.body, "Hey anon-sean999, I open the airlock!");
        assert_eq!(decoded_sec.sentiment_score, Some(0.75));

        // Case B: Primary actor ("u-sara") requests Art. 17 erasure
        // Sara's sender record is anonymized AND her primary-actor-owned fields (body, sentiment_score, detected_intent, timezone_offset_min) are redacted/nulled/zeroed!
        let (match_pri, anon_pri_bytes) = registry
            .anonymize_framed_for_subject(&framed, "u-sara", "anon-sara111")
            .unwrap();
        assert_eq!(match_pri, GdprSubjectMatchKind::PrimaryActor);
        let (_, decoded_pri): (_, ChatMessageEventV2) =
            registry.decode_framed(&anon_pri_bytes, None).unwrap();
        assert_eq!(decoded_pri.sender.user_id, "anon-sara111");
        assert_eq!(decoded_pri.sender.username, "deleted_user");
        assert_eq!(decoded_pri.body, "[Redacted per user erasure request]");
        assert_eq!(decoded_pri.sentiment_score, None);
        assert_eq!(decoded_pri.detected_intent, None);
        assert_eq!(decoded_pri.metadata.timezone_offset_min, 0);
        // Recipient Sean is untouched when Sara is erased
        assert_eq!(decoded_pri.recipients[0].user_id, "u-sean");

        // Case C: DSAR export for Sara ("u-sara") masks third-party human Sean's user_id/username, while preserving AI GM
        let (dsar_kind, dsar_msg): (_, ChatMessageEventV2) = registry
            .export_dsar_framed_for_subject(&framed, "u-sara")
            .unwrap()
            .unwrap();
        assert_eq!(dsar_kind, GdprSubjectMatchKind::PrimaryActor);
        assert_eq!(dsar_msg.sender.user_id, "u-sara");
        assert_eq!(dsar_msg.sender.username, "sara_v");
        assert_eq!(dsar_msg.recipients[0].user_id, "redacted-peer");
        assert_eq!(dsar_msg.recipients[0].username, "redacted_user");
        assert_eq!(dsar_msg.recipients[1].role, SessionRole::AiGm);
    }

    #[test]
    fn test_all_builtin_schemas_register_and_fingerprint() {
        let registry = SchemaRegistry::new_with_builtin_schemas().unwrap();
        let all = registry.all_schemas();
        assert_eq!(all.len(), 19);
        let saved_map_v1 = registry
            .get_by_subject_version(subjects::SAVED_MAP, 1)
            .unwrap();
        assert_eq!(saved_map_v1.schema_id, 14);
        let camp_dir_v1 = registry
            .get_by_subject_version(subjects::CAMPAIGN_DIRECTORY, 1)
            .unwrap();
        assert_eq!(camp_dir_v1.schema_id, 15);
        let sess_acc_v1 = registry
            .get_by_subject_version(subjects::SESSION_ACCESS, 1)
            .unwrap();
        assert_eq!(sess_acc_v1.schema_id, 16);
        let acct_sec_v1 = registry
            .get_by_subject_version(subjects::ACCOUNT_SECURITY, 1)
            .unwrap();
        assert_eq!(acct_sec_v1.schema_id, 17);

        let chat_v1 = registry
            .get_by_subject_version(subjects::CHAT_MESSAGE, 1)
            .unwrap();
        let chat_v2 = registry
            .get_by_subject_version(subjects::CHAT_MESSAGE, 2)
            .unwrap();

        assert_ne!(chat_v1.fingerprint_crc64, chat_v2.fingerprint_crc64);
        assert_eq!(chat_v1.fingerprint_hex().len(), 16);

        let char_v1 = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 1)
            .unwrap();
        let char_v2 = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 2)
            .unwrap();
        let char_v3 = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 3)
            .unwrap();
        let char_v4 = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 4)
            .unwrap();
        let char_v5 = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 5)
            .unwrap();
        assert_eq!(char_v4.schema_id, 18);
        assert_eq!(char_v5.schema_id, 19);
        assert_ne!(char_v1.fingerprint_crc64, char_v2.fingerprint_crc64);
        assert_ne!(char_v2.fingerprint_crc64, char_v3.fingerprint_crc64);
        assert_ne!(char_v1.fingerprint_crc64, char_v3.fingerprint_crc64);
        assert_ne!(char_v3.fingerprint_crc64, char_v4.fingerprint_crc64);
        assert_ne!(char_v1.fingerprint_crc64, char_v4.fingerprint_crc64);
        assert_ne!(char_v4.fingerprint_crc64, char_v5.fingerprint_crc64);
        assert_ne!(char_v1.fingerprint_crc64, char_v5.fingerprint_crc64);
    }

    #[test]
    fn test_character_sheet_event_framing_and_gdpr_anonymization() {
        let registry = SchemaRegistry::default();
        let sara = Participant::human("u-sara", "sara_v", "Sara (Valkyrie)", SessionRole::Player);
        let meta = registry
            .build_metadata(
                50,
                subjects::CHARACTER_SHEET,
                1,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let mut sheet = CharacterSheetRecord {
            character_id: "char-001".to_string(),
            owner_user_id: "u-sara".to_string(),
            character_name: "Valkyrie-7".to_string(),
            callsign_or_role: "Orbital Breacher".to_string(),
            notes: Some("Private backstory notes".to_string()),
            ..CharacterSheetRecord::default()
        };
        sheet.skills.insert(SkillId::from_static("rifles"), 4);
        let ev = CharacterSheetEvent {
            metadata: meta,
            character_event_type: CharacterEventType::CharacterCreated,
            actor: sara.clone(),
            character: sheet.clone(),
        };
        let char_v1_reg = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 1)
            .unwrap();
        let mut raw_v1_val = apache_avro::to_value(&ev).unwrap();
        if let apache_avro::types::Value::Record(ref mut top_fields) = raw_v1_val {
            for (k, v) in top_fields.iter_mut() {
                if k == "character"
                    && let apache_avro::types::Value::Record(char_fields) = v
                {
                    char_fields.retain(|(cf, _)| {
                        !matches!(
                            cf.as_str(),
                            "faction_id"
                                | "faction_archetype"
                                | "institutional_status"
                                | "street_cred"
                                | "debt_tier"
                                | "load_bearing_ids"
                                | "carried_equipment"
                                | "miniature_preset"
                                | "miniature_color_hex"
                        )
                    });
                    for (ck, cv) in char_fields.iter_mut() {
                        if ck == "characteristics"
                            && let apache_avro::types::Value::Record(stat_fields) = cv
                        {
                            stat_fields.retain(|(sf, _)| {
                                !matches!(sf.as_str(), "trs" | "cps" | "sav" | "bea" | "wrm")
                            });
                        }
                    }
                }
            }
        }
        let avro_v1_bytes =
            write_avro_datum(&char_v1_reg.avro_schema, raw_v1_val).unwrap();
        let hdr_v1_wire = WireFrameHeader {
            magic_byte: WIRE_MAGIC_BYTE,
            schema_id: char_v1_reg.schema_id,
            schema_version: char_v1_reg.version,
            fingerprint_crc64: char_v1_reg.fingerprint_crc64,
        };
        let mut framed = Vec::with_capacity(WIRE_HEADER_LEN + avro_v1_bytes.len());
        framed.extend_from_slice(&hdr_v1_wire.to_bytes());
        framed.extend_from_slice(&avro_v1_bytes);

        let (hdr, decoded): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed, None).unwrap();
        assert_eq!(hdr.schema_id, 11);
        assert_eq!(decoded.character.characteristics.trs, 10);
        assert_eq!(decoded.character.characteristics.cps, 10);
        assert_eq!(decoded.character.characteristics.sav, 10);
        assert_eq!(decoded.character.characteristics.bea, 10);
        assert_eq!(decoded.character.characteristics.wrm, 10);
        assert_eq!(decoded.character.faction_id, None);
        assert_eq!(decoded.character.faction_archetype, None);
        assert_eq!(decoded.character.institutional_status, 5);
        assert_eq!(decoded.character.street_cred, 0);
        assert_eq!(decoded.character.debt_tier, 0);

        // Evolve v1 character record cleanly into v2 and v3 reader schemas
        let (hdr_evolved, evolved_v2): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed, Some(2)).unwrap();
        assert_eq!(hdr_evolved.schema_version, 1);
        assert_eq!(evolved_v2.character.characteristics.trs, 10);
        assert_eq!(evolved_v2.character.characteristics.cps, 10);
        assert_eq!(evolved_v2.character.faction_archetype, None);

        let (hdr_evolved_v3, evolved_v3): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed, Some(3)).unwrap();
        assert_eq!(hdr_evolved_v3.schema_version, 1);
        assert_eq!(evolved_v3.character.characteristics.sav, 10);
        assert_eq!(evolved_v3.character.characteristics.bea, 10);
        assert_eq!(evolved_v3.character.characteristics.wrm, 10);
        assert_eq!(evolved_v3.character.institutional_status, 5);
        assert_eq!(evolved_v3.character.street_cred, 0);
        assert_eq!(evolved_v3.character.debt_tier, 0);

        // v2 historical payload preserves TRS/CPS and faction fields and evolves cleanly to v3
        let mut sheet_v2 = sheet.clone();
        sheet_v2.characteristics.trs = 12;
        sheet_v2.characteristics.cps = 17;
        sheet_v2.faction_id = Some("SATYANG".to_string());
        sheet_v2.faction_archetype = Some("SATYANG_MANJUSRI".to_string());
        let meta_v2 = registry
            .build_metadata(
                51,
                subjects::CHARACTER_SHEET,
                2,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let ev_v2 = CharacterSheetEvent {
            metadata: meta_v2,
            character_event_type: CharacterEventType::CharacterCreated,
            actor: sara.clone(),
            character: sheet_v2,
        };
        let char_v2_reg = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 2)
            .unwrap();
        let mut raw_v2_val = apache_avro::to_value(&ev_v2).unwrap();
        if let apache_avro::types::Value::Record(ref mut top_fields) = raw_v2_val {
            for (k, v) in top_fields.iter_mut() {
                if k == "character"
                    && let apache_avro::types::Value::Record(char_fields) = v
                {
                    char_fields.retain(|(cf, _)| {
                        !matches!(
                            cf.as_str(),
                            "institutional_status"
                                | "street_cred"
                                | "debt_tier"
                                | "load_bearing_ids"
                                | "carried_equipment"
                                | "miniature_preset"
                                | "miniature_color_hex"
                        )
                    });
                    for (ck, cv) in char_fields.iter_mut() {
                        if ck == "characteristics"
                            && let apache_avro::types::Value::Record(stat_fields) = cv
                        {
                            stat_fields
                                .retain(|(sf, _)| !matches!(sf.as_str(), "sav" | "bea" | "wrm"));
                        }
                    }
                }
            }
        }
        let avro_v2_bytes =
            write_avro_datum(&char_v2_reg.avro_schema, raw_v2_val).unwrap();
        let hdr_v2_wire = WireFrameHeader {
            magic_byte: WIRE_MAGIC_BYTE,
            schema_id: char_v2_reg.schema_id,
            schema_version: char_v2_reg.version,
            fingerprint_crc64: char_v2_reg.fingerprint_crc64,
        };
        let mut framed_v2 = Vec::with_capacity(WIRE_HEADER_LEN + avro_v2_bytes.len());
        framed_v2.extend_from_slice(&hdr_v2_wire.to_bytes());
        framed_v2.extend_from_slice(&avro_v2_bytes);

        let (hdr_v2, decoded_v2): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v2, None).unwrap();
        assert_eq!(hdr_v2.schema_id, 12);
        assert_eq!(hdr_v2.schema_version, 2);
        assert_eq!(decoded_v2.character.characteristics.trs, 12);
        assert_eq!(decoded_v2.character.characteristics.cps, 17);
        assert_eq!(decoded_v2.character.characteristics.sav, 10);
        assert_eq!(decoded_v2.character.institutional_status, 5);
        assert_eq!(decoded_v2.character.faction_id.as_deref(), Some("SATYANG"));
        assert_eq!(
            decoded_v2.character.faction_archetype.as_deref(),
            Some("SATYANG_MANJUSRI")
        );
        let (_, evolved_v2_to_v3): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v2, Some(3)).unwrap();
        assert_eq!(evolved_v2_to_v3.character.characteristics.trs, 12);
        assert_eq!(evolved_v2_to_v3.character.characteristics.bea, 10);
        assert_eq!(evolved_v2_to_v3.character.debt_tier, 0);

        // v3 historical encoding preserves SAV/BEA/WRM and Dual-Standing Socio-Economic values and evolves cleanly to v4
        let mut sheet_v3 = sheet.clone();
        sheet_v3.characteristics.sav = 15;
        sheet_v3.characteristics.bea = 14;
        sheet_v3.characteristics.wrm = 13;
        sheet_v3.institutional_status = 7;
        sheet_v3.street_cred = 3;
        sheet_v3.debt_tier = 2;
        let meta_v3 = registry
            .build_metadata(
                52,
                subjects::CHARACTER_SHEET,
                3,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let ev_v3 = CharacterSheetEvent {
            metadata: meta_v3,
            character_event_type: CharacterEventType::CharacterCreated,
            actor: sara.clone(),
            character: sheet_v3,
        };
        let char_v3_reg = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 3)
            .unwrap();
        let mut raw_v3_val = apache_avro::to_value(&ev_v3).unwrap();
        if let apache_avro::types::Value::Record(ref mut top_fields) = raw_v3_val {
            for (k, v) in top_fields.iter_mut() {
                if k == "character"
                    && let apache_avro::types::Value::Record(char_fields) = v
                {
                    char_fields.retain(|(cf, _)| {
                        !matches!(
                            cf.as_str(),
                            "load_bearing_ids"
                                | "carried_equipment"
                                | "miniature_preset"
                                | "miniature_color_hex"
                        )
                    });
                }
            }
        }
        let avro_v3_bytes =
            write_avro_datum(&char_v3_reg.avro_schema, raw_v3_val).unwrap();
        let hdr_v3_wire = WireFrameHeader {
            magic_byte: WIRE_MAGIC_BYTE,
            schema_id: char_v3_reg.schema_id,
            schema_version: char_v3_reg.version,
            fingerprint_crc64: char_v3_reg.fingerprint_crc64,
        };
        let mut framed_v3 = Vec::with_capacity(WIRE_HEADER_LEN + avro_v3_bytes.len());
        framed_v3.extend_from_slice(&hdr_v3_wire.to_bytes());
        framed_v3.extend_from_slice(&avro_v3_bytes);

        let (hdr_v3, decoded_v3): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v3, None).unwrap();
        assert_eq!(hdr_v3.schema_id, 13);
        assert_eq!(hdr_v3.schema_version, 3);
        assert_eq!(decoded_v3.character.characteristics.sav, 15);
        assert_eq!(decoded_v3.character.characteristics.bea, 14);
        assert_eq!(decoded_v3.character.characteristics.wrm, 13);
        assert_eq!(decoded_v3.character.institutional_status, 7);
        assert_eq!(decoded_v3.character.street_cred, 3);
        assert_eq!(decoded_v3.character.debt_tier, 2);
        assert!(decoded_v3.character.load_bearing_ids.is_empty());

        let (_, evolved_v1_to_v4): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed, Some(4)).unwrap();
        assert!(evolved_v1_to_v4.character.carried_equipment.is_empty());
        let (_, evolved_v3_to_v4): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v3, Some(4)).unwrap();
        assert_eq!(evolved_v3_to_v4.character.characteristics.sav, 15);
        assert!(evolved_v3_to_v4.character.load_bearing_ids.is_empty());

        // v4 encoding preserves load_bearing_ids and carried_equipment
        let mut sheet_v4 = sheet;
        sheet_v4.load_bearing_ids = vec![
            "DROP_LEG_THIGH_HOLSTER".to_string(),
            "CLAMSHELL_ASSAULT_PACK_28L".to_string(),
        ];
        sheet_v4.carried_equipment = vec![CarriedEquipmentRecord {
            item_kind: "RANGED".to_string(),
            item_id: "sig_p320_9mm".to_string(),
            carry_slot: "HOLSTER_DROP_LEG_THIGH".to_string(),
            container_id: Some("DROP_LEG_THIGH_HOLSTER".to_string()),
            quantity: 1,
            custom_name: None,
            custom_mass_grams: None,
            notes: Some("Fast thigh draw".to_string()),
        }];
        let meta_v4 = registry
            .build_metadata(
                53,
                subjects::CHARACTER_SHEET,
                4,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let ev_v4 = CharacterSheetEvent {
            metadata: meta_v4,
            character_event_type: CharacterEventType::CharacterCreated,
            actor: sara,
            character: sheet_v4,
        };
        let char_v4_reg = registry
            .get_by_subject_version(subjects::CHARACTER_SHEET, 4)
            .unwrap();
        let mut raw_v4_val = apache_avro::to_value(&ev_v4).unwrap();
        if let apache_avro::types::Value::Record(ref mut top_fields) = raw_v4_val {
            for (k, v) in top_fields.iter_mut() {
                if k == "character"
                    && let apache_avro::types::Value::Record(char_fields) = v
                {
                    char_fields.retain(|(cf, _)| {
                        !matches!(cf.as_str(), "miniature_preset" | "miniature_color_hex")
                    });
                }
            }
        }
        let avro_v4_bytes =
            write_avro_datum(&char_v4_reg.avro_schema, raw_v4_val).unwrap();
        let hdr_v4_wire = WireFrameHeader {
            magic_byte: WIRE_MAGIC_BYTE,
            schema_id: char_v4_reg.schema_id,
            schema_version: char_v4_reg.version,
            fingerprint_crc64: char_v4_reg.fingerprint_crc64,
        };
        let mut framed_v4 = Vec::with_capacity(WIRE_HEADER_LEN + avro_v4_bytes.len());
        framed_v4.extend_from_slice(&hdr_v4_wire.to_bytes());
        framed_v4.extend_from_slice(&avro_v4_bytes);
        let (hdr_v4, decoded_v4): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v4, None).unwrap();
        assert_eq!(hdr_v4.schema_id, 18);
        assert_eq!(hdr_v4.schema_version, 4);
        assert_eq!(decoded_v4.character.load_bearing_ids.len(), 2);
        assert_eq!(decoded_v4.character.carried_equipment.len(), 1);
        assert_eq!(
            decoded_v4.character.carried_equipment[0].carry_slot,
            "HOLSTER_DROP_LEG_THIGH"
        );
        assert_eq!(decoded_v4.character.miniature_preset, None);
        assert_eq!(decoded_v4.character.miniature_color_hex, None);

        // v1..v4 evolve cleanly to v5 with None miniature assignment defaults
        let (_, evolved_v1_to_v5): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed, Some(5)).unwrap();
        assert_eq!(evolved_v1_to_v5.character.miniature_preset, None);
        let (_, evolved_v4_to_v5): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v4, Some(5)).unwrap();
        assert_eq!(evolved_v4_to_v5.character.load_bearing_ids.len(), 2);
        assert_eq!(evolved_v4_to_v5.character.miniature_color_hex, None);

        // v5 encoding preserves assigned miniature_preset and miniature_color_hex
        let mut sheet_v5 = ev_v4.character.clone();
        sheet_v5.miniature_preset = Some("soldier_rifle".to_string());
        sheet_v5.miniature_color_hex = Some("#22c55e".to_string());
        let meta_v5 = registry
            .build_metadata(
                54,
                subjects::CHARACTER_SHEET,
                5,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let ev_v5 = CharacterSheetEvent {
            metadata: meta_v5,
            character_event_type: CharacterEventType::CharacterUpdated,
            actor: ev_v4.actor.clone(),
            character: sheet_v5,
        };
        let framed_v5 = registry
            .encode_framed(subjects::CHARACTER_SHEET, 5, &ev_v5)
            .unwrap();
        let (hdr_v5, decoded_v5): (_, CharacterSheetEvent) =
            registry.decode_framed(&framed_v5, None).unwrap();
        assert_eq!(hdr_v5.schema_id, 19);
        assert_eq!(hdr_v5.schema_version, 5);
        assert_eq!(
            decoded_v5.character.miniature_preset.as_deref(),
            Some("soldier_rifle")
        );
        assert_eq!(
            decoded_v5.character.miniature_color_hex.as_deref(),
            Some("#22c55e")
        );

        assert_eq!(
            decoded.character_event_type,
            CharacterEventType::CharacterCreated
        );
        assert_eq!(decoded.character.character_name, "Valkyrie-7");
        assert_eq!(decoded.character.skills.get("rifles"), Some(&4));

        let (match_kind, anon_bytes) = registry
            .anonymize_framed_for_subject(&framed, "u-sara", "anon-sara888")
            .unwrap();
        assert_eq!(match_kind, GdprSubjectMatchKind::PrimaryActor);
        let (_, anon_ev): (_, CharacterSheetEvent) =
            registry.decode_framed(&anon_bytes, None).unwrap();
        assert_eq!(anon_ev.actor.user_id, "anon-sara888");
        assert_eq!(anon_ev.character.owner_user_id, "anon-sara888");
        assert_eq!(anon_ev.character.notes, None);
    }

    #[test]
    fn test_saved_map_event_framing_and_gdpr_anonymization() {
        let registry = SchemaRegistry::default();
        let gm = Participant::human("u-gm-1", "gm_sean", "Sean (GM)", SessionRole::Gm);
        let mut meta = registry
            .build_metadata(55, subjects::SAVED_MAP, 1, "map-vault", SessionMode::Ttrpg)
            .unwrap();
        meta.timezone_offset_min = -300;
        let snapshot = r#"{"map_id":"map_1","title":"Dockyard","grid_width":24,"grid_height":18,"image_url":""}"#;
        let ev = SavedMapEvent {
            metadata: meta,
            map_event_type: SavedMapEventType::MapSaved,
            actor: gm,
            map_id: "map_1".to_string(),
            title: "Dockyard".to_string(),
            grid_width: 24,
            grid_height: 18,
            cell_size_cm: 100,
            theme_preset: Some("industrial_warehouse".to_string()),
            floor_count: 2,
            prop_count: 6,
            wall_count: 18,
            surface_count: 3,
            content_sha256: "abc123def456".to_string(),
            map_json: Some(snapshot.to_string()),
        };

        let framed = registry.encode_framed(subjects::SAVED_MAP, 1, &ev).unwrap();
        let (hdr, decoded): (_, SavedMapEvent) = registry.decode_framed(&framed, None).unwrap();
        assert_eq!(hdr.schema_id, 14);
        assert_eq!(hdr.schema_version, 1);
        assert_eq!(decoded.map_event_type, SavedMapEventType::MapSaved);
        assert_eq!(decoded.content_sha256, "abc123def456");
        assert_eq!(decoded.map_json.as_deref(), Some(snapshot));

        let (match_kind, anon_bytes) = registry
            .anonymize_framed_for_subject(&framed, "u-gm-1", "anon-gm-1")
            .unwrap();
        assert_eq!(match_kind, GdprSubjectMatchKind::PrimaryActor);
        let (_, anon_ev): (_, SavedMapEvent) = registry.decode_framed(&anon_bytes, None).unwrap();
        assert_eq!(anon_ev.actor.user_id, "anon-gm-1");
        assert_eq!(anon_ev.metadata.timezone_offset_min, 0);
        assert_eq!(anon_ev.map_json, None);
    }

    #[test]
    fn test_topics_7_to_9_canvas_trajectory_and_session_log_serialization_and_gdpr() {
        let registry = SchemaRegistry::default();
        let sara = Participant::human("u-sara", "sara_v", "Sara (Valkyrie)", SessionRole::Player);
        let ai_gm = Participant::ai_gm("sector-4", "ollama/qwen2.5:14b", "harsh-reality-arbiter");

        // Topic 7: TabletopCanvasEvent (schema_id = 8)
        let canvas_meta = registry
            .build_metadata(
                30,
                subjects::TABLETOP_CANVAS,
                1,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let canvas_ev = TabletopCanvasEvent {
            metadata: canvas_meta,
            canvas_event_type: CanvasEventType::WgpuDiceSpawned,
            actor: sara.clone(),
            map_id: Some("sector-4-airlock".to_string()),
            map_title: Some("Sector 4 Cargo Airlock".to_string()),
            image_url: Some("/maps/sector-4/airlock.svg".to_string()),
            grid_width: Some(20),
            grid_height: Some(15),
            token_placements: vec![TokenPlacement {
                entity_id: "u-sara".to_string(),
                label: "Sara (Valkyrie)".to_string(),
                x: 4,
                y: 8,
                visibility: MessageVisibility::Public,
            }],
            wgpu_dice_roll: Some(WgpuDiceSpec {
                dice_notation: "3d20".to_string(),
                physics_seed: 987654321,
                outcomes: vec![1, 11, 18],
                visibility: MessageVisibility::Public,
            }),
            terrain_notes: Some("Low-gravity cargo bay".to_string()),
        };
        let framed_canvas = registry
            .encode_framed(subjects::TABLETOP_CANVAS, 1, &canvas_ev)
            .unwrap();
        let (hdr_canvas, dec_canvas): (_, TabletopCanvasEvent) =
            registry.decode_framed(&framed_canvas, None).unwrap();
        assert_eq!(hdr_canvas.schema_id, 8);
        assert_eq!(dec_canvas.wgpu_dice_roll.unwrap().outcomes, vec![1, 11, 18]);

        // Topic 8: AiGmTrajectoryEvent (schema_id = 9)
        let traj_meta = registry
            .build_metadata(
                31,
                subjects::AI_GM_TRAJECTORY,
                1,
                "sector-4",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let traj_ev = AiGmTrajectoryEvent {
            metadata: traj_meta,
            turn_id: "turn-001".to_string(),
            trace_id: "4bf92f3577b34da6a3ce929d0e0e4736".to_string(),
            operating_mode: AiGmOperatingMode::Autonomous,
            ai_participant: ai_gm,
            trigger_actor: sara.clone(),
            trigger_event_id: "msg-42".to_string(),
            trigger_summary: "Sara peeks through the airlock viewport".to_string(),
            llm_provider: "ollama".to_string(),
            reasoning_model_id: "qwen2.5:14b".to_string(),
            vision_model_id: Some("llama3.2-vision".to_string()),
            ruleset_engine_id: "satya-d20".to_string(),
            tool_invocations: vec![McpToolInvocationRecord {
                step_index: 0,
                span_id: "00f067aa0ba902b7".to_string(),
                mcp_tier: McpServerTier::Tier2RulesetEngine,
                server_id: "satya-d20-rules".to_string(),
                tool_name: "roll_satya_d20_check".to_string(),
                arguments_json: r#"{"skill_name":"Perception","attribute_tn":12}"#.to_string(),
                result_summary_json: r#"{"outcome_tier":"PARTIAL_SUCCESS"}"#.to_string(),
                is_error: false,
                duration_ms: 42,
            }],
            rag_sources_used: vec!["file://docs/ttrpg/tasks.md".to_string()],
            emitted_event_ids: vec!["ev-43".to_string()],
            prompt_tokens: 850,
            completion_tokens: 120,
            cached_tokens: 0,
            total_turn_latency_ms: 640,
            turn_status: AiGmTurnStatus::Completed,
        };
        let framed_traj = registry
            .encode_framed(subjects::AI_GM_TRAJECTORY, 1, &traj_ev)
            .unwrap();
        let (hdr_traj, dec_traj): (_, AiGmTrajectoryEvent) =
            registry.decode_framed(&framed_traj, None).unwrap();
        assert_eq!(hdr_traj.schema_id, 9);
        assert_eq!(dec_traj.tool_invocations.len(), 1);

        // Topic 9: SessionLogEvent (schema_id = 10) + GDPR REGEX_SCRUB_SUBJECT test
        let log_meta = registry
            .build_metadata(32, subjects::SESSION_LOG, 1, "sector-4", SessionMode::Ttrpg)
            .unwrap();
        let log_ev = SessionLogEvent {
            metadata: log_meta,
            log_id: "log-001".to_string(),
            level: LogLevel::Info,
            service_name: "satya-signaling".to_string(),
            actor: Some(sara),
            trace_id: Some("4bf92f3577b34da6a3ce929d0e0e4736".to_string()),
            span_id: Some("a1b2c3d4e5f60001".to_string()),
            parent_span_id: None,
            lineage_id: Some("L1".to_string()),
            parent_lineage_ids: vec![],
            log_line: "[INFO] [session=sector-4] User u-sara (sara_v) triggered AI GM turn"
                .to_string(),
        };
        let framed_log = registry
            .encode_framed(subjects::SESSION_LOG, 1, &log_ev)
            .unwrap();
        let (match_log, anon_log_bytes) = registry
            .anonymize_framed_for_subject(&framed_log, "u-sara", "anon-sara777")
            .unwrap();
        assert_eq!(match_log, GdprSubjectMatchKind::PrimaryActor);
        let (_, dec_log): (_, SessionLogEvent) =
            registry.decode_framed(&anon_log_bytes, None).unwrap();
        assert_eq!(dec_log.actor.unwrap().user_id, "anon-sara777");
        assert!(dec_log.log_line.contains("anon-sara777"));
        assert!(!dec_log.log_line.contains("u-sara"));
        assert!(!dec_log.log_line.contains("sara_v"));
    }

    #[test]
    fn test_nested_participant_and_schema_evolution_v1_to_v2() {
        let registry = SchemaRegistry::default();
        let gm = Participant::human("u-gm-1", "sean_gm", "GM Sean", SessionRole::Gm);
        let player = Participant::human("u-pl-1", "sara_p", "Sara (Valkyrie)", SessionRole::Player);

        let metadata = registry
            .build_metadata(
                1,
                subjects::CHAT_MESSAGE,
                1,
                "harsh-reality-01",
                SessionMode::Ttrpg,
            )
            .unwrap();

        let msg_v1 = ChatMessageEvent {
            metadata,
            message_id: Uuid::now_v7().to_string(),
            sender: gm.clone(),
            visibility: MessageVisibility::Private,
            recipients: vec![player.clone()],
            channel_context: ChannelContext::GmNarration,
            reply_to_message_id: None,
            body: "You hear footsteps behind the bulkhead.".to_string(),
            char_count: 40,
            word_count: 6,
            composition_time_ms: 2150,
            is_edited: false,
        };

        let framed = registry
            .encode_framed(subjects::CHAT_MESSAGE, 1, &msg_v1)
            .unwrap();

        // 1. Decode using writer version (v1)
        let (hdr, roundtrip_v1): (_, ChatMessageEvent) =
            registry.decode_framed(&framed, None).unwrap();
        assert_eq!(hdr.schema_version, 1);
        assert_eq!(roundtrip_v1.sender.username, "sean_gm");
        assert_eq!(roundtrip_v1.recipients[0].display_name, "Sara (Valkyrie)");

        // 2. Evolve v1 message into v2 reader schema seamlessly
        let (hdr_v2, evolved_v2): (_, ChatMessageEventV2) =
            registry.decode_framed(&framed, Some(2)).unwrap();
        assert_eq!(hdr_v2.schema_version, 1); // Preserves original writer version!
        assert_eq!(evolved_v2.body, msg_v1.body);
        assert_eq!(evolved_v2.sentiment_score, None);
        assert_eq!(evolved_v2.detected_intent, None);
    }

    #[test]
    fn test_interaction_dynamics_and_ttrpg_mechanics_serialization() {
        let registry = SchemaRegistry::default();
        let speaker = Participant::human("u-1", "alex", "Alex", SessionRole::Host);
        let overlapped = Participant::human("u-2", "blair", "Blair", SessionRole::Participant);

        let dyn_meta = registry
            .build_metadata(
                10,
                subjects::INTERACTION_DYNAMICS,
                1,
                "meet-1",
                SessionMode::Meeting,
            )
            .unwrap();
        let dyn_event = InteractionDynamicsEvent {
            metadata: dyn_meta,
            speaker: speaker.clone(),
            turn_type: InteractionTurnType::InterruptionOverlap,
            duration_ms: 1840,
            rms_energy_mean: 0.42,
            rms_energy_peak: 0.88,
            pitch_hz_estimate: Some(165.5),
            overlapped_participants: vec![overlapped],
            preceding_silence_ms: 0,
            dominance_ratio: 0.61,
        };

        let framed_dyn = registry
            .encode_framed(subjects::INTERACTION_DYNAMICS, 1, &dyn_event)
            .unwrap();
        let (_, decoded_dyn): (_, InteractionDynamicsEvent) =
            registry.decode_framed(&framed_dyn, None).unwrap();
        assert_eq!(decoded_dyn.overlapped_participants.len(), 1);

        let mech_meta = registry
            .build_metadata(
                11,
                subjects::TTRPG_MECHANICS,
                1,
                "satya-1",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let mech_event = TtrpgMechanicsEvent {
            metadata: mech_meta,
            mechanic_type: MechanicEventType::CombatAction,
            actor: speaker,
            target_participants: vec![],
            skill_name: Some("Lockpicking".to_string()),
            attribute_tn: Some(13),
            difficulty_rating: Some(18),
            dice_rolled_d20: vec![4, 11, 17],
            successes_counted: 2,
            outcome_tier: OutcomeTier::Success,
            action_time_factor: Some(1.325),
            action_time_cost: Some(CombatStance::Maneuver.base_tc()),
            action_count_cost: Some(15),
            combat_stance: Some(CombatStance::Maneuver),
            fatigue_level: 2,
            wound_shock_index: 0.5,
            notes: None,
        };
        let framed_mech = registry
            .encode_framed(subjects::TTRPG_MECHANICS, 1, &mech_event)
            .unwrap();
        let (_, decoded_mech): (_, TtrpgMechanicsEvent) =
            registry.decode_framed(&framed_mech, None).unwrap();
        assert_eq!(decoded_mech.successes_counted, 2);
        assert_eq!(decoded_mech.outcome_tier, OutcomeTier::Success);
    }

    #[test]
    fn test_disconnect_and_logout_lifecycle_and_webrtc_events() {
        let registry = SchemaRegistry::default();
        let player = Participant::human("u-pl-1", "sara_p", "Sara (Valkyrie)", SessionRole::Player);

        for lifecycle_type in [
            LifecycleEventType::ParticipantLeft,
            LifecycleEventType::ParticipantDisconnected,
            LifecycleEventType::UserLoggedOut,
        ] {
            let meta = registry
                .build_metadata(
                    20,
                    subjects::SESSION_LIFECYCLE,
                    1,
                    "harsh-reality-01",
                    SessionMode::Ttrpg,
                )
                .unwrap();
            let ev = SessionLifecycleEvent {
                metadata: meta,
                lifecycle_type,
                actor: player.clone(),
                target_participant: None,
                password_protected: true,
                roster_snapshot: vec![],
                reason: Some("User disconnected from session".to_string()),
            };
            let framed = registry
                .encode_framed(subjects::SESSION_LIFECYCLE, 1, &ev)
                .unwrap();
            let (_, decoded): (_, SessionLifecycleEvent) =
                registry.decode_framed(&framed, None).unwrap();
            assert_eq!(decoded.lifecycle_type, lifecycle_type);
        }

        let tel_meta = registry
            .build_metadata(
                21,
                subjects::WEBRTC_TELEMETRY,
                1,
                "harsh-reality-01",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let tel_ev = WebRtcTelemetryEvent {
            metadata: tel_meta,
            local_participant: player,
            remote_participant: None,
            event_kind: WebRtcEventKind::PeerDisconnected,
            ice_candidate_type: None,
            rtt_ms: None,
            jitter_ms: None,
            packet_loss_rate: None,
            available_outgoing_bitrate_bps: None,
            audio_muted: true,
            video_muted: true,
        };
        let framed_tel = registry
            .encode_framed(subjects::WEBRTC_TELEMETRY, 1, &tel_ev)
            .unwrap();
        let (_, decoded_tel): (_, WebRtcTelemetryEvent) =
            registry.decode_framed(&framed_tel, None).unwrap();
        assert_eq!(decoded_tel.event_kind, WebRtcEventKind::PeerDisconnected);
    }

    #[test]
    fn test_campaign_directory_and_session_access_avro_and_gdpr() {
        let registry = SchemaRegistry::default();
        let gm = Participant::human("u-gm-1", "gm_sean", "Sean (GM)", SessionRole::Gm);
        let player = Participant::human("u-sara", "sara_v", "Sara (Valkyrie)", SessionRole::Player);

        let mut dir_meta = registry
            .build_metadata(
                60,
                subjects::CAMPAIGN_DIRECTORY,
                1,
                "directory",
                SessionMode::Ttrpg,
            )
            .unwrap();
        dir_meta.timezone_offset_min = -300;
        let dir_ev = CampaignDirectoryEvent {
            metadata: dir_meta,
            event_type: CampaignDirectoryEventType::DirectorySearched,
            actor: player.clone(),
            owner_user_id: Some(gm.user_id.clone()),
            campaign_id: Some("camp_001".to_string()),
            campaign_title: Some("Satyang".to_string()),
            campaign_slug: Some("satyang".to_string()),
            search_query_sha256: Some("deadbeef".repeat(8)),
            result_count: 2,
            discoverable: true,
        };
        let framed_dir = registry
            .encode_framed(subjects::CAMPAIGN_DIRECTORY, 1, &dir_ev)
            .unwrap();
        let (hdr_dir, decoded_dir): (_, CampaignDirectoryEvent) =
            registry.decode_framed(&framed_dir, None).unwrap();
        assert_eq!(hdr_dir.schema_id, 15);
        assert_eq!(
            decoded_dir.event_type,
            CampaignDirectoryEventType::DirectorySearched
        );
        assert_eq!(decoded_dir.result_count, 2);

        let (dir_match, anon_dir_bytes) = registry
            .anonymize_framed_for_subject(&framed_dir, "u-sara", "anon-sara")
            .unwrap();
        assert_eq!(dir_match, GdprSubjectMatchKind::PrimaryActor);
        let (_, anon_dir): (_, CampaignDirectoryEvent) =
            registry.decode_framed(&anon_dir_bytes, None).unwrap();
        assert_eq!(anon_dir.actor.user_id, "anon-sara");
        assert_eq!(anon_dir.metadata.timezone_offset_min, 0);
        assert_eq!(anon_dir.search_query_sha256, None);
        assert_eq!(anon_dir.owner_user_id, None);

        let acc_meta = registry
            .build_metadata(
                61,
                subjects::SESSION_ACCESS,
                1,
                "satyang-ep1",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let acc_ev = SessionAccessEvent {
            metadata: acc_meta,
            event_type: SessionAccessEventType::JoinRequestApproved,
            actor: gm,
            target_participant: Some(player.clone()),
            request_id: Some("jreq_001".to_string()),
            campaign_id: Some("camp_001".to_string()),
            requested_role: Some(SessionRole::Player),
            delivery_channel: Some("LIVE_WS".to_string()),
            reason: Some("Welcome to Satyang!".to_string()),
        };
        let framed_acc = registry
            .encode_framed(subjects::SESSION_ACCESS, 1, &acc_ev)
            .unwrap();
        let (hdr_acc, decoded_acc): (_, SessionAccessEvent) =
            registry.decode_framed(&framed_acc, None).unwrap();
        assert_eq!(hdr_acc.schema_id, 16);
        assert_eq!(
            decoded_acc.event_type,
            SessionAccessEventType::JoinRequestApproved
        );

        let (dsar_kind, dsar_acc): (_, SessionAccessEvent) = registry
            .export_dsar_framed_for_subject(&framed_acc, "u-gm-1")
            .unwrap()
            .unwrap();
        assert_eq!(dsar_kind, GdprSubjectMatchKind::PrimaryActor);
        assert_eq!(dsar_acc.actor.user_id, "u-gm-1");
        let target = dsar_acc.target_participant.unwrap();
        assert_eq!(target.user_id, "redacted-peer");
        assert_eq!(target.username, "redacted_user");

        let sec_meta = registry
            .build_metadata(
                62,
                subjects::ACCOUNT_SECURITY,
                1,
                "account-security",
                SessionMode::Ttrpg,
            )
            .unwrap();
        let sec_ev = AccountSecurityEvent {
            metadata: sec_meta,
            event_type: AccountSecurityEventType::RecoveryRequested,
            actor: player.clone(),
            identifier_sha256: Some("abc123ident".to_string()),
            email_sha256: Some("def456email".to_string()),
            client_ip_sha256: Some("ghi789ip".to_string()),
            request_id: Some("rec_001".to_string()),
            delivery_channel: Some("LOCAL_OUTBOX".to_string()),
            revoked_session_count: 0,
            reason: Some("requested".to_string()),
        };
        let framed_sec = registry
            .encode_framed(subjects::ACCOUNT_SECURITY, 1, &sec_ev)
            .unwrap();
        let (hdr_sec, decoded_sec): (_, AccountSecurityEvent) =
            registry.decode_framed(&framed_sec, None).unwrap();
        assert_eq!(hdr_sec.schema_id, 17);
        assert_eq!(
            decoded_sec.event_type,
            AccountSecurityEventType::RecoveryRequested
        );

        let (sec_match, anon_sec_bytes) = registry
            .anonymize_framed_for_subject(&framed_sec, &player.user_id, "anon-player")
            .unwrap();
        assert_eq!(sec_match, GdprSubjectMatchKind::PrimaryActor);
        let (_, anon_sec): (_, AccountSecurityEvent) =
            registry.decode_framed(&anon_sec_bytes, None).unwrap();
        assert_eq!(anon_sec.actor.user_id, "anon-player");
        assert_eq!(anon_sec.metadata.timezone_offset_min, 0);
        assert_eq!(anon_sec.identifier_sha256, None);
        assert_eq!(anon_sec.email_sha256, None);
        assert_eq!(anon_sec.client_ip_sha256, None);
        assert_eq!(anon_sec.reason, None);
    }
}

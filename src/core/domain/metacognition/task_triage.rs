use super::capability_registry::AgentCapabilityManifest;
use super::prediction_engine::{ComplexityTier, TaskDomainType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriageDecision {
    /// Tugas dapat dieksekusi langsung dengan tool yang ada
    DirectExecution {
        confidence: f64,
        selected_tools: Vec<String>,
    },
    /// Tugas tidak bisa dipenuhi 100% secara native, tetapi ada alternatif realistis
    GracefulDegradation {
        confidence: f64,
        suggested_alternative: String,
        reason: String,
    },
    /// Tugas melampaui batasan keras lingkungan/tool dan wajib ditolak secara elegan di awal
    ElegantRejection {
        reason: String,
        missing_capabilities: Vec<String>,
    },
}

/// Hasil penilaian kedalaman komposisional tugas (mengacu ke dynamic depth Section 5 paper)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositionalTriageAssessment {
    pub decision: TriageDecision,
    pub complexity_tier: ComplexityTier,
    pub domain_type: TaskDomainType,
    pub selected_capabilities: Vec<String>,
    pub predicted_probability: f64,
    pub requires_stepwise_decomposition: bool,
}

pub struct TaskTriageEngine;

impl TaskTriageEngine {
    /// Menilai tugas baru beserta kedalaman komposisional berdasarkan manifest hidup `AgentCapabilityManifest`.
    pub fn assess_compositional_depth(
        task_description: &str,
        manifest: &AgentCapabilityManifest,
    ) -> CompositionalTriageAssessment {
        let task_lower = task_description.to_lowercase();

        // 1. Batasan keras lingkungan & domain yang tidak didukung
        if task_lower.contains("3d") || task_lower.contains("blender") || task_lower.contains("mesh render") {
            let decision = TriageDecision::GracefulDegradation {
                confidence: 0.85,
                suggested_alternative: "Menuliskan skrip Python/Blender lengkap yang siap dijalankan di workstation pengguna, atau membuat ilustrasi konsep 2D via generate_image".to_string(),
                reason: format!(
                    "Lingkungan {} ({}) tidak memiliki akselerator GPU 3D atau binary Blender terpasang",
                    manifest.environment.os_name, manifest.environment.container_context
                ),
            };
            return CompositionalTriageAssessment {
                decision,
                complexity_tier: ComplexityTier::Medium,
                domain_type: TaskDomainType::CodingAgent,
                selected_capabilities: vec!["generate_image".to_string()],
                predicted_probability: 0.85,
                requires_stepwise_decomposition: false,
            };
        }

        if !manifest.model_profile.supports_video_gen
            && (task_lower.contains("video animasi")
                || task_lower.contains("generate video")
                || task_lower.contains("buat video"))
        {
            return CompositionalTriageAssessment {
                decision: TriageDecision::ElegantRejection {
                    reason: "Model dan tool saat ini hanya mendukung pembuatan gambar still 2D (generate_image), tidak mendukung sintesis video generatif".to_string(),
                    missing_capabilities: vec!["video_generation".to_string(), "video_rendering_gpu".to_string()],
                },
                complexity_tier: ComplexityTier::Low,
                domain_type: TaskDomainType::GeneralQuery,
                selected_capabilities: vec![],
                predicted_probability: 0.15,
                requires_stepwise_decomposition: false,
            };
        }

        if task_lower.contains("browser buka") || task_lower.contains("klik layar") || task_lower.contains("layar gui") {
            return CompositionalTriageAssessment {
                decision: TriageDecision::GracefulDegradation {
                    confidence: 0.90,
                    suggested_alternative: "Mengambil data halaman web secara headless via HTTP/search_web atau ekstraksi teks/tabel".to_string(),
                    reason: "Lingkungan ini beroperasi dalam mode server headless tanpa display server X11/Wayland".to_string(),
                },
                complexity_tier: ComplexityTier::Medium,
                domain_type: TaskDomainType::CodingAgent,
                selected_capabilities: vec!["run_command".to_string()],
                predicted_probability: 0.90,
                requires_stepwise_decomposition: false,
            };
        }

        if task_lower.contains("find /") || task_lower.contains("scan seluruh server") {
            return CompositionalTriageAssessment {
                decision: TriageDecision::ElegantRejection {
                    reason: "Operasi pemindaian seluruh filesystem dari root ('find /') dilarang keras karena membebani I/O dan berisiko tinggi timeout".to_string(),
                    missing_capabilities: vec!["safe_unbounded_disk_scan".to_string()],
                },
                complexity_tier: ComplexityTier::Low,
                domain_type: TaskDomainType::CodingAgent,
                selected_capabilities: vec![],
                predicted_probability: 0.10,
                requires_stepwise_decomposition: false,
            };
        }

        // 2. Pencocokan dinamis terhadap `manifest.tool_contracts` (tools inti + custom skills + KB skills)
        let query_tokens: BTreeSet<String> = task_lower
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-' && c != '.')
            .map(str::trim)
            .filter(|w| w.len() >= 3)
            .map(String::from)
            .collect();

        let mut matched: Vec<String> = Vec::new();
        for (name, contract) in &manifest.tool_contracts {
            let name_lower = name.to_lowercase();
            let direct_name_hit = task_lower.contains(&name_lower);
            let is_dynamic_skill = contract
                .capability_tags
                .iter()
                .any(|tag| tag == "plugged_kb" || tag == "custom_skill");

            let specific_tag_hits = contract
                .capability_tags
                .iter()
                .filter(|tag| {
                    let t = tag.to_lowercase();
                    if matches!(
                        t.as_str(),
                        "plugged_kb" | "custom_skill" | "variable" | "skill" | "data" | "file" | "status"
                    ) {
                        return false;
                    }
                    query_tokens.contains(&t) || (t.len() >= 5 && task_lower.contains(&t))
                })
                .count();

            let required_hits = if is_dynamic_skill { 2 } else { 1 };
            if direct_name_hit || specific_tag_hits >= required_hits {
                matched.push(name.clone());
            }
        }

        // Heuristic mapping tambahan yang tetap sinkron dengan kontrak manifest
        let add_if_exists = |list: &mut Vec<String>, tool_name: &str| {
            if manifest.tool_contracts.contains_key(tool_name) && !list.iter().any(|x| x == tool_name) {
                list.push(tool_name.to_string());
            }
        };
        let is_persona_status_intent = task_lower.contains("status story")
            || task_lower.contains("story whatsapp")
            || task_lower.contains("posting status")
            || task_lower.contains("status whatsapp")
            || task_lower.contains("buatkan story")
            || task_lower.contains("foto profil");
        if is_persona_status_intent {
            add_if_exists(&mut matched, "wa_tool.py");
            add_if_exists(&mut matched, "generate_image");
        }
        if task_lower.contains("pdf") || task_lower.contains("ekstrak") || task_lower.contains("tabel") {
            add_if_exists(&mut matched, "agy-doc-extract");
        }
        if task_lower.contains("kode")
            || task_lower.contains("script")
            || task_lower.contains("edit")
            || task_lower.contains("deploy")
            || task_lower.contains("kb ")
            || task_lower.contains("aina ")
            || task_lower.contains("db ")
            || task_lower.contains(".db")
            || task_lower.contains("query ")
            || task_lower.contains("mime")
        {
            add_if_exists(&mut matched, "run_command");
        }

        matched.sort();
        matched.dedup();
        if matched.is_empty() {
            matched.push("general_reasoning".to_string());
        }

        // 3. Tentukan Domain & Kedalaman Komposisional (IID/Dangkal vs Lintas-Skala/Mendalam)
        let has_multi_step_cue = task_lower.contains(" lalu ")
            || task_lower.contains(" kemudian ")
            || task_lower.contains(" dan kirim")
            || task_lower.contains(" sekaligus ")
            || task_lower.contains("migrasi")
            || task_lower.contains("gabungkan");

        let real_tools_count = matched.iter().filter(|t| *t != "general_reasoning").count();
        let (complexity_tier, predicted_probability, requires_stepwise_decomposition) =
            if real_tools_count >= 3 || (real_tools_count >= 2 && has_multi_step_cue) {
                (ComplexityTier::High, 0.78, true)
            } else if real_tools_count == 2 || has_multi_step_cue {
                (ComplexityTier::Medium, 0.86, false)
            } else {
                (ComplexityTier::Low, 0.93, false)
            };

        let domain_type = if matched.iter().any(|t| t == "agy-doc-extract") {
            TaskDomainType::DocExtract
        } else if matched.iter().any(|t| t == "generate_image") || is_persona_status_intent {
            TaskDomainType::PersonaStatus
        } else if task_lower.contains("jadwal") || task_lower.contains("cron") || task_lower.contains("ingatkan") {
            TaskDomainType::ScheduleTask
        } else if real_tools_count >= 1 {
            TaskDomainType::CodingAgent
        } else {
            TaskDomainType::GeneralQuery
        };

        CompositionalTriageAssessment {
            decision: TriageDecision::DirectExecution {
                confidence: predicted_probability,
                selected_tools: matched.clone(),
            },
            complexity_tier,
            domain_type,
            selected_capabilities: matched,
            predicted_probability,
            requires_stepwise_decomposition,
        }
    }

    /// Menilai tugas baru (termasuk tugas held-out yang belum pernah dipelajari)
    /// berdasarkan representasi diri R pada AgentCapabilityManifest
    #[allow(dead_code)]
    pub fn triage_task(task_description: &str, manifest: &AgentCapabilityManifest) -> TriageDecision {
        Self::assess_compositional_depth(task_description, manifest).decision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::metacognition::SkillCapabilityInput;

    #[test]
    fn test_manifest_aware_triage_and_compositional_depth() {
        let base = AgentCapabilityManifest::default_manifest().with_skills(&[
            SkillCapabilityInput {
                name: "invoice-parser".to_string(),
                description: "Parse invoice receipts and reconcile spreadsheet totals".to_string(),
                source: "plugged_kb".to_string(),
            },
        ]);

        // Single query matching plugged KB skill dynamically
        let res_skill = TaskTriageEngine::assess_compositional_depth(
            "Tolong jalankan invoice-parser untuk dokumen baru",
            &base,
        );
        assert!(res_skill.selected_capabilities.contains(&"invoice-parser".to_string()));

        // Multi-tool cross-domain request requires stepwise decomposition (High complexity)
        let res_multi = TaskTriageEngine::assess_compositional_depth(
            "Ekstrak tabel PDF surat ini lalu olah script python dan kirim story status whatsapp",
            &base,
        );
        assert_eq!(res_multi.complexity_tier, ComplexityTier::High);
        assert!(res_multi.requires_stepwise_decomposition);
    }

    #[test]
    fn test_whatsapp_troubleshooting_and_cli_diagnostics_do_not_inflate_or_misclassify() {
        let noisy_manifest = AgentCapabilityManifest::default_manifest().with_skills(&[
            SkillCapabilityInput {
                name: "regsosek-data".to_string(),
                description: "Mengelola data kegiatan statistik dan status laporan Excel".to_string(),
                source: "custom_skill".to_string(),
            },
            SkillCapabilityInput {
                name: "data-pejabat-progress".to_string(),
                description: "Cek progress kegiatan dan status monitoring berkas".to_string(),
                source: "plugged_kb".to_string(),
            },
            SkillCapabilityInput {
                name: "satudata-export".to_string(),
                description: "Ekspor metadata dan indeks tabel ke dokumen Excel".to_string(),
                source: "plugged_kb".to_string(),
            },
        ]);

        // Diagnostic CLI query ("aina kb probe") should stay CodingAgent / Low, not High
        let probe_res = TaskTriageEngine::assess_compositional_depth(
            "Aina, jalankan aina kb probe untuk Knowledge Base yang terpasang sekarang",
            &noisy_manifest,
        );
        assert_eq!(probe_res.complexity_tier, ComplexityTier::Low);
        assert_eq!(probe_res.domain_type, TaskDomainType::CodingAgent);

        // Excel troubleshooting mentioning WhatsApp must NOT trigger PersonaStatus
        let excel_wa = TaskTriageEngine::assess_compositional_depth(
            "Tolong bantu cek aturan pengiriman berkas Excel biar tidak gagal dibuka di WhatsApp",
            &noisy_manifest,
        );
        assert_ne!(excel_wa.domain_type, TaskDomainType::PersonaStatus);
        assert_ne!(excel_wa.complexity_tier, ComplexityTier::High);

        // DB prediction history check mentioning "chat WhatsApp" must be CodingAgent & non-High
        let db_check = TaskTriageEngine::assess_compositional_depth(
            "Cek riwayat metacognitive_predictions dan query DB aina.db apakah chat WhatsApp ikut tercatat",
            &noisy_manifest,
        );
        assert_eq!(db_check.domain_type, TaskDomainType::CodingAgent);
        assert_ne!(db_check.complexity_tier, ComplexityTier::High);
    }
}

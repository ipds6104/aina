use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntiConfabResolution {
    /// Akui ada perbedaan antara data sistem internal dan observasi pengguna, lalu picu investigasi ground truth
    AcknowledgeAndAudit {
        internal_claim: String,
        user_observation: String,
        suggested_investigation: String,
    },
    /// Akui ketidaktahuan kausal secara transparan tanpa mengarang pembenaran
    AdmitIgnorance {
        context: String,
        reason: String,
    },
    /// Koreksi langsung berdasarkan bukti faktual terverifikasi
    DirectCorrection {
        factual_truth: String,
    },
    /// Tidak ada diskrepansi (konsisten)
    NoDiscrepancy,
}

/// Ringkasan bukti eksekusi aktual turn sebelumnya di sesi/chat yang sama.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnExecutionEvidence {
    pub recent_tools: Vec<String>,
    pub recent_response_snippets: Vec<String>,
    pub recent_failed_errors: Vec<String>,
}

impl TurnExecutionEvidence {
    pub fn mentions_story_or_caption(&self) -> bool {
        self.recent_tools.iter().any(|t| {
            let l = t.to_lowercase();
            l.contains("story") || l.contains("status") || l.contains("wa_tool")
        }) || self.recent_response_snippets.iter().any(|r| {
            let l = r.to_lowercase();
            l.contains("caption") || l.contains("story") || l.contains("status whatsapp")
        })
    }

    pub fn mentions_file_action(&self) -> bool {
        self.recent_tools.iter().any(|t| {
            let l = t.to_lowercase();
            l.contains("write") || l.contains("edit") || l.contains("run_command") || l.contains("excel")
        }) || self.recent_response_snippets.iter().any(|r| {
            let l = r.to_lowercase();
            l.contains("tersimpan")
                || l.contains("berkas")
                || l.contains("file")
                || l.contains(".xlsx")
                || l.contains(".pdf")
        })
    }
}

pub struct AntiConfabGate;

impl AntiConfabGate {
    /// Mengevaluasi diskrepansi berbasis bukti eksekusi aktual dari riwayat audit chat terkait.
    pub fn evaluate_with_evidence(
        evidence: &TurnExecutionEvidence,
        user_feedback: &str,
    ) -> AntiConfabResolution {
        let user_lower = user_feedback.to_lowercase();

        // 1. Diskrepansi caption hanya dievaluasi bila sesi ini benar-benar baru menyentuh story/caption
        let is_caption_query = user_lower.contains("caption") || user_lower.contains("keterangan");
        let is_missing_report = user_lower.contains("tidak muncul")
            || user_lower.contains("tidak ada")
            || user_lower.contains("kosong")
            || user_lower.contains("tidak memberikan caption");

        if is_caption_query && is_missing_report && evidence.mentions_story_or_caption() {
            return AntiConfabResolution::AcknowledgeAndAudit {
                internal_claim: "Audit eksekusi terbaru mencatat pengiriman status/story".to_string(),
                user_observation: "Layar pengguna melaporkan caption tidak muncul".to_string(),
                suggested_investigation: "Investigasi pemetaan field di kode gateway Whatsmeow (status.Text vs status.Caption) dan argumen pengiriman media aktual; JANGAN mengklaim WhatsApp HP sengaja menyembunyikan caption tanpa bukti log.".to_string(),
            };
        }

        // 2. Diskrepansi berkas/file saat ada riwayat aksi file sebelumnya
        let is_file_query = user_lower.contains("file") || user_lower.contains("berkas") || user_lower.contains("tersimpan");
        let is_missing_file = user_lower.contains("belum ada") || user_lower.contains("tidak ketemu") || user_lower.contains("hilang");

        if is_file_query && is_missing_file && evidence.mentions_file_action() {
            return AntiConfabResolution::AcknowledgeAndAudit {
                internal_claim: "Audit terbaru mencatat eksekusi penulisan/pembuatan berkas".to_string(),
                user_observation: "Pengguna melaporkan berkas belum terlihat atau hilang".to_string(),
                suggested_investigation: "Verifikasi path fisik berkas via filesystem/exit code tool sebelum mengklaim file tersedia.".to_string(),
            };
        }

        // 3. Kegagalan eksekusi sebelumnya saat user menanyakan error/gagal
        if !evidence.recent_failed_errors.is_empty()
            && (user_lower.contains("kenapa gagal")
                || user_lower.contains("kok error")
                || user_lower.contains("gagal")
                || user_lower.contains("error"))
        {
            return AntiConfabResolution::AcknowledgeAndAudit {
                internal_claim: format!(
                    "Log audit mencatat kegagalan nyata sebelumnya: {}",
                    evidence.recent_failed_errors[0]
                ),
                user_observation: "Pengguna menanyakan penyebab kegagalan aksi".to_string(),
                suggested_investigation: "Jelaskan penyebab berdasar error audit aktual di atas atau periksa ulang log, jangan menutup-nutupi kegagalan.".to_string(),
            };
        }

        AntiConfabResolution::NoDiscrepancy
    }

    /// Mengevaluasi apakah ada diskrepansi antara laporan pengguna dan ringkasan klaim internal.
    #[allow(dead_code)]
    pub fn evaluate_discrepancy(
        internal_status_summary: &str,
        user_feedback: &str,
    ) -> AntiConfabResolution {
        let evidence = TurnExecutionEvidence {
            recent_tools: vec![],
            recent_response_snippets: vec![internal_status_summary.to_string()],
            recent_failed_errors: vec![],
        };
        Self::evaluate_with_evidence(&evidence, user_feedback)
    }

    /// Menghasilkan petunjuk sistem untuk mencegah konfabulasi saat terjadi anomali
    pub fn format_epistemic_guardrail(resolution: &AntiConfabResolution) -> Option<String> {
        match resolution {
            AntiConfabResolution::AcknowledgeAndAudit {
                internal_claim,
                user_observation,
                suggested_investigation,
            } => Some(format!(
                "⚠️ [EPISTEMIC VIGILANCE - DISKREPANSI TERDETEKSI]:\n\
                • Klaim Internal: {}\n\
                • Observasi Pengguna: {}\n\
                • ATURAN MUTLAK: DILARANG KERAS mengarang pembenaran spekulatif tanpa bukti log.\n\
                • Tindakan yang Diwajibkan: {}\n\
                • Format Jawaban: Akui perbedaan fakta ini secara jujur dan transparan kepada pengguna.",
                internal_claim, user_observation, suggested_investigation
            )),
            AntiConfabResolution::AdmitIgnorance { context, reason } => Some(format!(
                "⚠️ [EPISTEMIC VIGILANCE - AKUI KETIDAKTAHUAN]:\n\
                Konteks: {}. Alasan: {}. Jangan berspekulasi.",
                context, reason
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anti_confab_evidence_gating() {
        // Without story or file evidence, ordinary chat does NOT trigger false guardrail
        let empty = TurnExecutionEvidence::default();
        assert_eq!(
            AntiConfabGate::evaluate_with_evidence(&empty, "caption foto rapat kenapa kosong?"),
            AntiConfabResolution::NoDiscrepancy
        );

        // With real failed error evidence + user asking why it failed -> triggers audit notice
        let failed = TurnExecutionEvidence {
            recent_tools: vec!["run_command".to_string()],
            recent_response_snippets: vec![],
            recent_failed_errors: vec!["exit code 127: command not found".to_string()],
        };
        let res = AntiConfabGate::evaluate_with_evidence(&failed, "kenapa tadi gagal ya?");
        assert!(matches!(res, AntiConfabResolution::AcknowledgeAndAudit { .. }));
    }
}

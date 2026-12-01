# 🧩 Fase 25: Evidence-Driven `AntiConfabGate` & Manifest-Aware Dynamic Triage

> **Status**: COMPLETED (Aligned with ADR-001, ADR-020, RISK-20, QS-17)
> **Komponen Target**:
> - `src/core/domain/metacognition/anti_confab_gate.rs`
> - `src/core/domain/metacognition/task_triage.rs`
> - `src/core/usecases/process_message/context_preparer.rs`
> **Prinsip**: *"Ground Discrepancy Checks in Observed Execution Evidence. Dynamically Scale Execution Depth to Compositional Task Complexity."*

---

## 1. Problem Statement

1. **`AntiConfabGate` Terpaku String Hardcoded (`context_preparer.rs:398`)**:
   - `ContextPreparer` selalu memanggil `AntiConfabGate::evaluate_discrepancy("WhatsApp Story media upload with caption field", &msg.text)`, padahal turn tersebut mungkin tidak berhubungan dengan WhatsApp Story sama sekali.
2. **`TaskTriageEngine` Mengabaikan `_manifest` & Kedalaman Eksekusi**:
   - `TaskTriageEngine::triage_task(task_description, _manifest)` tidak membaca `manifest.tool_contracts` (termasuk skill dinamis dari KB/custom) maupun `unsupported_domains`.
   - Semua tugas yang lolos langsung mendapat label datar tanpa sinyal kapan tugas cukup 1 langkah dangkal vs membutuhkan dekomposisi multi-langkah terverifikasi (`Section 5` Dynamic Depth).

---

## 2. Solusi Teknis

1. **Evidence-Driven `AntiConfabGate` (`anti_confab_gate.rs` & `context_preparer.rs`)**:
   - Tambahkan struct domain murni `TurnExecutionEvidence` (`recent_failed_tools`, `recent_tools`, `recent_error_summary`, `has_recent_story_upload`, `has_recent_file_claim`) serta metode `AntiConfabGate::evaluate_with_evidence(&evidence, &msg.text)`.
   - Di `ContextPreparer`: kumpulkan bukti audit aktual terbaru untuk `msg.chat_jid` dari `session_store.query_action_audits` (hanya beberapa record terakhir chat terkait) agar gerbang anti-konfabulasi hanya aktif saat benar-benar ada ketidaksesuaian antara klaim/audit aktual dengan laporan pengguna. Pertahankan `evaluate_discrepancy` agar kompatibel dengan unit test yang ada.
2. **Manifest-Aware Dynamic Triage (`task_triage.rs`)**:
   - Gunakan `manifest` di `TaskTriageEngine::triage_task`: cocokkan kata kunci tugas terhadap `manifest.tool_contracts` (nama tool, deskripsi, `capability_tags`, termasuk skill custom & KB!) dan `manifest.unsupported_domains`.
   - Tambahkan `CompositionalTriageAssessment` + `TaskTriageEngine::assess_compositional_depth(task_description, manifest)` yang menghasilkan:
     - `TriageDecision`,
     - `ComplexityTier` (`Low`, `Medium`, `High`, `Critical`),
     - `TaskDomainType`,
     - `selected_capabilities: Vec<String>`,
     - `predicted_probability: f64`,
     - `requires_stepwise_decomposition: bool`.
   - Ketika `ComplexityTier` adalah `High` atau `Critical` (misal tugas melibatkan >= 2 kapabilitas berbeda seperti ekstraksi dokumen + pemrosesan skrip + penyusunan berkas/KB), `ContextPreparer` menyuntikkan panduan dekomposisi & verifikasi antar-langkah ke prompt; untuk `Low`, prompt tetap ringkas tanpa overhead.

---

## 3. Kriteria Penerimaan (Acceptance Criteria)

- `AntiConfabGate` tidak lagi disuplai string statis Story pada turn chat biasa; peringatan disuntikkan hanya bila ada diskrepansi bukti eksekusi aktual di chat tersebut.
- `TaskTriageEngine::triage_task` mendeteksi skill kustom / KB baru yang disuntik ke `AgentCapabilityManifest` tanpa mengubah kode Rust.
- Permintaan lintas-tool (`>= 2` domain/skill cocok) diklasifikasikan `High`/`Critical` dengan `requires_stepwise_decomposition == true`.

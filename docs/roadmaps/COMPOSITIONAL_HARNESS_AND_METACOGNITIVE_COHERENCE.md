# 🧩 Master Roadmap: Compositional Harness & Metacognitive Coherence Architecture

> **Status**: COMPLETED (All Phases 23-28 Implemented & Verified on `main` — Aligned with arc42, Hexagonal Core `ADR-001`, & Upstream Neutrality `ADR-004`)
> **Target Release**: Aina v0.4.0 *(melanjutkan Fase 17-20 Security Shield dan Fase 21-22 Concurrent Scheduler & Pluggable KB)*
> **Prinsip Utama**: *"Compositional Compression Over Flat Bloat. Live Manifest Composition Over Static Lists. Adaptive Depth for Nonstationary Contexts. Cross-Scale Verification."*
> **Landasan Teoretis**: Elmoznino et al. (*"Defining and Generating Compositional Structure"*, arXiv:2610.20922v1): `C(x_a, x_b -> x) := K(m_x | m_{x_a}, m_{x_b})`, multiscale compositional profiles, left-to-right open-ended curricula, dynamic depth for nonstationary streams, dan function-level routing vs adaptation testing (`Algorithms 4-5`).

---

## Executive Summary & Latar Belakang Masalah

Berdasarkan evaluasi arsitektural kode inti Aina (`metacognition/`, `knowledge/`, `process_message/`, dan `skills/skill-builder/`), Aina telah memiliki blok-blok Harness² (*ExperienceRecord*, *AgentCapabilityManifest*, *TaskTriageEngine*, *PredictionEngine*, *AntiConfabGate*, dan *Pluggable KB*). Namun, kelima komponen tersebut masih bekerja sebagai modul terisolasi yang datar dan belum tersambung menjadi satu siklus koheren:

1. **Peta Kemampuan Statis & Pemindaian KB Rentan Terlewat (`persona.rs`, `capability_registry.rs`, `scanner.rs`)**:
   - `PersonaEngine` dan `ContextPreparer` memanggil `AgentCapabilityManifest::default_manifest()` yang statis dan terpisah dari custom skills (`data/custom-skills/`) maupun skill yang datang dari repository Knowledge Base eksternal (`KbPlugEngine`).
   - `DocumentScanner::scan_activities` hanya membaca kedalaman dua tingkat (`<base>/<slug>/<periode>/README.md`) dan belum mendeduplikasi entri jika sebuah KB memiliki direktori kegiatan baik di root repo (`kegiatan/`) maupun di `knowledge/kegiatan/`.
2. **Memori Pengalaman Menumpuk Datar Tanpa Refaktorisasi MDL (`experience.rs`, `groomer.rs`, `context_preparer.rs`)**:
   - `record_experience` selalu menyisipkan baris baru meskipun pelajaran tersebut hanya mengulang pola lama (`C ~ 0` / IID clutter), tanpa pelacakan *reuse* (`fan-out`) maupun pengangkatan abstraksi (`fan-in` / *library refactoring*).
   - `context_preparer.rs` memanggil `search_experiences` memakai 4 kata pertama mentah pesan masuk, dan `CatalogGroomer` hanya merender tabel datar `knowledge/experiences/`.
3. **Triase Buta Manifest & `AntiConfabGate` Hardcoded (`task_triage.rs`, `anti_confab_gate.rs`, `context_preparer.rs`)**:
   - `TaskTriageEngine::triage_task` mengabaikan parameter `_manifest` dan hanya mengandalkan `contains(...)` sempit tanpa menilai kompleksitas komposisional lintas-domain atau kedalaman eksekusi yang dibutuhkan.
   - `context_preparer.rs` memanggil `AntiConfabGate::evaluate_discrepancy` dengan string hardcoded `"WhatsApp Story media upload with caption field"`, alih-alih bukti audit eksekusi aktual.
4. **`PredictionEngine` Terputus dari Alur Chat Utama (`process_message/mod.rs`, `prediction_engine.rs`)**:
   - Kalibrasi metakognitif (`NewMetacognitivePrediction` + `brier_score`) hanya dipanggil pada `scheduled_tick/task_executor.rs`, belum pernah dijalankan pada trafik obrolan interaktif (`process_message`).
5. **Probing Terisolasi Per-Skill Tanpa Uji Komposisi Lintas-Skala (`skill_scaffolder.py`, `plug.rs`)**:
   - `aina skill probe` hanya memverifikasi satu skill secara terpisah. Saat repository KB eksternal ditempelkan via `aina kb plug`, belum ada *Composition Probe* untuk mendeteksi tabrakan nama skill, konflik format saluran (misal link `file:///` atau tabel Markdown di aturan KB saat dipanggil dari WhatsApp), maupun jangkauan katalog lintas-skala.

Roadmap ini menuntaskan kelima celah koherensi tersebut melalui **Fase 23 hingga Fase 27** dengan **0 crate Rust tambahan** dan **0 pelanggaran netralitas upstream**.

---

## 🗺️ Roadmap Fase Implementasi & Pemetaan arc42

| Fase | Spesifikasi | Fokus Utama & Deliverables | Pemetaan arc42 | Status |
| :---: | :--- | :--- | :--- | :---: |
| **Fase 23** | [`PHASE_23_LIVE_COMPOSITIONAL_MANIFEST_AND_MULTI_ROOT_KB.md`](phases/PHASE_23_LIVE_COMPOSITIONAL_MANIFEST_AND_MULTI_ROOT_KB.md) | `DocumentScanner` depth-1/depth-2 & deduplikasi multi-root (`kegiatan/` + `knowledge/kegiatan/`), serta penyatuan `AgentCapabilityManifest` dinamis dari core tools + custom skills + KB skills ter-plug (`with_skills`) di `PersonaEngine` & `ContextPreparer` | ADR-001, ADR-004, ADR-020, QS-17 | COMPLETED |
| **Fase 24** | [`PHASE_24_MDL_EXPERIENCE_DISTILLATION_AND_REUSE_RECALL.md`](phases/PHASE_24_MDL_EXPERIENCE_DISTILLATION_AND_REUSE_RECALL.md) | Penambahan metrik graf komposisional (`reuse_count` / fan-out, `composed_from` / fan-in, `consolidated_into`), gerbang dedup-dan-reinforce MDL di SQLite & domain `experience.rs`, subcommand `aina experience distill`, pemeringkatan recall bebas-stopword, serta integrasi ringkasan distilasi di `CatalogGroomer` | ADR-001, ADR-020, RISK-20, QS-17 | COMPLETED |
| **Fase 25** | [`PHASE_25_EVIDENCE_DRIVEN_CONFAB_GATE_AND_DYNAMIC_TRIAGE.md`](phases/PHASE_25_EVIDENCE_DRIVEN_CONFAB_GATE_AND_DYNAMIC_TRIAGE.md) | Refactor `AntiConfabGate` dari string hardcoded Story ke ringkasan bukti eksekusi tool/audit aktual per chat, dan pemanfaatan penuh `AgentCapabilityManifest` di `TaskTriageEngine` untuk menilai kompleksitas komposisional (*Low/Medium/High/Critical*) + panduan kedalaman langkah dinamis | ADR-001, ADR-020, RISK-20, QS-17 | COMPLETED |
| **Fase 26** | [`PHASE_26_LIVE_METACOGNITIVE_CALIBRATION_LOOP.md`](phases/PHASE_26_LIVE_METACOGNITIVE_CALIBRATION_LOOP.md) | Integrasi siklus ex-ante `NewMetacognitivePrediction` dan ex-post `resolve_metacognitive_prediction` (*Brier score*) langsung di `ProcessIncomingMessageUseCase::execute` berdasar domain & tier hasil triase `ContextPreparer` | ADR-001, ADR-020, QS-17 | COMPLETED |
| **Fase 27** | [`PHASE_27_COMPOSITION_PROBE_AND_CROSS_SCALE_GATES.md`](phases/PHASE_27_COMPOSITION_PROBE_AND_CROSS_SCALE_GATES.md) | Penambahan `CompositionProbeReport` (`KbPlugEngine::probe_composition`) & perintah `aina kb probe` (deteksi tabrakan skill, hazard saluran WhatsApp, jangkauan katalog lintas-skala) + flag `--with-harness` di `aina skill probe` | ADR-004, ADR-020, RISK-20, QS-17 | COMPLETED |
| **Fase 28** | [`PHASE_28_COMPOSITIONAL_REFLECTION_LOOP.md`](phases/PHASE_28_COMPOSITIONAL_REFLECTION_LOOP.md) | Penyatuan siklus refleksi (`skills/activity-reflection/`), deteksi *calibration drift* (`assess_calibration_drift`, `aina metacog reflect`), distilasi MDL otomatis, serta guard eksekusi `cmd_adapt --apply` | ADR-001, ADR-004, ADR-020, QS-17 | COMPLETED |

---

## 🔒 Invarian Mutlak & Prinsip Komposisional

1. **Invarian Kemurnian Domain (`ADR-001`)**:
   - Seluruh kalkulasi kedekatan pengalaman (Jaccard/token overlap, subsumpsi MDL), penyusunan manifest dinamis, triase kapabilitas, dan probe aturan berada di `src/core/domain/` sebagai fungsi murni tanpa dependensi async/DB/HTTP.
2. **Invarian Netralitas Upstream (`ADR-004`)**:
   - Pemindaian multi-root dan *composition probe* wajib 100% agnostik terhadap nama proyek, organisasi, atau skrip eksternal mana pun.
3. **Invarian Backward Compatibility Skema & Format**:
   - Migrasi kolom baru pada `experience_records` SQLite dijalankan idempoten (`PRAGMA table_info`) dan `ExperienceRecord::from_markdown` tetap menerima format lama (`cue`, `lesson`, `evidence`, `confidence`).
4. **Invarian Nol Crate Tambahan**:
   - Seluruh algoritma pemeringkatan, distilasi MDL, dan pemeriksaan komposisi diimplementasikan murni memakai pustaka standar Rust (`std`) dan Python (`sys`, `re`, `pathlib`) yang telah tersedia.

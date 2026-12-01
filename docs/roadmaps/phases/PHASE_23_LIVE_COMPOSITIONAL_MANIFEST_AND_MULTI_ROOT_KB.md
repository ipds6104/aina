# 🧩 Fase 23: Live Compositional Manifest & Multi-Root Agnostic KB Discovery

> **Status**: COMPLETED (Aligned with ADR-001, ADR-004, ADR-020, QS-17)
> **Komponen Target**:
> - `src/core/domain/knowledge/scanner.rs`
> - `src/core/domain/metacognition/capability_registry.rs`
> - `src/core/domain/persona.rs`
> - `src/core/usecases/process_message/context_preparer.rs`
> **Prinsip**: *"Intrinsic Decomposition Across Repo Layouts. Live Self-Representation Composed from Active Parts."*

---

## 1. Problem Statement

1. **Manifest Kapabilitas Terputus dari Skill Terpasang**:
   - `AgentCapabilityManifest::default_manifest()` pada `persona.rs` dan `context_preparer.rs` hanya memuat daftar statis 7 tool bawaan, tanpa merefleksikan custom skills (`data/custom-skills/`) maupun skills eksternal yang terhubung lewat `aina kb plug`.
2. **Pemindaian Aktivitas Multi-Root Belum Menangani Depth-1 & Deduplikasi**:
   - `DocumentScanner::scan_activities` memeriksa `knowledge/kegiatan/`, `kegiatan/`, `activities/`, dan `projects/`, tetapi hanya membaca pola 2 subdirektori (`<base>/<p1>/<p2>/README.md`).
   - Aktivitas berbentuk 1 tingkat (`<base>/<slug>/README.md`) terlewat, dan aktivitas yang muncul ganda di `knowledge/kegiatan/` serta `kegiatan/` tidak dideduplikasi deterministik.

---

## 2. Solusi Teknis

1. **Perbaikan `DocumentScanner::scan_activities` (`scanner.rs`)**:
   - Dukung pemindaian depth-1 (`<base>/<slug>/README.md|index.md`) selain depth-2 (`<base>/<slug>/<periode>/README.md|index.md`).
   - Lakukan deduplikasi berdasar kunci kanonikal `(slug.to_lowercase(), periode.to_lowercase())` dengan prioritas jalur `knowledge/` lebih dulu agar entri ganda antar-root tidak mengotori `index.md`.
2. **Live Compositional Manifest (`capability_registry.rs` & `persona.rs`)**:
   - Tambahkan `SkillCapabilityInput` (murni domain) dan `AgentCapabilityManifest::with_skills(&self, skills: &[SkillCapabilityInput])` yang mendaftarkan skill aktif (`custom_skill` dan `plugged_kb`) sebagai `ToolContract` dengan `capability_tags` terindeks dari nama & deskripsi skill.
   - Tambahkan `PersonaEngine::build_live_manifest(&self)` untuk menyusun manifest hidup dari `AgentCapabilityManifest::default_manifest()` + custom skills + KB skills terpasang, lalu menggunakannya pada `build_prompt` dan `ContextPreparer`.

---

## 3. Kriteria Penerimaan (Acceptance Criteria)

- Unit test `scanner.rs` membuktikan aktivitas depth-1 dan duplikasi antara `knowledge/kegiatan/` vs `kegiatan/` terpindai rapi tanpa duplikat.
- Unit test `capability_registry.rs` membuktikan skill dinamis masuk menjadi `ToolContract` dan muncul di `to_prompt_context()`.
- Nol impor I/O/network baru di `src/core/domain/`.

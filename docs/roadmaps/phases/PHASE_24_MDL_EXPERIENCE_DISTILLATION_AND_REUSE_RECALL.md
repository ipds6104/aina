# 🧩 Fase 24: MDL Experience Distillation, Reuse Tracking, & Compositional Recall

> **Status**: COMPLETED (Aligned with ADR-001, ADR-020, RISK-20, QS-17)
> **Komponen Target**:
> - `src/core/domain/metacognition/experience.rs`
> - `src/core/ports/session_store.rs`
> - `src/adapters/driven/sqlite_store/{schema.rs, experience.rs, mod.rs}`
> - `src/core/domain/knowledge/groomer.rs`
> - `src/core/usecases/process_message/context_preparer.rs`
> - `src/adapters/driving/cli/commands/experience.rs`
> **Prinsip**: *"Subsumption Over IID Clutter (`C ~ 0` -> Reinforce). Refactoring Over Disjoint Rules (`C > 0` -> Lift Primitives)."*

---

## 1. Problem Statement

1. **Penumpukan IID di `experience_records`**:
   - Setiap `record_experience` selalu menyisipkan baris baru tanpa mengecek apakah pelajaran serupa sudah terwakili (`C(x_a, x_b -> x) ~ 0`).
   - Tidak ada pelacakan *fan-out* (`reuse_count`) maupun garis keturunan abstraksi *fan-in* (`composed_from`).
2. **Recall Keyword Mentah & Groomer Pasif**:
   - `ContextPreparer` hanya mengambil 4 kata pertama pesan (`word.len() >= 4`) tanpa membuang stopword umum, serta tidak memberi bobot pada pengalaman yang paling sering terbukti terpakai ulang.
   - `CatalogGroomer` hanya mendaftar seluruh `knowledge/experiences/*.md` tanpa menyoroti kandidat konsolidasi atau promosi menjadi `Skill` / invariant `procedures.md`.

---

## 2. Solusi Teknis

1. **Graf Komposisional `ExperienceRecord` (`experience.rs`)**:
   - Tambah field opsional/terbawa: `reuse_count: u32`, `composed_from: Vec<String>`, `consolidated_into: Option<String>` beserta helper domain murni:
     - `ExperienceConsolidator::significant_tokens(text)` (membuang stopword umum ID/EN).
     - `ExperienceConsolidator::jaccard_similarity(a, b)` & `find_subsuming_record(candidate, existing)`.
     - `ExperienceConsolidator::find_refactoring_clusters(records)` untuk mengelompokkan record aktif serumpun yang siap dikompres menjadi 1 abstraksi induk.
2. **Migrasi SQLite Idempoten & Reinforce-on-Duplicate (`sqlite_store/schema.rs` & `experience.rs`)**:
   - Tambah kolom `reuse_count`, `composed_from_json`, dan `consolidated_into` secara aman via pemeriksaan `PRAGMA table_info`.
   - Pada `record_experience`: jika ditemukan record aktif dalam domain yang sama dengan kemiripan `cue` + `lesson` tinggi (`>= 0.55`), perbarui `reuse_count = reuse_count + 1`, gabungkan `evidence` bila berbeda, perbarui `confidence`, dan kembalikan ID lama (tanpa menambah noise IID).
   - Pada `search_experiences` & `ContextPreparer`: saring hanya record aktif (`consolidated_into IS NULL`), cari lintas kata kunci bermakna (non-stopword), dan urutkan berdasar `reuse_count`, `confidence`, serta kecocokan kata kunci.
3. **CLI `aina experience distill` & Groomer Section Upgrade**:
   - Tambahkan subcommand `aina experience distill [--apply] [--json]` yang mengidentifikasi duplikasi atau klaster refaktorisasi di SQLite.
   - Upgrade `CatalogGroomer` untuk menampilkan metrik `reuse_count` serta bagian *Kandidat Promosi Skill / Refaktorisasi* bagi pengalaman dengan `reuse_count >= 2` atau klaster serumpun.

---

## 3. Kriteria Penerimaan (Acceptance Criteria)

- Mencatat dua `NewExperienceRecord` berpola identik/mirip di domain yang sama tidak menggandakan baris SQLite, melainkan menaikkan `reuse_count` dan menggabung `evidence`.
- `find_refactoring_clusters` dan `aina experience distill` mengidentifikasi grup pengalaman serumpun dan menyusun record induk dengan `composed_from` terisi serta anak ditandai `consolidated_into`.
- `ContextPreparer` mengambil pengalaman relevan bermakna meski pesan diawali stopword umum ("tolong dong Aina cek...").

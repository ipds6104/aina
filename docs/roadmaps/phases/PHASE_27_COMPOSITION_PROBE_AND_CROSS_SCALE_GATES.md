# 🧩 Fase 27: Cross-Scale Composition Probe & Compatibility Gates

> **Status**: COMPLETED (Aligned with ADR-004, ADR-020, RISK-20, QS-17)
> **Komponen Target**:
> - `src/core/domain/knowledge/plug.rs`
> - `src/adapters/driving/cli/commands/kb.rs`
> - `skills/skill-builder/scripts/skill_scaffolder.py`
> **Prinsip**: *"Validate Parts Individually, Then Probe Cross-Module Composition (`C(harness, kb_skills)`) Before Production Drift."*

---

## 1. Problem Statement

1. `aina skill probe <name>` di `skill_scaffolder.py` hanya menguji satu skill secara terisolasi.
2. Saat `aina kb plug` memasang repository Knowledge Base eksternal lengkap dengan banyak skill domain dan berkas panduan (`GEMINI.md` / `guidelines.md`), tidak ada pemeriksaan komposisi lintas-skala:
   - Tabrakan nama skill antara skill KB vs skill custom runtime (`data/custom-skills/`) atau built-in (`skills/`).
   - Instruksi di skill/panduan KB eksternal yang melanggar aturan platform WhatsApp Aina (misal tautan `file:///`, tabel Markdown mentah, atau path host privat hardcoded).
   - Keterjangkauan katalog lintas-root (`index.md`, `kegiatan/`, `universal/`).

---

## 2. Solusi Teknis

1. **`CompositionProbeReport` & `KbPlugEngine::probe_composition` (`plug.rs`)**:
   - Periksa tiga skala dalam satu struktur deterministik `CompositionProbeReport`:
     - **Skala Mikro (Namespace)**: deteksi duplikasi nama antara KB skills vs custom skills (`data/custom-skills/`) & built-in skills (`skills/`).
     - **Skala Meso (Channel & Portability Hygiene)**: pindai `GEMINI.md` / `guidelines.md` dan `SKILL.md` di KB aktif untuk pola berbahaya saat dikomposisikan dengan WhatsApp harness (`file:///`, instruksi membuat tabel Markdown mentah untuk chat WA, atau path absolut mesin lokal seperti `/Users/` / `/home/` / `C:\`). Laporkan sebagai peringatan terstruktur (*adapter hints*) tanpa memblokir domain sah.
     - **Skala Makro (Catalog Coherence)**: pastikan `index.md` mutakhir atau setidaknya direktori konten (`knowledge/` / `kegiatan/` / `docs/`) memiliki jangkauan indeks dan bebas duplikasi root ganda `workspace/knowledge` yang masih terpisah.
2. **CLI `aina kb probe [--json]` & Output Ringkas di `aina kb plug` (`kb.rs`)**:
   - Tambahkan subcommand `aina kb probe` (mendukung `--json` untuk inspeksi agentic) dan jalankan ringkasan probe saat `aina kb plug`.
3. **Composition Check pada `aina skill probe` (`skill_scaffolder.py`)**:
   - Tambahkan flag `--with-harness` (serta pemeriksaan ringan bawaan yang non-fatal sebagai `channel_compatibility` / `namespace_collision`) pada `cmd_probe` untuk mendeteksi potensi tabrakan nama dengan global/plugged skills maupun keluaran `file:///` pada skrip/dokumentasi skill.

---

## 3. Kriteria Penerimaan (Acceptance Criteria)

- `KbPlugEngine::probe_composition` mendeteksi tabrakan nama skill dan pola `file:///` di unit test `plug.rs`.
- `aina kb probe --json` menghasilkan laporan JSON deterministik dengan exit code terdefinisi.
- `python3 skills/skill-builder/scripts/skill_scaffolder.py probe <skill> --with-harness` lulus uji pada built-in/temp skill.

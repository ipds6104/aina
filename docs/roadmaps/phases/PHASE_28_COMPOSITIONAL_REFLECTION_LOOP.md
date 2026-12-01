# Fase 28: Compositional Reflection Loop & Calibration Drift Coherence

> **Status**: COMPLETED  
> **Landasan Paper**: Elmoznino et al. (*"Defining and Generating Compositional Structure"*, arXiv:2610.20922v1) — *Open-ended Library Compression*, *Nonstationary Calibration & Drift Adaptation*, dan *Cross-Scale Composition Verification*.

---

## 1. Masalah Sebelum Fase 28

Meskipun Fase 23-27 telah membangun blok *Compositional Manifest* (`with_skills`), *MDL Experience Distillation* (`aina experience distill`), *Live Metacognitive Calibration* (`metacognitive_predictions` + *Brier score*), dan *Composition Probe* (`aina kb probe`), siklus refleksi harian Aina (`skills/activity-reflection/`) masih berdiri terpisah:

1. **Refleksi Harian Buta Metakognisi (Terputus dari Fase 25-26)**: `reflect.py` hanya mengevaluasi `scheduled_task_runs` dan `status_journal.jsonl`, belum memeriksa apakah *Brier score* pada domain chat atau tugas tertentu sedang memburuk (*calibration drift* akibat lingkungan *nonstationary*).
2. **Siklus Kompresi Pengalaman Tidak Otomatis (Terputus dari Fase 24)**: `reflect.py` membaca `experience_records` dengan query `LIKE %...%` mentah tanpa menyaring `consolidated_into IS NULL` serta tidak memicu/memantau hasil `aina experience distill` (klasterisasi MDL dan kandidat promosi `reuse_count >= 2`).
3. **Audit Komposisi KB Tidak Terjadwal (Terputus dari Fase 27)**: Temuan lintas-skala dari `aina kb probe` tidak muncul dalam laporan inspeksi/evaluasi refleksi harian.
4. **Hazard Eksekusi di `cmd_adapt --apply`**: Saran reflektif yang berbentuk instruksi diagnosa teks (`action: "experience_distill"`) berisiko dijalankan langsung ke `subprocess.run(..., shell=True)` saat `reflect.py adapt --apply` dipanggil cron harian.

---

## 2. Arsitektur Solusi (Single Source of Truth, Zero Duplication)

1. **Domain Drift & Reflection Assessment di Rust (`src/core/domain/metacognition/prediction_engine.rs`)**:
   - Menambahkan `DomainDriftAlert` dan `CalibrationDriftReport` beserta fungsi murni `assess_calibration_drift(predictions, window_hours, now_epoch)`.
   - Mengevaluasi jendela waktu terkini (default 24 jam) terhadap seluruh prediksi selesai untuk mendeteksi domain yang mengalami lonjakan *Brier score* (`mean_brier >= 0.22`) atau tingkat kegagalan tinggi (`failure_rate >= 0.40`).
2. **Kanoni CLI `aina metacog reflect` (`src/adapters/driving/cli/commands/system.rs`)**:
   - Menyatukan `assess_calibration_drift`, `store.distill_experiences(apply_distill)`, dan ringkasan `AgentCapabilityManifest` dalam satu output `--json` atau ringkasan manusiawi, memakai satu jalur kode domain tanpa duplikasi rumus.
3. **Integrasi Tipis & Aman di `skills/activity-reflection/scripts/reflect.py`**:
   - Memanggil CLI kanonik `aina metacog reflect --json` dan `aina kb probe --json` (tanpa menduplikasi perhitungan Brier/MDL/probe di Python), dilengkapi fallback baca SQLite bersih (`consolidated_into IS NULL` + pengecualian placeholder).
   - Memperbaiki `find_matching_experience` memakai pencocokan token bermakna (non-stopword) dan mengeksklusikan baris anak yang sudah terkonsolidasi.
   - Memisahkan aksi `suggest`/`adapt`: hanya aksi CLI deterministik (`edit`, `discover_interest`, `cli`) yang dieksekusi saat `--apply`, sedangkan aksi diagnosa/promosi (`experience_distill`, `promotion_candidate`, `kb_probe_review`) dicetak aman sebagai agenda tindak lanjut agen.

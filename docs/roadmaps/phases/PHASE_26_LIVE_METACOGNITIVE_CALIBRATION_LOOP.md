# 🧩 Fase 26: Live Metacognitive Prediction & Calibration Loop in Chat Flow

> **Status**: COMPLETED (Aligned with ADR-001, ADR-020, QS-17)
> **Komponen Target**:
> - `src/core/usecases/process_message/context_preparer.rs`
> - `src/core/usecases/process_message/mod.rs`
> - `src/core/domain/metacognition/prediction_engine.rs`
> **Prinsip**: *"Continuous Online Brier Calibration Across Interactive Traffic, Not Only Cron."*

---

## 1. Problem Statement

`PredictionEngine` (`NewMetacognitivePrediction`, `resolve_metacognitive_prediction`, dan perhitungan `brier_score`) saat ini hanya terhubung ke `scheduled_tick/task_executor.rs`. Jalur chat interaktif utama (`ProcessIncomingMessageUseCase::execute`) belum pernah mencatat prediksi pre-flight maupun menyelesaikan skor hasil aktual pasca-eksekusi `agent_engine`, sehingga statistik kalibrasi (`aina system` / `/api/metacognition/`) buta terhadap kualitas eksekusi chat sehari-hari.

---

## 2. Solusi Teknis

1. **Pembawa Metadata Prediksi pada `ContextPreparation::Ready` (`context_preparer.rs`)**:
   - Sertakan `prediction: Option<NewMetacognitivePrediction>` (atau bangun `TriageOutcome` terstruktur dengan konstruktor/akses kompatibel) hasil dari `TaskTriageEngine::assess_compositional_depth` pada fase `prepare`.
2. **Siklus Ex-Ante -> Eksekusi -> Ex-Post di `ProcessIncomingMessageUseCase::execute` (`process_message/mod.rs`)**:
   - Sebelum memanggil `agent_engine.execute_with_capability`, catat `NewMetacognitivePrediction` secara best-effort via `self.session_store.record_metacognitive_prediction(&pred).await` (non-blocking terhadap kegagalan DB sekunder).
   - Catat waktu mulai eksekusi dengan `std::time::Instant::now()`.
   - Setelah `agent_engine.execute_with_capability` selesai:
     - Jika sukses (`Ok(_)`): panggil `resolve_metacognitive_prediction(&pred_id, 1.0, duration_secs, None).await` (atau deteksi keluaran error gateway eksplisit seperti sinyal gagal internal jika relevan).
     - Jika gagal (`Err(e)`): panggil `resolve_metacognitive_prediction(&pred_id, 0.0, duration_secs, Some(&err_str)).await`.

---

## 3. Kriteria Penerimaan (Acceptance Criteria)

- Menjalankan `ProcessIncomingMessageUseCase::execute` (baik skenario sukses maupun gagal) mencatat entri `metacognitive_predictions` dan menyelesaikannya (`actual_outcome` `1.0` atau `0.0` dengan `brier_score` valid).
- Seluruh pengujian existing `context_preparer.rs` dan `process_message/mod.rs` tetap kompilasi bersih dan lulus.

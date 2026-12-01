use crate::adapters::driving::cli::workspace_resolver::{resolve_kb_workspace, resolve_workspace};
use crate::core::domain::knowledge::KbPlugEngine;
use crate::core::domain::KnowledgeEngine;
use std::path::Path;

pub fn handle_kb(args: &[String]) -> anyhow::Result<()> {
    if args.is_empty() {
        eprintln!("Operasi kb belum ditentukan. Gunakan: status, plug, unplug, probe, sync, lint, groom, schedule, search");
        std::process::exit(1);
    }

    let sub = args[0].as_str();
    let runtime_ws = resolve_workspace(args);
    let ws = resolve_kb_workspace(args);
    let is_json = args.iter().any(|a| a == "--json");
    let auto_heal = args.iter().any(|a| a == "--auto-heal");

    match sub {
        "status" => {
            let status = KbPlugEngine::get_status(&runtime_ws, None);
            if is_json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!("Status Knowledge Base Aktif:\n");
                println!(
                    "• Mode Plugging      : {}",
                    if status.is_plugged {
                        "Terpasang Eksternal (Plugged Repo)"
                    } else {
                        "Standalone (Berbagi Folder Workspace)"
                    }
                );
                println!("• Runtime Workspace  : {}", status.workspace_dir);
                println!("• Lokasi KB Aktif    : {}", status.effective_kb_dir);
                if let Some(ref remote) = status.git_remote {
                    println!("• Git Remote URL     : {}", remote);
                }
                println!(
                    "• Struktur Katalog   : {}",
                    if status.has_index_md {
                        "index.md tersedia"
                    } else if status.has_knowledge_dir {
                        "knowledge/ ada (jalankan `aina kb groom`)"
                    } else {
                        "Repo eksternal (README/docs)"
                    }
                );
                println!(
                    "• Panduan Domain     : {}",
                    if status.has_guidelines_md {
                        "Tersedia (GEMINI.md / guidelines.md)"
                    } else {
                        "-"
                    }
                );
                if status.connected_skills.is_empty() {
                    println!("• Skills KB Terhubung: Tidak ada");
                } else {
                    println!("• Skills KB Terhubung: {}", status.connected_skills.join(", "));
                }
                if status.duplicate_workspace_kb {
                    println!(
                        "\nPERHATIAN: Folder `{}/knowledge` lokal masih ada dari sebelum plug. Simpan catatan baru ke `{}` agar tidak terpecah.",
                        status.workspace_dir, status.effective_kb_dir
                    );
                }
            }
            Ok(())
        }
        "plug" => {
            if args.len() < 2 || args[1].starts_with("--") {
                eprintln!("Error: Path direktori atau URL Git repository KB wajib disertakan.");
                eprintln!("Contoh: aina kb plug https://github.com/my-org/knowledge-base.git");
                eprintln!("   atau aina kb plug workspaces/team-kb");
                std::process::exit(1);
            }
            let target = &args[1];
            let mut dest_override: Option<&Path> = None;
            let mut idx = 2;
            while idx < args.len() {
                if (args[idx] == "--dest" || args[idx] == "-d") && idx + 1 < args.len() {
                    dest_override = Some(Path::new(&args[idx + 1]));
                    idx += 2;
                    continue;
                }
                idx += 1;
            }
            let status = KbPlugEngine::plug_kb(&runtime_ws, None, target, dest_override)?;
            let probe = KbPlugEngine::probe_composition(&runtime_ws, Path::new(&status.effective_kb_dir));
            if is_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": status,
                        "composition_probe": probe,
                    }))?
                );
            } else {
                println!("Knowledge Base eksternal berhasil dipasang!\n");
                println!("• Lokasi KB Aktif    : {}", status.effective_kb_dir);
                if let Some(ref remote) = status.git_remote {
                    println!("• Git Remote         : {}", remote);
                }
                println!(
                    "• Skills Terhubung   : {}",
                    if status.connected_skills.is_empty() {
                        "-".to_string()
                    } else {
                        status.connected_skills.join(", ")
                    }
                );
                if !probe.findings.is_empty() {
                    println!(
                        "• Probe Komposisi    : {} peringatan (jalankan `aina kb probe` untuk detail)",
                        probe.warnings_count
                    );
                }
                if status.duplicate_workspace_kb {
                    println!(
                        "\nCATATAN: Folder `{}/knowledge` tetap dipertahankan secara aman. Mulai sekarang `aina kb` & agent memprioritaskan `{}`.",
                        status.workspace_dir, status.effective_kb_dir
                    );
                }
            }
            Ok(())
        }
        "unplug" => {
            let unlinked = KbPlugEngine::unplug_kb(&runtime_ws, None)?;
            if is_json {
                println!("{}", serde_json::json!({ "unplugged": true, "unlinked_skills": unlinked }));
            } else {
                println!("Knowledge Base eksternal dilepas ({} symlink skill dibersihkan).", unlinked);
                println!("Aina kembali memakai workspace aktif: {:?}", runtime_ws);
            }
            Ok(())
        }
        "sync" => {
            let mut msg = None;
            let mut idx = 1;
            while idx < args.len() {
                if (args[idx] == "--message" || args[idx] == "-m") && idx + 1 < args.len() {
                    msg = Some(args[idx + 1].as_str());
                    idx += 2;
                    continue;
                }
                idx += 1;
            }
            let result = KnowledgeEngine::sync_workspace(&ws, msg)?;
            if is_json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                println!("Sinkronisasi Knowledge Base ({:?}) selesai:", ws);
                println!("• Pull  : {} ({})", result.pulled, result.pull_summary);
                println!("• Commit: {}", if result.committed { result.commit_message.as_deref().unwrap_or("-") } else { "Tidak ada perubahan" });
                println!("• Push  : {} ({})", result.pushed, result.push_summary);
            }
            Ok(())
        }
        "lint" => {
            let report = KnowledgeEngine::lint(&ws, auto_heal);
            if is_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("📋 Laporan Kerapian Knowledge Base (Workspace: {:?}):\n", ws);
                if report.is_clean {
                    println!("✅ KNOWLEDGE BASE BERSIH & RAPI! (0 Pelanggaran)");
                    if report.auto_healed {
                        println!("   (Telah dilakukan perbaikan dan kompilasi ulang otomatis)");
                    }
                } else {
                    println!("⚠️ DITEMUKAN {} PELANGGARAN KERAPIAN:\n", report.violations_count);
                    for (i, v) in report.violations.iter().enumerate() {
                        println!("{}. [{}] {}:", i + 1, v.severity, v.rule);
                        println!("   Berkas: {}", v.file);
                        println!("   Pesan:  {}\n", v.message);
                    }
                    println!("Tips: Jalankan `aina kb lint --auto-heal` untuk perbaikan otomatis.");
                }
            }
            if !report.is_clean {
                std::process::exit(1);
            }
            Ok(())
        }
        "groom" => {
            println!("🧹 Mengompilasi katalog knowledge base untuk {:?}...", ws);
            let catalog = KnowledgeEngine::groom_knowledge_base(&ws)?;
            println!("✅ Katalog `knowledge/index.md` berhasil diperbarui ({} karakter).", catalog.len());
            Ok(())
        }
        "schedule" => {
            let activities = KnowledgeEngine::scan_activities(&ws);
            let mut with_deadlines: Vec<_> = activities
                .into_iter()
                .filter(|a| a.deadline.is_some() && a.status != "completed" && a.status != "archived")
                .collect();
            with_deadlines.sort_by(|a, b| a.deadline.cmp(&b.deadline));

            if is_json {
                println!("{}", serde_json::to_string_pretty(&with_deadlines)?);
            } else {
                println!("📅 Ringkasan Jadwal & Tenggat Waktu (Workspace: {:?}):\n", ws);
                if with_deadlines.is_empty() {
                    println!("(Tidak ada tenggat waktu aktif)");
                } else {
                    for (i, act) in with_deadlines.iter().enumerate() {
                        println!(
                            "{}. [{}] {} - PIC: {} (Periode: {})",
                            i + 1,
                            act.deadline.as_deref().unwrap_or("-"),
                            act.nama,
                            act.pic.as_deref().unwrap_or("-"),
                            act.periode
                        );
                    }
                }
            }
            Ok(())
        }
        "search" => {
            if args.len() < 2 || args[1].starts_with("--") {
                eprintln!("Kueri pencarian belum disertakan. Contoh: aina kb search \"reimbursement\"");
                std::process::exit(1);
            }
            let query = &args[1];
            let report = KnowledgeEngine::search(&ws, query);

            if is_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("🔍 Hasil Pencarian Knowledge Base (Workspace: {:?}):\n", ws);
                println!(
                    "Kata Kunci: \"{}\" | Ditemukan: {} kecocokan (dalam {}ms, {} berkas dipindai)\n",
                    report.query, report.total_matches, report.duration_ms, report.files_scanned
                );

                if report.results.is_empty() {
                    println!("(Tidak ada dokumen yang cocok dengan kata kunci tersebut)");
                } else {
                    for (i, r) in report.results.iter().enumerate() {
                        let heading = r.section_heading.as_deref().unwrap_or("-");
                        println!("{}. [{}] L{} (Bagian: {})", i + 1, r.relative_path, r.line_number, heading);
                        println!("   \"{}\"\n", r.snippet);
                    }
                }
            }
            Ok(())
        }
        "probe" => {
            let status = KbPlugEngine::get_status(&runtime_ws, None);
            let report = KbPlugEngine::probe_composition(
                &runtime_ws,
                Path::new(&status.effective_kb_dir),
            );
            if is_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("🔬 Composition Probe Lintas Skala (KB: {}):\n", status.effective_kb_dir);
                println!(
                    "• Status Komposisi : {}",
                    if report.is_clean {
                        "✅ BERSIH (siap komposisi)"
                    } else {
                        "⚠️ ADA PERINGATAN ADAPTASI"
                    }
                );
                println!("• Skills Diperiksa : {}", report.skills_checked);
                println!("• Jumlah Peringatan: {}\n", report.warnings_count);
                for (i, f) in report.findings.iter().enumerate() {
                    println!("{}. [{} | {} | {}] {}", i + 1, f.scale.to_uppercase(), f.severity, f.code, f.target);
                    println!("   {}\n", f.message);
                }
            }
            Ok(())
        }
        _ => {
            eprintln!("Subcommand kb tidak dikenal: `{}`", sub);
            std::process::exit(1);
        }
    }
}

pub mod commands;
pub mod workspace_resolver;

pub struct CliDispatcher;

impl CliDispatcher {
    pub fn print_help() {
        println!(
            r#"Aina CLI - High-Performance Agentic Utilities

PENGGUNAAN:
    aina [SUBCOMMAND] [OPTIONS]
    aina [server | daemon]    # Menjalankan daemon webhook Aina (default)

    archive search [query]    Pencarian instan riwayat obrolan (FTS5 BM25 + Filter Temporal)
                              Options:
                                --since, -s <durasi>    Filter durasi lampau (misal: 1h, 24h, 7d, 30d)
                                --days, -d <n>          Filter n hari terakhir (alias cepat --since nd)
                                --from <YYYY-MM-DD>     Filter tanggal/waktu awal (misal: 2026-09-01)
                                --to <YYYY-MM-DD>       Filter tanggal/waktu akhir (misal: 2026-09-10)
                                --limit, -l <n>         Batas hasil (default: 10)
                                --workspace, -w <dir>   Path workspace (default: workspaces/default)
                                --json                  Output format JSON terstruktur

    archive import <file>     Impor arsip obrolan WhatsApp (.zip / .txt) ke SQLite lokal
                              Options:
                                --slug, -s <nama>       Nama folder / pengenal obrolan
                                --no-media              Lewati ekstraksi dokumen dan lampiran media
                                --workspace, -w <dir>   Path workspace (default: workspaces/default)

    archive stats             Statistik arsip obrolan di workspace
                              Options:
                                --workspace, -w <dir>   Path workspace (default: workspaces/default)
                                --json                  Output format JSON terstruktur

    kb status                 Lihat KB aktif (standalone vs plugged repo), skill KB & peringatan duplikat
                              Options:
                                --json                  Output format JSON terstruktur

    kb plug <url|path>        Pasang repo Git Knowledge Base eksternal & hubungkan skill bawaannya
                              Options:
                                --dest, -d <dir>        Direktori tujuan clone (untuk input URL Git)
                                --json                  Output format JSON terstruktur

    kb unplug                 Lepas pemasangan repo Knowledge Base eksternal

    kb sync                   Pull, groom, commit & push Knowledge Base aktif ke remote Git
                              Options:
                                --message, -m <text>    Pesan commit kustom
                                --workspace, -w <dir>   Target direktori eksplisit

    kb lint                   Pemeriksaan kepatuhan kriteria kerapian Knowledge Base
                              Options:
                                --workspace, -w <dir>   Path workspace (default: plugged KB / default)
                                --auto-heal             Perbaiki struktur & kompilasi ulang otomatis
                                --json                  Output format JSON terstruktur

    kb groom                  Kompilasi ulang katalog `knowledge/index.md` deterministik
                              Options:
                                --workspace, -w <dir>   Path workspace (default: plugged KB / default)

    kb schedule               Tampilkan ringkasan tenggat waktu (deadlines)
                              Options:
                                --workspace, -w <dir>   Path workspace (default: plugged KB / default)

    audit [actions|summary|diag|transcripts] Audit jejak tindakan WhatsApp & Antigravity CLI
                              Subcommands:
                                actions                 Audit seluruh aksi & pesan WhatsApp yang ditangani Aina
                                summary                 Ringkasan agregat metrik audit, respons, dan frekuensi alat
                                diag, diagnostics       Diagnostik mendalam memori, repositori workspace, dan sistem
                                transcripts             Pencarian langsung pada transkrip log Antigravity CLI
                              Options:
                                --query, -q <text>      Pencarian kata kunci pada audit trail
                                --status <status>       Filter status aksi (success, failed, recorded, ignored)
                                --errors-only, -e       Hanya tampilkan langkah yang berstatus ERROR
                                --limit, -l <n>         Batas hasil (default: 20)
                                --json                  Output format JSON terstruktur

    workspace info            Informasi status & metadata workspace aktif
                              Options:
                                --workspace, -w <dir>   Path workspace (default: AGENT_WORKSPACE / default)
                                --json                  Output format JSON terstruktur

    workspace init <path>     Inisialisasi direktori workspace baru (di mana saja di disk)
                              Options:
                                --title, -t <nama>      Judul / deskripsi domain workspace
                              
    workspace sync            Tarik perubahan, kompilasi index, commit, dan push ke Git
                              Options:
                                --workspace, -w <dir>   Path workspace
                                --message, -m <text>    Custom commit message
                                --json                  Output format JSON

    workspace link <git-url>  Hubungkan workspace ke Git origin remote (auto .gitignore)

    workspace gh-status       Periksa status autentikasi GitHub CLI (`gh`)

    workspace gh-device       Mulai login GitHub via Device Code OAuth (Non-Blocking)
                              Subcommand: start (default), poll

    workspace gh-login <pat>  Login ke GitHub CLI secara non-interaktif via Personal Access Token

    workspace gh-create <n>   Buat repositori GitHub baru secara instan via `gh`
                              Options:
                                --public                Buat repositori publik (default: private)

    clone <git-url> [path]    Clone repositori GitHub knowledge base yang sudah ada
                              (Otomatis sinkronisasi, lint, dan generate katalog index.md)

    sync                      Alias cepat untuk `workspace sync`

    link <git-url>            Alias cepat untuk `workspace link`

    gh-device                 Alias cepat untuk `workspace gh-device start`

    gh-poll                   Alias cepat untuk `workspace gh-device poll`

    gh-login <pat>            Alias cepat untuk `workspace gh-login`

    whatsapp status           Status pipeline multi-session WhatsApp (Bot Utama & Companion)
                              Options:
                                --json                  Output format JSON terstruktur

    status                    Alias cepat untuk `whatsapp status`

    user list                 Daftar seluruh profil rekan kerja & wewenang (Profiling Memory)
                              Options:
                                --json                  Output format JSON terstruktur

    user get <jid>            Detail profil & wewenang rekan kerja spesifik
                              Options:
                                --json                  Output format JSON terstruktur

    user set <jid>            Perbarui/simpan profil & wewenang rekan kerja
                              Options:
                                --name <nama>           Nama rekan kerja
                                --role <peran>          Peran / jabatan tim
                                --authority <level>     Tingkat wewenang (admin | staff | guest)
                                --notes <catatan>       Catatan otorisasi & izin yang diberikan

    user search <query>       Cari profil rekan kerja berdasarkan kata kunci
                              Options:
                                --json                  Output format JSON terstruktur

    activity [list|get|add|edit|toggle|delete|sync|run] Manajemen Baseline & Custom Activities Terjadwal
                              Subcommands:
                                list                    Daftar seluruh aktivitas (baseline & custom)
                                get <slug|id>           Detail lengkap konfigurasi aktivitas
                                add <slug>              Tambah aktivitas kustom persisten
                                edit <slug|id>          Ubah jadwal, target, atau prompt aktivitas
                                toggle <slug|id>        Aktifkan / non-aktifkan aktivitas
                                enable <slug|id>        Aktifkan aktivitas
                                disable <slug|id>       Non-aktifkan aktivitas
                                delete <slug|id>        Hapus custom activity (reset baseline)
                                sync                    Sinkronisasi baseline & custom JSON ke scheduler
                                run <slug|id>           Uji coba eksekusi instan di terminal
                              Options:
                                --all, -a               Tampilkan semua aktivitas (termasuk non-aktif)
                                --baseline, -b          Hanya tampilkan baseline bawaan sistem
                                --custom, -c            Hanya tampilkan custom dynamic activities
                                --category <cat>        Filter kategori (status, briefing, reminder, maintenance, custom)
                                --json                  Output format JSON terstruktur

    schedule list             Daftar tugas & riset terjadwal aktif
                              Options:
                                --all                   Tampilkan semua tugas (termasuk non-aktif)
                                --json                  Output format JSON terstruktur

    schedule add              Tambah tugas pengingat atau riset terjadwal baru
                              Options:
                                --title <judul>         Judul pengingat / tugas
                                --type <agent|notify>   Tipe: 'agent' (riset/tindakan AI) atau 'notify' (pesan teks langsung)
                                --target <jid>          Target WhatsApp (misal: 628xxx@s.whatsapp.net)
                                --when <once|daily|interval> Tipe: 'once' (satu kali), 'daily' (tiap hari), 'interval' (berkala)
                                --time <waktu>          Waktu eksekusi (misal: '07:30', '22:26', '+10m', '+1h')
                                --payload <pesan>       Prompt riset (untuk agent) atau teks pesan (untuk notify)

    schedule delete <id>      Hapus tugas terjadwal berdasarkan ID

    persona diag              Diagnostik & observabilitas Persona Status Engine
                              Options:
                                --json                  Output format JSON terstruktur

    persona journal           Riwayat jurnal publikasi status WhatsApp Aina
                              Options:
                                --limit <n>             Jumlah entri yang ditampilkan (default: 10)
                                --json                  Output format JSON terstruktur

    persona check             Periksa evaluasi slot dan kuota status WhatsApp saat ini

    persona post              Eksekusi pembuatan & publikasi status WhatsApp Aina
                              Options:
                                --slot <slot>           Override slot (pagi, siang, sore, malam)
                                --force                 Bypass kuota/peluang posting
                                --dry-run               Simulasi tanpa generate/upload

    model get                 Tampilkan model AI aktif saat ini
                              Options:
                                --json                  Output format JSON terstruktur

    model list                Daftar model AI yang didukung dan status aktifnya
                              Options:
                                --json                  Output format JSON terstruktur

    model set <model_name>    Ganti model AI aktif secara instan di runtime
                              Options:
                                --json                  Output format JSON terstruktur

    version, -v, --version    Informasi versi binary, commit hash, dan daftar kapabilitas aktif
                              Options:
                                --check, -c             Periksa & bandingkan commit dengan upstream GitHub
                                --json                  Output format JSON terstruktur

    update [check]            Periksa pembaruan commit dan fitur baru dari upstream repo GitHub
                              Options:
                                --json                  Output format JSON terstruktur

    agy [status|check|update|rollback] Observabilitas versi & Canary-Verified Updater Antigravity CLI (`agy`)
                              Subcommands:
                                status                  Tampilkan versi `agy` terpasang, manifest resmi, & status proteksi
                                check                   Cek manifest rilis resmi secara langsung + changelog terbaru
                                update                  Download + verifikasi SHA-512 + Canary flag/JSON + atomic swap
                                rollback                Kembalikan biner `agy` ke versi sebelumnya (`agy.prev`)
                              Options:
                                --dry-run               Simulasi pembaruan tanpa mengubah biner
                                --force                 Paksa pembaruan meski versi sama
                                --skip-llm-canary       Lewati dry-run LLM live (hanya verifikasi SHA-512 + flag CLI)
                                --json                  Output format JSON terstruktur

    skill [list|init|install|test|validate|delete|sync] Manajemen, Scaffolding & Git Installer Custom Skills
                              Subcommands:
                                list                    Daftar seluruh custom skill yang terpasang
                                init <name>             Scaffold skill kustom baru di `data/custom-skills/`
                                install <url>           Install skill dari repositori Git atau folder lokal
                                test <name>             Jalankan suite pengujian otomatis custom skill
                                validate <name>         Validasi kepatuhan format & OpSec
                                delete <name>           Hapus custom skill dari volume persisten
                                sync                    Sinkronisasi custom skills ke Git repository
                              Options:
                                --template, -t <tpl>    Pilihan template: minimal, api, cli, data
                                --skill, -s <name>      Nama skill spesifik (dari multi-skill repo)
                                --all, -a               Install semua skill dari repository
                                --desc, -d <desc>       Deskripsi fungsi skill
                                --force, -f             Timpa / konfirmasi penghapusan

    metacog [diag|capabilities|calibration|reflect] Observabilitas Metakognisi & Kalibrasi Self-Awareness
                              Subcommands:
                                diag, diagnostics       Representasi diri R, ringkasan Brier score, dan status kalibrasi
                                capabilities            Daftar kontrak tools, limit memori, batas OS, dan domain
                                calibration             Statistik kalibrasi probabilistik (Brier Score, reliability diagram)
                                reflect                 Evaluasi drift kalibrasi terkini + ringkasan distilasi MDL Experience Library
                              Options:
                                --domain <domain>       Filter domain tertentu
                                --limit <n>             Batas entri prediksi (default: 10)
                                --hours <n>             Jendela evaluasi drift untuk reflect (default: 24)
                                --apply-distill         Terapkan konsolidasi MDL saat menjalankan reflect
                                --json                  Output format JSON terstruktur

    experience [list|search|get|add] Perpustakaan Pengalaman & Pelajaran Teruji (Harness² Paradigm)
                              Subcommands:
                                list                    Daftar pengalaman & pelajaran yang tersimpan
                                search <query>          Pencarian teks instan cue, lesson, atau evidence
                                get <id>                Tampilkan detail dalam format Markdown EXPERIENCE.md
                                add                     Tambah entri pengalaman baru (--cue, --lesson, --evidence)
                              Options:
                                --domain <domain>       Filter domain tertentu
                                --limit, -l <n>         Batas entri (default: 20)
                                --json                  Output format JSON terstruktur

    policy status             Status capability tur: siapa pengirim terverifikasi & wewenangnya
                              Options:
                                --json                  Output format JSON terstruktur

    policy trust-group [jid]  Usulkan verifikasi grup tim kerja (wajib capability Admin)
                              Options:
                                --reason <teks>         Alasan / konteks keputusan
                                --json                  Output format JSON terstruktur

    policy untrust-group [jid] Cabut verifikasi grup (kembali Zero Implicit Trust)
                              Options:
                                --json                  Output format JSON terstruktur

    policy grant-user <jid>   Beri wewenang rekan kerja (staff/atasan) — tidak bisa `admin`
                              Options:
                                --authority <level>     staff | atasan (default: staff)
                                --role <peran>          Label peran, misal "Rekan Kerja BPS Mempawah"
                                --notes <catatan>       Catatan audit
                                --json                  Output format JSON terstruktur

    policy revoke-user <jid>  Cabut wewenang pengguna (kembali guest)
                              Options:
                                --json                  Output format JSON terstruktur

    progress status           Cek durasi berjalan tur aktif & sisa cooldown kabar progres
                              Options:
                                --json                  Output format JSON terstruktur

    progress "<pesan>"        Kirim update progres singkat (1-2 kalimat) ke chat aktif (anti-spam)
                              Options:
                                --json                  Output format JSON terstruktur

    help, --help, -h          Tampilkan panduan ini
"#
        );
    }

    pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
        if args.len() < 2 {
            Self::print_help();
            return Ok(());
        }

        let cmd = args[1].as_str();
        match cmd {
            "help" | "--help" | "-h" => {
                Self::print_help();
                Ok(())
            }
            "version" | "-v" | "--version" => commands::handle_version(&args[2..]).await,
            "update" => commands::handle_update(&args[2..]).await,
            "agy" => commands::handle_agy(&args[2..]).await,
            "archive" => commands::handle_archive(&args[2..]),
            "kb" => commands::handle_kb(&args[2..]),
            "asset" | "assets" => commands::handle_asset(&args[2..]),
            "workspace" | "ws" => commands::handle_workspace(&args[2..]),
            "clone" => commands::handle_workspace_clone(&args[2..]),
            "sync" => commands::handle_workspace_sync(&args[2..]),
            "link" => commands::handle_workspace_link(&args[2..]),
            "gh-device" => commands::handle_gh_device(&args[2..]),
            "gh-poll" => commands::handle_gh_device(&["poll".to_string()]),
            "gh-login" => commands::handle_gh_login(&args[2..]),
            "audit" => commands::handle_audit(&args[2..]).await,
            "whatsapp" | "wa" => commands::handle_whatsapp(&args[2..]),
            "status" => commands::handle_whatsapp(&args[1..]),
            "user" | "profile" => commands::handle_user(&args[2..]),
            "group" | "groups" => commands::handle_group(&args[2..]),
            "policy" => commands::handle_policy(&args[2..]),
            "progress" => commands::handle_progress(&args[2..]),
            "activity" | "act" => commands::handle_activity(&args[2..]).await,
            "schedule" | "cron" => commands::handle_schedule(&args[2..]).await,
            "persona" => commands::handle_persona(&args[2..]).await,
            "model" => commands::handle_model(&args[2..]).await,
            "skill" | "skills" => commands::handle_skill(&args[2..]),
            "metacog" | "metacognition" => commands::handle_metacognition(&args[2..]).await,
            "experience" | "experiences" | "exp" => commands::handle_experience(&args[2..]).await,

            _ => {
                eprintln!("Subcommand tidak dikenal: `{}`. Ketik `aina help`.", cmd);
                std::process::exit(1);
            }
        }
    }
}

# 🌸 Aina (あいな) - Self-Hosted Agentic AI Co-Worker

[![Rust](https://img.shields.io/badge/Language-Rust_2024-orange.svg)](https://www.rust-lang.org/)
[![Engine](https://img.shields.io/badge/Agent_Engine-Google_Antigravity_CLI_(agy)-blue.svg)](https://antigravity.google)
[![Gateway](https://img.shields.io/badge/WhatsApp-Whatsmeow_HTTP-25D366.svg)](https://github.com/tulir/whatsmeow)
[![Architecture](https://img.shields.io/badge/Architecture-Hexagonal_/_Clean_Architecture-9cf.svg)]()
[![License](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

**Aina** adalah persona asisten AI *self-hosted* yang terintegrasi secara langsung ke WhatsApp (melalui gateway Whatsmeow) dan ditenagai oleh mesin agentik **Google Antigravity CLI (`agy`)**.

Aina dirancang bukan sebagai bot CS yang kaku, melainkan sebagai **rekan kerja teknis (software engineer / staf data)** di grup WhatsApp maupun percakapan pribadi:
- ⚡ **Cekatan & Solutif**: Memberikan solusi konkret, siap pakai, dan mampu mengeksekusi kode secara nyata di terminal.
- 💬 **Basa-Basi Seperlunya**: *Low-noise*, to-the-point, santun, dan bersahabat.
- 🔄 **Multi-Account Quota Pool (Round-Robin & Auto-Failover)**: Bebas khawatir kuota harian habis. Hubungkan banyak akun Google (misal 5–11 akun), Aina otomatis memutar akun bergantian (*Round-Robin*) atau *failover* saat akun terkena *rate limit* (429/quota).
- 🧭 **Proactive Clarification & Tabayyun**: Bertanya dan meminta klarifikasi terarah jika instruksi multitafsir, serta menahan diri (*Tawaqquf*) bila ditanya data sensitif oleh pihak luar sebelum meminta izin User Companion.
- 🛡️ **Gatekeeper Cerdas**: Tidak *spamming* di grup kantor (hanya menjawab jika di-tag/disebut, dan mencatat percakapan pasif sebagai konteks).
- 👥 **Dynamic Profiling Memory**: Mengenali peran dan wewenang rekan kerja (`admin`, `staff`, `guest`) dengan memori SQLite permanen (`aina user`), mencegah *context loss* meski berbulan-bulan tidak berinteraksi.
- 🛡️ **File & Data Custodianship (Discretionary Access Control)**: Berkas, dokumen kerja (PDF, Word, Spreadsheet), maupun dataset analitis yang dititipkan oleh pengguna (Companion/Staf) terkunci otomatis di bawah kepemilikan penitip (*Data Custodian*). Pengguna lain tidak dapat mengakses atau meminta ringkasan isi berkas tanpa izin eksplisit dari pemilik berkas awal.
- 🔍 **Instant Temporal Search (<5ms)**: Pencarian riwayat percakapan SQLite FTS5 BM25 + filter waktu presisi (`--since 7d`, `--from YYYY-MM-DD --to YYYY-MM-DD`) untuk mencegah halusinasi waktu (*anachronism*).
- 📱 **Dual-WhatsApp Pipeline (Multi-Session)**: Mendukung nomor bot khusus (`PrimaryBot`) sekaligus akun pribadi pengguna (`UserCompanion` / *Shadow Sensor*). Aina dapat mencerna konteks puluhan grup kantor tanpa perlu meminta admin memasukkan nomor bot baru.
- 🧠 **Dynamic Model Switching**: Bawaan cepat & cerdas dengan **Google Gemini** (5–15 detik), dengan opsi eskalasi ke **Claude Opus** khusus tugas kompleks melalui CLI native `aina model`.
- 📁 **Workspace-Agnostic & Structured Knowledge Base**: Basis pengetahuan tumbuh secara organik per proyek/instansi tanpa tercampur baur.

---

## 📑 Daftar Isi (Table of Contents)
- [📱 Dual-WhatsApp Pipeline: Bot Resmi & Companion Sensor](#-dual-whatsapp-pipeline-bot-resmi--companion-sensor)
  - [📲 Panduan Praktis Menghubungkan Sensor WhatsApp](#-panduan-praktis-menghubungkan-sensor-whatsapp-getting-started)
- [🏗️ Alur Konteks ke Knowledge Base (Pipeline Architecture)](#️-alur-konteks-ke-knowledge-base-pipeline-architecture)
- [🚀 Panduan Memulai Cepat (Getting Started)](#-panduan-memulai-cepat-getting-started-in-5-minutes)
  - [📋 Prasyarat Sistem & Kesiapan Operasional](#-prasyarat-sistem--kesiapan-operasional-system--infrastructure-requirements)
  - [Langkah 1: Pilih Sumber Knowledge Base](#langkah-1-pilih-sumber-knowledge-base-anda)
  - [Langkah 2: Deploy & Jalankan Aina (Coolify / Docker / Lokal)](#langkah-2-deploy--jalankan-aina)
- [⚡ Setup Autentikasi Cepat: Web OAuth PKCE & Multi-Akun (`/setup`)](#-setup-autentikasi-cepat-web-oauth-pkce--multi-akun-setup)
- [🔄 Multi-Account Pool & Rotasi Kuota Otomatis (Round-Robin)](#-multi-account-pool--rotasi-kuota-otomatis-round-robin)
- [🧪 Web Simulator (Real End-to-End Testing)](#-web-simulator-real-end-to-end-testing)
- [👥 Profiling Memory & Manajemen Rekan Kerja (`aina user`)](#-profiling-memory--manajemen-rekan-kerja-aina-user)
- [🤖 Manajemen Model AI (Gemini-First Priority & Native CLI)](#-manajemen-model-ai-gemini-first-priority--native-cli)
- [📁 Agnostic Workspaces & Structured Knowledge Base](#-agnostic-workspaces--structured-knowledge-base)
- [🧩 Arsitektur Skill Discovery & Tata Kelola Rahasia Terpusat (Two-Tier Skills & Infisical Vault)](#-arsitektur-skill-discovery--tata-kelola-rahasia-terpusat)
- [🚨 Event Ingress & Observability Multi-Repo (API `/api/v1/events`)](#-event-ingress--observability-multi-repo)
- [⚡ Unified Native Rust CLI (`aina`)](#-unified-native-rust-cli-aina)
- [🧹 Linter Kerapian & Closed-Loop Auto-Healing (`kb_linter.py`)](#-linter-kerapian--closed-loop-auto-healing-kb_linterpy)
- [🛡️ Audit Trail CLI Antigravity (`audit_agent.py`)](#️-audit-trail-cli-antigravity-audit_agentpy)
- [📦 Engine Arsip & Ekspor Chat WhatsApp (Temporal Search & Import)](#-engine-arsip--ekspor-chat-whatsapp-temporal-search--import)
- [🔒 Keamanan & Privasi Data (Security & Privacy)](#-keamanan--privasi-data-security--privacy)
- [⚙️ Ringkasan Environment Variables](#️-ringkasan-environment-variables)
- [🏛️ Arsitektur Kode (Clean Architecture)](#️-arsitektur-kode-clean-architecture)
- [❓ Tanya Jawab & Troubleshooting (FAQ)](#-tanya-jawab--troubleshooting-faq)
- [📜 Lisensi & Panduan Kontribusi](#-lisensi--panduan-kontribusi)

---

## 📱 Dual-WhatsApp Pipeline: Bot Resmi & Companion Sensor

Salah satu tantangan terbesar asisten AI WhatsApp di dunia nyata adalah **birokrasi grup kerja**: meminta admin memasukkan nomor bot baru ke grup kantor, klien, atau kepanitiaan sering kali lambat, sulit, atau dilarang oleh regulasi privasi.

Aina memecahkan masalah ini secara revolusioner melalui **Dual-WhatsApp Architecture**:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                                DUAL-WHATSAPP PIPELINE                                  │
├──────────────────────────────────────────┬─────────────────────────────────────────────┤
│  SESI 1: BOT RESMI (Dedicated Bot)       │  SESI 2: COMPANION SENSOR (Akun Pribadi)    │
│  Nomor: WHATSMEOW_BOT_JID                │  Nomor: WHATSMEOW_COMPANION_JID             │
├──────────────────────────────────────────┼─────────────────────────────────────────────┤
│  • Melayani DM dari siapa saja           │  • Zero Privacy Leakage:                    │
│  • Melayani grup yang mengundang bot     │    DM personal dari kontak diabaikan 100%   │
│  • Respon ramah dan profesional          │  • Shadow Sensor (Perekam Pasif):           │
│  • Cocok untuk kontak publik & kantor    │    Mencatat obrolan grup kantor ke SQLite   │
│                                          │  • Explicit Invocation:                     │
│                                          │    Owner panggil `!aina` di grup -> Balas   │
│                                          │  • Chat to Self ("Message Yourself"):       │
│                                          │    Ketik catatan ke nomor sendiri -> Balas  │
└──────────────────────────────────────────┴─────────────────────────────────────────────┘
```

Periksa status kedua sesi kapan saja via terminal:
```bash
aina status
# atau
aina whatsapp status --json
```

### 📲 Panduan Praktis Menghubungkan Sensor WhatsApp (Getting Started)

Aina memisahkan **Gateway WhatsApp (Whatsmeow)** dan **Otak Agentik (Aina)**. Whatsmeow menangani koneksi soket WhatsApp web, sedangkan Aina menangani pemikiran, privasi, dan kristalisasi pengetahuan.

#### 1. Setup Sesi 1: Bot Utama Resmi (`PrimaryBot`)
1. **Buat Sesi di Whatsmeow Gateway**:
   Buka Whatsmeow instance Anda, buat sesi baru (misal ID sesi: `default`).
2. **Scan QR Code Bot**:
   Di HP nomor khusus bot: buka **WhatsApp** -> **Perangkat Tertaut (Linked Devices)** -> **Tautkan Perangkat** -> scan QR Code yang muncul di Whatsmeow.
3. **Konfigurasi Environment Variable**:
   Salin JID bot yang muncul (format: `628xxxxxxxxxx@s.whatsapp.net`) ke konfigurasi `.env` / Coolify:
   ```ini
   WHATSMEOW_BASE_URL=https://wa.domainkamu.com
   WHATSMEOW_API_KEY=secret_key_kamu
   WHATSMEOW_BOT_JID=6281234567890@s.whatsapp.net
   WHATSMEOW_BOT_NAME=Aina
   WHATSMEOW_BOT_SESSION_ID=default
   ```

#### 2. Setup Sesi 2: User Companion (Nomor Pribadi / Shadow Sensor) [Opsional]
1. **Buat Sesi Companion di Whatsmeow**:
   Buat sesi kedua dengan ID unik (contoh: `companion`).
2. **Scan QR Code dari WhatsApp Pribadi Anda**:
   Di WhatsApp HP pribadi Anda (yang sudah bergabung di puluhan grup kantor): buka **Perangkat Tertaut (Linked Devices)** -> **Tautkan Perangkat** -> scan QR code sesi `companion`.
3. **Tambahkan Konfigurasi Companion di Aina**:
   ```ini
   WHATSMEOW_COMPANION_JID=628111222333@s.whatsapp.net
   WHATSMEOW_COMPANION_NAME=Owner (Personal)
   WHATSMEOW_COMPANION_SESSION_ID=companion
   ```

#### 3. Arahkan Webhook Whatsmeow ke Aina
Pada konfigurasi Whatsmeow Gateway Anda (baik sesi bot maupun companion), arahkan webhook URL ke:
```text
https://aina.domainkamu.com/webhook (atau http://IP_SERVER:8090/webhook)
```
Aina otomatis membedakan pesan dari bot resmi vs akun pribadi Anda.

#### 4. Uji dan Verifikasi Seketika
1. Jalankan di server: `aina status` untuk memastikan kedua sesi berstatus **Aktif & Terhubung**.
2. Buka dashboard web `https://aina.domainkamu.com`, masuk ke **Simulator Percakapan**, dan pilih mode **👥 Sesi Companion** untuk menguji alur privasi secara langsung tanpa HP!

---

## 🏗️ Alur Konteks ke Knowledge Base (Pipeline Architecture)

Aina memproses percakapan WhatsApp menjadi basis pengetahuan terstruktur yang rapi, terisolasi, dan mudah dicari (*high retrievability*):

```text
[WhatsApp DM / Grup / Web Simulator / Companion Sensor]
                 │
                 ▼
     [1. Gatekeeper & Epistemic Filter] ──(Bukan Tag / Ambient)──> [Simpan Pasif di SQLite FTS5]
                 │ (Di-mention / Pesan Pribadi / Command !aina)
                 ▼
    [2. Dynamic Workspace Router]
                 ├── /workspace <nama> (Eksplisit)
                 ├── Deteksi Topik / Nama Grup (Inferensi)
                 └── Percakapan Harian ──> [workspaces/default/]
                 │
                 ▼
  [3. Antigravity Agent Execution (Tri-Track Extractor)]
      ├── Jalur 1: Balasan Teks WhatsApp (Anti-Tabel Markdown, Ramah HP)
      ├── Jalur 2: Kristalisasi Pengetahuan (knowledge/facts.md & procedures.md)
      └── Jalur 3: Penyimpanan Berkas & Skrip (data/*.xlsx, *.csv & scripts/*.py)
                  │
                  ▼
  [4. In-Process Knowledge Grooming Engine (aina kb groom / Background Scheduler)]
       └── Pembaruan Indeks Otomatis (knowledge/index.md) -> Progressive Retrieval
```

---

### 🚀 Panduan Memulai Cepat (Getting Started in 5 Minutes)

Repositori ini sepenuhnya **Agnostic & Clone-Ready**. Aina memisahkan secara bersih antara **Aplikasi Engine (`aina`)** dan **Penyimpanan Knowledge Base (`workspaces`)**.

```text
┌──────────────────────────────────────────────────┐        ┌──────────────────────────────────────────────────┐
│      1. AINA ENGINE (Stateless Git Repo)         │        │    2. KNOWLEDGE BASE VAULT (Stateful Storage)    │
│  /root/projects/aina (Kode Rust, Webhook, CLI)   │ ────►  │  /var/lib/aina/workspaces/ atau Repo Git Tim     │
│  Bebas `git pull` kapan saja tanpa merusak data! │        │  knowledge/ (Fakta, SOP) & data/ (SQLite FTS5)   │
└──────────────────────────────────────────────────┘        └──────────────────────────────────────────────────┘
```

---

### 📋 Prasyarat Sistem & Kesiapan Operasional (System & Infrastructure Requirements)

Sebelum mendeploy Aina untuk tim atau organisasi Anda, pastikan Anda memahami dan menyiapkan infrastruktur fisik, sistem operasi, serta akun pendukung berikut agar bot dapat beroperasi secara otonom 24/7 tanpa gangguan:

| Komponen | Rekomendasi & Spesifikasi | Rincian & Alasan Teknis |
| :--- | :--- | :--- |
| **1. Komputer Host (24/7 Uptime)** | PC Kantor Standby / Mini PC / Cloud VPS | Membutuhkan mesin yang menyala terus-menerus. Mini PC hemat daya (arsitektur modern berdaya rendah) atau VPS cloud sangat disarankan agar Aina selalu siaga menerima pesan kapan saja tanpa membebani laptop harian Anda. |
| **2. Sistem Operasi Host** | **Linux Native** *(Ubuntu / Debian LTS Sangat Disarankan)* | **Linux** adalah standar emas untuk kestabilan daemon latar belakang (*systemd*), isolasi kontainer Docker, manajemen memori efisien, dan eksekusi skrip CLI. *(Windows dapat digunakan melalui WSL2 atau Docker Desktop, namun memerlukan konfigurasi tambahan agar tidak terinterupsi fitur Sleep/Hibernate otomatis atau Windows Update)*. |
| **3. Nomor WhatsApp Khusus** | 1 Kartu Perdana Baru (Dedicated SIM Card) | Disarankan mendedikasikan 1 nomor WhatsApp baru khusus untuk identitas Aina. Hal ini memastikan profesionalitas kontak tim/kantor, memisahkan percakapan pribadi, dan melindungi nomor pribadi Anda dari risiko pembatasan/rate limit pesan WhatsApp. |
| **4. Akun Google & Cloud Storage** | Akun Google dengan Google AI & Kuota Drive Besar | Digunakan untuk integrasi ekosistem Google Workspace Aina (membuat, membaca, memfilter, dan mengedit Google Docs & Google Sheets via OAuth), serta kapasitas cloud storage multi-terabyte untuk pencadangan media, arsip, dan dokumen tim secara aman. |
| **5. AI Agent Engine: Antigravity CLI** | Google Antigravity CLI (`agy`) | Mesin eksekutor agen otonom utama yang memberikan Aina kemampuan penalaran mendalam (*reasoning*), eksekusi terminal, modifikasi berkas, pemanggilan skills/tools, serta kapabilitas *pair-programming* dan bantuan coding mandiri. |
| **6. Jaringan & Webhook Endpoint** | Koneksi Internet Stabil + Reverse Proxy / Tunnel | Memerlukan koneksi internet aktif 24 jam dengan endpoint publik (bisa menggunakan domain sendiri via VPS reverse proxy, Coolify, atau tunnel gratis seperti Cloudflare Tunnel) agar gateway Whatsmeow dapat meneruskan pesan masuk ke Aina secara instan (*real-time*). |

#### Kebutuhan Teknis Perangkat Lunak (Software Stack):
- **Runtime Server / Kontainer**: Docker & Docker Compose (v2+), atau [Coolify](https://coolify.io) untuk manajemen kontainer produksi *zero-downtime*.
- **WhatsApp Gateway**: Instance aktif gateway [Whatsmeow](https://github.com/tulir/whatsmeow) HTTP REST API untuk mengelola koneksi soket WhatsApp.
- **Rust Toolchain (Khusus Kompilasi dari Source / Local Dev)**: Rust versi `1.85+` (Edition 2024).

---

### Langkah 1: Pilih Sumber Knowledge Base Anda

Sebelum menjalankan Aina, tentukan bagaimana basis pengetahuan Anda akan disimpan:

#### Skenario A: Memulai dari Nol (Fresh Workspace)
Aina secara otomatis menyiapkan starter template default (`GEMINI.md`, `facts.md`, `procedures.md`) di dalam folder workspace yang ditunjuk. Anda tidak perlu setup manual.

#### Skenario B: Menghubungkan (Plug) Repositori GitHub Knowledge Base Terpisah (Rekomendasi Anti-Clutter)
Jika tim/organisasi Anda sudah memiliki repositori GitHub berisi dokumentasi/SOP maupun skill domain di dalamnya (contoh: `https://github.com/organisasi-anda/knowledge-base.git`), Anda dapat menempelkannya (*plug*) tanpa mencampurinya dengan file kerja sementara di scratch workspace (`workspaces/default`):
```bash
# 1. Clone & pasang langsung sebagai Knowledge Base aktif (otomatis menghubungkan skill di repo tsb):
aina kb plug https://github.com/organisasi-anda/knowledge-base.git
#    atau bila repo sudah ada di disk container (misal workspaces/team-kb):
aina kb plug workspaces/team-kb

# 2. Verifikasi status lokasi KB aktif & skill repo yang terhubung:
aina kb status

# 3. Sinkronkan pembaruan (pull, groom index.md, commit & push ke remote repo KB):
aina kb sync -m "docs(kb): perbarui ringkasan dokumen"
```
Anda juga dapat memasangnya secara deklaratif lewat environment variable container: `KNOWLEDGE_BASE_REPO=<git-url>` atau `AINA_KB_DIR=<path-lokal>`.

#### Skenario C: Workspace Lokal Di-publish ke GitHub Baru via GitHub CLI (`gh`)
Jika Anda sudah memiliki workspace lokal dan ingin langsung membuat repositori GitHub pribadi/organisasi dengan 1 perintah:
```bash
# Cek autentikasi GitHub CLI
aina workspace gh-status

# Buat repo GitHub baru dari workspace aktif dan otomatis push
aina workspace gh-create knowledge-base-tim
```

---

> [!TIP]
> ### 💡 Pemula / Ingin Versi Paling Minimal Dulu? (Setup ~3 Menit)
> Aina dirancang dengan prinsip **Modular Graceful Degradation**. Anda **TIDAK DIWAJIBKAN** memasang Infisical, GitHub CLI (`gh`), atau sesi Companion untuk mulai menggunakan Aina.
> 
> * **Setup Paling Minimal (Hanya 4 Variabel Inti di Coolify / Docker)**:
>   1. `WHATSMEOW_BASE_URL` & `WHATSMEOW_API_KEY` (Koneksi ke gateway WhatsApp Whatsmeow)
>   2. `WHATSMEOW_BOT_JID` (Nomor WhatsApp bot Anda, misal: `62812xxxxxxxx@s.whatsapp.net`)
>   3. `AINA_OAUTH_TOKEN` (Token Google Antigravity PKCE gratis dari `/setup` atau laptop)
> * **Seluruh Fitur Lanjutan 100% Opsional**:
>   - **Tanpa Infisical?** $\rightarrow$ Aina tetap berjalan lancar dengan skill bawaan (`tabayyun`, `ahludz-dzikri`, `whatsmeow`).
>   - **Tanpa GitHub CLI (`gh`)?** $\rightarrow$ Aina tetap bisa merespons chat, mengeksekusi kode Python/Bash, dan menganalisis data.
>   - **Tanpa WhatsApp sama sekali?** $\rightarrow$ Jalankan Aina secara lokal (`cargo run`) dan langsung coba berbicara lewat antarmuka grafis **Web Simulator** di browser Anda (`http://localhost:8090/simulator`)!

### Langkah 2: Deploy & Jalankan Aina


#### Opsi 1: Deploy di Coolify (Paling Direkomendasikan untuk Produksi)

1. **Buat Resource Baru di Coolify**:
   - Pilih **Projects** -> Environment -> Klik **+ New Resource** -> **Application**.
   - Pilih **GitHub App** -> Pilih repositori **`aina`** Anda -> Branch `main`.
   - Build Pack: Pilih **Dockerfile**.
2. **Atur Environment Variables** (Tab *Environment Variables* di Coolify):
   ```ini
   PORT=8090
   SERVER_PORT=8090
   
   # Sesi 1: Bot Utama Resmi (Dedicated Bot)
   WHATSMEOW_BASE_URL=https://wa.domainkamu.com
   WHATSMEOW_API_KEY=secret_key_kamu
   WHATSMEOW_BOT_JID=62812xxxxxxxx@s.whatsapp.net
   WHATSMEOW_BOT_NAME=Aina
   WHATSMEOW_BOT_SESSION_ID=default

   # Sesi 2: User Companion (Nomor WhatsApp Pribadi / Shadow Sensor) [Opsional]
   # WHATSMEOW_COMPANION_JID=628111222333@s.whatsapp.net
   # WHATSMEOW_COMPANION_NAME=Owner (Personal)
   # WHATSMEOW_COMPANION_SESSION_ID=companion

   AGENT_MODEL=cli-default
   AGENT_WORKSPACE=/app/workspaces/default
   DATABASE_PATH=/app/data/aina.db
   ```
3. **Atur Persistent Storage (Volumes)**:
   Di tab **Storages**, tambahkan persistent storage:
   | Volume Name | Destination Path | Keterangan |
   | :--- | :--- | :--- |
   | `aina_data` | `/app/data` | Database SQLite (`aina.db`) & riwayat pesan |
   | `aina_gemini` | `/root/.gemini` | Kredensial OAuth Antigravity & cache CLI |
   | `aina_workspaces`| `/app/workspaces` | Wadah knowledge base & arsip obrolan |
   *(Atau arahkan Destination Path `/app/workspaces/default` langsung ke host bind-mount dari repo knowledge base tim).*
4. **Klik Deploy**: Coolify akan mengompilasi dan menjalankan Aina secara otomatis.

---

#### Opsi 2: Menggunakan Docker Compose (VPS / Server Mandiri)

1. **Klon Repositori Engine**:
   ```bash
   git clone https://github.com/organisasi-anda/aina.git
   cd aina
   ```
2. **Salin Template Konfigurasi**:
   ```bash
   cp .env.example .env
   # Sesuaikan URL whatsmeow, BOT_JID, dan AGENT_WORKSPACE Anda
   ```
3. **Jalankan Aplikasi**:
   ```bash
   docker compose up -d
   docker compose logs -f aina
   ```

---

#### Opsi 3: Menjalankan di Komputer Lokal (Local Development)

```bash
# 1. Pastikan Rust dan Antigravity CLI (agy) terpasang
curl -fsSL https://antigravity.google/cli/install.sh | bash

# 2. Cek status workspace aktif
aina workspace info

# 3. Jalankan server lokal
cargo run
```
Akses dashboard lokal di browser: `http://localhost:8090`.

---

## ⚡ Setup Autentikasi Cepat: Web OAuth PKCE & Multi-Akun (`/setup`)

Aina menggunakan kredensial resmi **Google OAuth 2.0 PKCE** untuk mengakses mesin Antigravity CLI (`agy`). Anda **tidak perlu memiliki kartu kredit** atau membeli API key berbayar.

Aina menyediakan 3 metode setup yang sangat fleksibel:

### 🌟 Metode 1: Login Cepat via Browser (Sangat Direkomendasikan - Tanpa Laptop/Terminal)
Ini adalah cara tercepat, bisa dilakukan langsung dari ponsel Android/iPhone atau browser komputer Anda:
1. Buka dashboard web Aina: `https://aina.domainkamu.com` (atau `http://IP_SERVER:8090`).
2. Masukkan **Admin Key / WHATSMEOW_API_KEY** Anda di kolom atas.
3. Klik tombol **`⚡ Tambah Akun Google via OAuth Cepat`**.
4. Klik tombol **`🔗 Buka Halaman Login Google ↗`** yang muncul.
5. Di tab Google baru, pilih akun Google Anda lalu klik **Izinkan (Allow)**.
6. Di halaman konfirmasi Google, klik tombol **"Copy to Clipboard"**.
7. Kembali ke tab dashboard Aina, klik tombol hijau **`📋 Tempel dari Clipboard & Simpan (1-Klik Cepat)`**.
8. **Selesai!** Token akun Anda langsung diverifikasi via native PKCE dalam hitungan milidetik (~0.2 detik) dan masuk ke Pool Akun Aina.

---

### 📱 Metode 2: Batch Login Banyak Akun via Terminal (`login_account.py`)
Jika Anda memiliki 5–11 akun Google dan ingin menghubungkan semuanya sekaligus secara berurutan langsung dari terminal (termasuk di HP via Termux):
```bash
# Jalankan script interaktif di server atau terminal Termux:
python3 /root/projects/aina/scripts/login_account.py
```
- Script akan mencetak tautan login Google untuk Akun #1.
- Buka link di browser, login akun Google, klik *Copy to Clipboard*, lalu tempel kodenya di terminal.
- Token langsung tersimpan di `data/saved_tokens/<email>.json` dan otomatis didaftarkan ke server Aina.
- Ketik `y` untuk lanjut ke Akun #2, #3, sampai semua akun selesai terhubung!

---

### 💾 Metode 3: Tempel Manual File JSON Token (Cadangan/Tradisional)
Jika Anda sudah memiliki laptop dengan Antigravity CLI terpasang dan sudah login:
1. Jalankan di laptop Anda:
   ```bash
   cat ~/.gemini/antigravity-cli/antigravity-oauth-token
   ```
2. Buka dashboard web Aina ➔ Klik **`+ Tambah Akun Cadangan`** ➔ Buka bagian **"▸ Atau tempel manual file JSON token"**.
3. Tempel seluruh isi JSON token tersebut lalu klik **"Simpan & Verifikasi"**.

---

### 👤 Daftarkan Profil User Companion (Pemilik Utama)
Setelah akun terhubung, daftarkan nomor WhatsApp pribadi Anda sebagai Administrator utama di terminal server:
```bash
aina user set <NOMOR_WHATSAPP_ANDA@s.whatsapp.net> --name "Nama Anda" --role "Owner & Lead" --authority admin --notes "Penanggung jawab sistem utama"
```
Aina akan langsung mengenali Anda sebagai Companion terpercaya dengan wewenang penuh tanpa konfirmasi berulang!

---

## 🔄 Multi-Account Pool & Rotasi Kuota Otomatis (Round-Robin)

Salah satu keunggulan terbesar Aina adalah kemampuan mengelola **Pool Akun Antigravity Multi-Akun** secara cerdas:

```text
┌──────────────────────────────────────────────────────────────────────────┐
│                   AINA MULTI-ACCOUNT POOL MANAGER                        │
├─────────────────┬─────────────────┬─────────────────┬────────────────────┤
│ #1 Akun Utama   │ #2 Akun Tim     │ #3 Akun Cadangan│ ... Akun #11       │
│ (ihza1@...) 🟢  │ (ihza2@...) 🟢  │ (ihza3@...) 🟢  │ (ihza11@...) 🟢    │
└────────┬────────┴────────┬────────┴────────┬────────┴─────────┬──────────┘
         │                 │                 │                  │
         ▼                 ▼                 ▼                  ▼
   [Request 1]       [Request 2]       [Request 3]        [Request N]
         └───► Diputar Merata (Round-Robin) atau Otomatis Pindah jika 429 ◄───┘
```

### 💡 Mengapa Fitur Ini Krusial?
Akun gratis Google Gemini memiliki batasan kuota harian (*Daily Quota & Rate Limit*). Dengan menghubungkan beberapa akun (misalnya 5 s.d. 11 akun Google):
- **Kapasitas Kuota Berlipat Ganda**: 11 akun = 11x lipat kuota harian untuk tim/grup kantor Anda.
- **Auto Failover Tanpa Putus**: Jika Akun #1 mencapai limit kuota (`429 Too Many Requests` atau `Resource Exhausted`), Aina secara otomatis mengistirahatkan akun tersebut (*auto-cooldown*) dan **seketika mengalihkan request ke Akun #2** tanpa memunculkan pesan error di WhatsApp.
- **Auto-Cooldown Recovery**: Akun yang terkena limit akan diistirahatkan sementara (misal 30 menit s.d. pergantian hari) dan otomatis diaktifkan kembali saat kuota pulih.

### ⚙️ Pilihan Strategi Rotasi Kuota:
Atur melalui environment variable `AINA_TOKEN_STRATEGY`:
1. **`round_robin` (Default - Direkomendasikan)**:
   Setiap request baru ke Aina akan diputar secara bergantian ke seluruh akun yang sehat (`Account-1` ➔ `Account-2` ➔ `Account-3` ➔ dst). Memastikan beban kuota terbagi sangat merata.
2. **`sticky` / `priority`**:
   Aina akan selalu menggunakan akun pertama (`Account-1`). Hanya jika akun pertama terkena limit kuota, Aina beralih ke `Account-2`, dan seterusnya.

### 📊 Memantau & Mengelola Akun:
- **Via Web Dashboard**: Buka kartu **Pool Akun Antigravity (Multi-Account)** di dashboard web untuk melihat daftar akun aktif, email, status cooldown, dan tombol hapus akun.
- **Via File Penyimpanan**: Seluruh token tersimpan aman di berkas persistent `data/token_pool.json` sehingga tetap utuh meskipun container di-restart atau server reboot.

---

## 🧪 Web Simulator (Real End-to-End Testing)

Di dashboard web (`https://aina.domainkamu.com`), tersedia kartu **Simulator Percakapan WhatsApp (Real Test)**:
- **Zero Mocks**: Pesan diuji melalui logika *Gatekeeper*, *Persona*, dan dieksekusi secara nyata oleh biner `agy`.
- **Pengujian Multi-Skenario**: Uji pesan pribadi (DM), obrolan grup dengan mention `@Aina`, maupun obrolan grup tanpa tag.
- **Pilihan Model AI Dinamis**: Pilih model per pengujian langsung dari dropdown simulator.
- **Salin Jawaban (📋)**: Terdapat tombol salin lengkap untuk memindahkan jawaban Aina dengan format rapi.

---

## 👥 Profiling Memory & Manajemen Rekan Kerja (`aina user`)

Untuk mencegah fenomena *context loss* (lupa profil rekan kerja atau izin yang pernah diberikan setelah berminggu-minggu), Aina dilengkapi sistem **Profiling Memory** lokal berbasis SQLite (`user_profiles`).

Aina membedakan 3 tingkatan otoritas (*Authority Matrix*):
* **`admin`**: Pemilik/User Companion utama dengan akses wewenang penuh.
* **`staff`**: Rekan kerja internal yang berhak meminta pembuatan script, analisis data, dan tugas kantor rutin.
* **`guest`**: Pihak eksternal / nomor baru yang belum diverifikasi (*Strict OpSec & Tabayyun*).

### 🛡️ Siklus Hidup Identitas 3-Tingkat (*Zero Trust Identity Lifecycle*)
Untuk mencegah penyamaran identitas atau pencatutan nama atasan satker:
1. **`UNCONFIRMED`** (Default): Seluruh kontak baru atau nomor tak dikenal yang mengklaim nama secara sepihak. Klaim nama terlindungi (*Protected Names* seperti Admin/Ihza/Karunia) dan klaim hirarki ("Saya Kepala BPS") otomatis ditahan di kolom `claimed_name`/`claimed_role` dengan catatan `SUSPICIOUS_IDENTITY_CLAIM`.
2. **`TENTATIVE`**: Anggota grup kerja tepercaya (*trusted groups*) yang belum diverifikasi personal.
3. **`VERIFIED`**: Profil resmi yang telah diverifikasi dan disahkan oleh Companion melalui perintah CLI `aina user verify`. Status hirarki `atasan` hanya aktif jika status identitas `VERIFIED`.

```bash
# 1. Daftarkan / Perbarui profil dan wewenang rekan kerja
aina user set 6281234567890@s.whatsapp.net \
  --name "Mas Admin" \
  --role "Owner & Lead Architect" \
  --authority admin \
  --notes "Penanggung jawab sistem utama, akses penuh"

# 2. Cek profil pengguna spesifik
aina user get 6281234567890@s.whatsapp.net
aina user get 6281234567890@s.whatsapp.net --json

# 3. Cari rekan kerja berdasarkan kata kunci
aina user search "Architect"

# 4. Tampilkan seluruh daftar rekan kerja terdaftar
aina user list
aina user list --json

# 5. Cek daftar klaim identitas yang belum diverifikasi (UNCONFIRMED / TENTATIVE)
aina user unconfirmed
aina user unconfirmed --json

# 6. Verifikasi dan sahkan profil rekan kerja (VERIFIED)
aina user verify 6281234567890@s.whatsapp.net \
  --name "Mas Hendra" \
  --role "Statistisi Ahli Pertama" \
  --authority staff \
  --notes "Diverifikasi langsung oleh Companion"

# 7. Tolak klaim identitas mencurigakan / palsu (REJECTED)
aina user reject-claim 6281234567890@s.whatsapp.net \
  --reason "Nomor tidak terdaftar di kepegawaian BPS"
```

> [!TIP]
> **Adab Tabayyun di Grup WhatsApp**: Bila orang berstatus `guest` meminta data sensitif atau instruksi sistem, Aina akan menahan diri (*Tawaqquf*) dan meminta izin kepada User Companion via japri (DM). Setelah diizinkan, Aina menyimpannya via `aina user set` sehingga Aina mengingat izin tersebut secara permanen tanpa bertanya ulang di masa depan!

---

## 🤖 Manajemen Model AI (Gemini-First Priority & Native CLI)

Aina mengutamakan efisiensi dan kecepatan respons dengan memprioritaskan keluarga model **Google Gemini** sebagai *default*:

| Model | Karakteristik | Estimasi Latensi | Penggunaan Terbaik |
| :--- | :--- | :--- | :--- |
| **`cli-default`** | **Default Bawaan** | **Sesuai Server** | Memanggil `agy` tanpa `--model` agar selalu mengikuti default server terbaru (anti-break saat pembaruan model). |
| **`gemini-4-hydrogen-medium`** | Cepat & Seimbang | 5 - 15 detik | Cepat, seimbang, hemat kuota, cocok untuk respons rutin. |
| **`gemini-4-hydrogen-high`** | Penalaran Tinggi | 15 - 35 detik | Arsitektur kompleks, refaktor besar, analisis data rumit. |
| **`gemini-4-hydrogen-xhigh`** | Penalaran Ekstra Tinggi | 25 - 60 detik | Masalah tersulit atau riset mendalam. |
| **`gemini-4-hydrogen-low`** | Respons Kilat | < 5 detik | Sapaan santai, konfirmasi cepat, obrolan kasual. |
| **`auto`** | **Auto-Select Dinamis** | **Bervariasi** | Otomatis memilih model Gemini `-medium` terbaru dari `agy models`. |

### Cara Mengganti Model AI:
1. **Via Native Rust CLI (Rekomendasi)**:
   ```bash
   aina model get                           # Tampilkan model aktif saat ini
   aina model list                          # Daftar model live dari `agy models`
   aina model set gemini-4-hydrogen-high    # Ganti model seketika di runtime
   aina model set auto                      # Pilih otomatis dari katalog live CLI
   ```
2. **Via Chat WhatsApp / Simulator**:
   - Cek model aktif: `/model status` atau `/model list`
   - Ganti model instan: `/model <nama_model>` (contoh: `/model gemini-4-hydrogen-high` atau `/model auto`)
3. **Via Web Dashboard**:
   - Klik tombol Ganti pada info *Model AI Aktif* di dashboard utama (`https://aina.domainkamu.com`).
4. **Via Skrip Python (Legacy Fallback)**:
   ```bash
   python3 scripts/model_control.py set gemini-4-hydrogen-high
   ```
5. **Via REST API (Automasi / CI)**:
   ```bash
   curl -X POST http://localhost:8090/api/model \
     -H "Content-Type: application/json" \
     -H "X-Admin-Key: AINA-XXXXXX" \
     -d '{"model": "gemini-4-hydrogen-high"}'
   ```

---

## 📁 Agnostic Workspaces & Structured Knowledge Base

Aina tidak membatasi pengguna pada satu struktur proyek yang kaku. Setiap proyek atau tim kerja dapat memiliki workspace dan basis pengetahuan mandiri yang tumbuh secara organik.

### Struktur Standar Setiap Workspace:
```text
workspaces/<nama_workspace>/
├── GEMINI.md                    # 🛡️ Aturan domain, batasan etika, format data
├── knowledge/                   # 🧠 Knowledge Base terstruktur
│   ├── index.md                 # Katalog ringkasan topik (diperbarui oleh grooming)
│   ├── facts.md                 # Kumpulan fakta, keputusan rapat, parameter kunci
│   ├── procedures.md            # SOP, alur kerja, panduan langkah-demi-langkah
│   └── kegiatan/                # 🗓️ Arsip proyek & kegiatan berkala (berbasis waktu)
│       └── [nama-kegiatan]/
│           └── [periode]/       # Contoh: 2026-09, 2026-Q3, 2026
│               └── README.md    # Metadata YAML frontmatter (status, deadlines)
├── data/                        # 💾 Penyimpanan data tabular/dokumen (.csv, .xlsx, .json)
└── scripts/                     # ⚙️ Skrip automasi & data pipeline
    ├── model_control.py         # Utilitas kontrol model
    └── workspace_manager.py     # Utilitas manajemen workspace, kegiatan, & grooming
```

---

## 🧩 Arsitektur Skill Discovery & Tata Kelola Rahasia Terpusat

Aina memadukan mesin agentik **Google Antigravity CLI (`agy`)** dengan standar modern **Skill Retrieval Augmentation (SRA)** dan **Two-Tier Skill Architecture** per September 2026. Arsitektur ini memisahkan secara tegas antara kapabilitas inti platform (*Core Built-in Skills*) dengan prosedur kustom yang diminta pengguna saat runtime (*User Custom Skills*).

```text
┌─────────────────────────────────────────────────────────────────────────────────┐
│                          DOCKER CONTAINER (Aina Runtime)                        │
│                                                                                 │
│  [Tier 1: Core Built-in Skills] (Read-Only di Container Image)                  │
│  /app/skills/                                                                   │
│  ├── ahludz-dzikri/            -> Verifikasi otoritatif & anti-halusinasi       │
│  ├── tabayyun/                 -> OpSec & verifikasi kredibilitas klaim         │
│  ├── whatsmeow/                -> Interaksi gateway pesan WhatsApp              │
│  ├── gdrive/                   -> Otomasi Google Drive & Google Sheets v4       │
│  ├── vision-document-extractor -> OCR tabel berpresisi tinggi via VLM           │
│  └── infisical/                -> Brankas kredensial & secret terpusat (Vault)  │
│                                                                                 │
│  [Tier 2: User Custom Skills] (Persisten di Volume aina_data)                   │
│  /app/data/custom-skills/                                                       │
│  ├── [custom-user-skill-1]/    -> Skill ad-hoc buatan Aina saat runtime         │
│  └── [custom-user-skill-2]/    -> Dilengkapi runbook SKILL.md & scripts/        │
│                                                                                 │
│  [AGY Discovery Bridge]                                                         │
│  workspaces/default/.agents/skills.json                                         │
│  └── Multi-entry scan: /app/skills & /app/data/custom-skills                    │
└─────────────────────────────────────────────────────────────────────────────────┘
                                         │
                                         ▼ (Backup Portabilitas Eksternal)
                        ┌─────────────────────────────────┐
                        │   Private GitHub Repository     │
                        │    USER_SKILLS_REPO (Plug&Play) │
                        └─────────────────────────────────┘
```

### 1. Hierarki & Ruang Penemuan Skill (Skill Discovery Spaces)
Antigravity CLI menemukan kemampuan Aina secara terstruktur melalui konfigurasi deklaratif `skills.json` di dalam `.agents/`:
* **Core Built-in Skills (`/app/skills/`)**: Kumpulan skill permanen yang terikat pada image Aina. Selalu tersedia seketika tanpa konfigurasi tambahan.
* **User Custom Skills (`/app/data/custom-skills/`)**: Kumpulan prosedur dan integrasi khusus yang dibuat oleh Aina atas instruksi langsung dari pengguna di WhatsApp (misal integrasi Tally.so, Notion, dsb.). Disimpan di dalam volume persisten `aina_data`, sehingga **tidak pernah terhapus saat kontainer di-rebuild atau di-redeploy di Coolify**.
* **Autonomous Skill Builder (`skills/skill-builder`)**: Aina dibekali meta-skill otonom bawaan untuk men-scaffold (`skill_scaffolder init`), memvalidasi kepatuhan OpSec & format YAML (`skill_scaffolder validate`), dan mem-backup skill kustom ke GitHub (`skill_scaffolder sync`). Aina dapat mengembangkan dan memperluas kapabilitasnya sendiri secara mandiri dan persisten.
* **Progressive Disclosure**: AGY CLI hanya membaca YAML frontmatter (`name` dan `description`) dari file `SKILL.md` ke dalam *system prompt* awal. Instruksi langkah-demi-langkah dan skrip pembantu hanya dimuat via `view_file` jika LLM secara sadar memutuskan mengaktifkannya, menghemat **80–85% token context**.

### 2. Built-in Skill: Tata Kelola Rahasia Terpusat (`skills/infisical`)
Untuk mencegah kebocoran kredensial (API key, database password, webhook token) ke riwayat obrolan atau commit Git, Aina dilengkapi dengan skill bawaan **Infisical Centralized Vault**:
* **Zero-Knowledge Decoupling**: Aina **TIDAK PERNAH** menghafal string token mentah di memori obrolan atau menulisnya ke `.env` lokal. Aina hanya mengingat *Key Reference* (misal `TALLY_API_KEY`).
* **Otomasi CLI Helper (`secret_tool.py`)**:
  ```bash
  # Menyimpan token baru yang diberikan pengguna di WhatsApp
  secret_tool set TALLY_API_KEY "tly-s9ydMSo2wTdxA1LxX3zQVOPZIAIo8cBp"

  # Memeriksa status koneksi vault
  secret_tool status

  # Mengambil nilai mentah secara aman
  secret_tool get TALLY_API_KEY --plain

  # Menjalankan skrip dengan injeksi secret Just-in-Time (JIT)
  secret_tool run -- python3 scripts/my_automation.py
  ```
* **Aturan Mutlak OpSec**: Saat mengonfirmasi ke pengguna di WhatsApp, Aina hanya menyebutkan nama kuncinya (misal: *"Token berhasil diamankan dengan kunci `TALLY_API_KEY`"*), tanpa pernah menampilkan kembali nilai rahasianya ke layar chat.

### 3. Portabilitas Lintas Lingkungan (Plug-and-Play via Dedicated Git)
Agar skill kustom yang dibuat pengguna dapat dipindahkan saat Aina berganti server (migrasi VPS, disaster recovery, atau beralih ke lingkungan lokal):
1. **Pemisahan Repositori**: Repositori inti `aina` tetap bersih dan terisolasi dari skrip eksperimental pengguna.
2. **Pencadangan Otomatis**: Aina dapat menawarkan untuk mencadangkan folder `/app/data/custom-skills` ke repositori privat terpisah pengguna (misal: `https://github.com/username/aina-custom-skills`) via `gh` CLI.
3. **Auto-Restore di Coolify / Docker Baru**:
   Cukup pasang variabel lingkungan `USER_SKILLS_REPO` di dashboard Coolify:
   ```ini
   USER_SKILLS_REPO=https://github.com/username/aina-custom-skills.git
   ```
   Entrypoint Aina (`docker-entrypoint.sh`) akan secara otomatis meng-clone dan me-mount seluruh skill kustom tersebut ke dalam ruang discovery saat kontainer pertama kali menyala!

---

## 🚨 Event Ingress & Observability Multi-Repo (API `/api/v1/events`)

Untuk mendukung peran Aina sebagai **rekan kerja teknis dan asisten observability** bagi puluhan repositori produksi (Sentry, Prometheus Alertmanager, Datadog, GitHub Actions, ArgoCD):

1. **Context-Agnostic Ingress API (`POST /api/v1/events` & `POST /api/events`)**:
   Menerima payload alert atau event sistem secara bebas, memformat konteks terstruktur, dan mengembalikan respon instan HTTP `202 Accepted` (<5ms) ke antrean investigasi otonom Aina.
2. **Model Autentikasi Fleksibel**:
   Mendukung env `AINA_EVENTS_API_KEY` (dengan fallback ke `ADMIN_KEY` / `WHATSMEOW_API_KEY`) via header `X-API-Key`, `Authorization: Bearer`, atau query parameter `?api_key=...`.
3. **Zero-Bloat Secret Management (JIT Vault Injection)**:
   Aina mengakses brankas rahasia terpusat (Infisical / Vault) tanpa menanam SDK berat di binary Rust core. Menggunakan pola sub-process CLI `secret_tool run -- ...` yang menyuntikkan kredensial repositori langsung ke proses investigasi tanpa pernah menulis secret ke file disk.
4. **Skill Bawaan Triase Insiden (`skills/event-triage`)**:
   Dilengkapi SOP Root Cause Analysis (RCA), klasifikasi tingkat keparahan (*Critical/Error/Warning/Info*), dan mitigasi otomatis.

```bash
# Contoh pengiriman event alert dari sistem monitoring atau CI/CD:
curl -X POST http://localhost:8080/api/v1/events \
  -H "Content-Type: application/json" \
  -H "X-API-Key: YOUR_EVENTS_API_KEY" \
  -d '{
    "source": "sentry",
    "event": "alert",
    "severity": "critical",
    "service": "billing-service",
    "repository": "my-org/billing-service",
    "title": "Payment gateway timeout spike > 15%",
    "details": "Connection pool exhausted on postgres-replica-02",
    "suggested_actions": ["check_active_connections", "verify_replica_health"]
  }'
```

> 📖 **Panduan Lengkap & Dokumentasi Arsitektur**: Baca [Dokumentasi Lengkap Event Ingress & Observability](docs/EVENTS_AND_OBSERVABILITY.md).

---

## ⚡ Unified Native Rust CLI (`aina`)

Selain berfungsi sebagai HTTP Webhook server daemon, biner utama `aina` juga menyediakan antarmuka CLI (*Command-Line Interface*) deterministik berkinerja tinggi (<3ms, 0 overhead runtime Python, 0 kuota token LLM). Seluruh mesin ini terintegrasi secara **in-process** di dalam satu biner mandiri (*single self-contained binary*):

```bash
# 1. Menjalankan daemon server Aina (Default)
aina
# atau: aina server / aina daemon

# 2. Status Pipeline WhatsApp & Telemetri Konkurensi Skalabilitas Tinggi
aina status
aina status --concurrency
aina status --concurrency --json
aina whatsapp status --json

# 3. Pencarian Arsip Chat Super Cepat & Filter Temporal (FTS5 BM25, <5ms)
aina archive search "laporan" --since 7d
aina archive search "anggaran" --from 2026-09-01 --to 2026-09-10 --limit 5
aina archive search "kurikulum" --json

# 4. Impor & Statistik Arsip Obrolan WhatsApp (.zip / .txt)
aina archive import /path/ke/chat.zip --slug "tim-proyek"
aina archive stats --workspace default

# 5. Profiling Memory & Manajemen Wewenang Rekan Kerja (SQLite user_profiles)
aina user set 6281234567890@s.whatsapp.net --name "Mas Doni" --role "Data Analyst" --authority staff
aina user get 6281234567890@s.whatsapp.net
aina user list
aina user search "Analyst"
aina user unconfirmed
aina user verify 6281234567890@s.whatsapp.net --name "Mas Doni" --role "Data Analyst" --authority staff
aina user reject-claim 6281234567890@s.whatsapp.net --reason "Nomor tidak terdaftar"

# 5b. Gerbang Otorisasi Agentic (`aina policy`) — satu-satunya jalur yang sah
#     untuk mengubah kepercayaan grup / wewenang rekan kerja.
#     Tanpa capability tur yang valid (dari percakapan WhatsApp terverifikasi),
#     semua aksi yang mengubah otorisasi akan DITOLAK.
aina policy status --json
aina policy trust-group --reason "Tim kerja BPS Mempawah" --json
aina policy trust-group 120363253842861469@g.us --json
aina policy grant-user 6281234567890@s.whatsapp.net --authority staff \
  --role "Rekan Kerja BPS Mempawah" --json
aina policy revoke-user 6281234567890@s.whatsapp.net --json
#     Otoritas `admin` TIDAK bisa diberikan lewat tool apa pun; hanya dari
#     ADMIN_JID. `aina group trust|untrust` adalah escape hatch operator
#     (wajib terminal interaktif), bukan jalur agen.

# 6. Kontrol & Pengalihan Model AI Runtime
aina model get
aina model list
aina model set gemini-4-hydrogen-high

# 7. Validasi Kerapian Basis Pengetahuan (Linter & Auto-Heal)
aina kb lint --workspace default
aina kb lint --workspace default --auto-heal

# 7b. Pencarian Cepat Dokumen Pengetahuan & AST Heading Hierarchy (<5ms)
aina kb search "agenda"
aina kb search "SOP pencacahan" --json

# 7c. Manajemen Hak Asuh Berkas & Dokumen Terbatas (Discretionary Access Control - DAC)
aina asset list
aina asset get laporan_keuangan_q3
aina asset grant laporan_keuangan_q3 628987654321@s.whatsapp.net --by 6281234567890@s.whatsapp.net
aina asset revoke laporan_keuangan_q3 628987654321@s.whatsapp.net --by 6281234567890@s.whatsapp.net

# 8. Kompilasi Ulang Katalog `knowledge/index.md` Deterministik
aina kb groom --workspace default

# 9. Ringkasan Jadwal & Tenggat Waktu (Deadlines)
aina kb schedule --workspace default

# 10. Audit Trail Jejak Eksekusi Antigravity CLI
aina audit --limit 10
aina audit --query "git" --errors-only

# 11. Informasi Status & Metadata Workspace
aina workspace info
aina workspace info --json

# 12. Inisialisasi Workspace Baru Secara Deterministik
aina workspace init /var/lib/aina/workspaces/keuangan --title "Divisi Keuangan & Anggaran"

# 13. Sinkronisasi Git Dua Arah Otomatis (Pull Rebase + Safe Push)
aina sync
# atau: aina workspace sync --workspace default --message "docs: update SOP cuti"

# 14. Hubungkan Workspace ke Git Remote (GitHub/GitLab)
aina link https://github.com/organisasi-anda/knowledge-base.git
# atau: aina workspace link https://github.com/organisasi-anda/knowledge-base.git --workspace default

# 15. Manajemen GitHub CLI (`gh`) & Autentikasi Non-Interaktif / OAuth Device Flow
aina workspace gh-status
aina gh-device                             # Request kode Device Flow (misal: ABCD-1234)
aina gh-poll                               # Cek status verifikasi browser secara otomatis
aina gh-login ghp_xxxxxxxxxxxxxxxxxxxx     # Atau login langsung via Personal Access Token
aina workspace gh-create knowledge-base-tim
aina workspace gh-create knowledge-base-public --public

# 16. Clone Knowledge Base Repositori Luar & Auto-Groom
aina clone https://github.com/organisasi-anda/knowledge-base.git /var/lib/aina/workspaces/kantor
```

> [!TIP]
> **In-Process Scheduler**: Background scheduler Aina (`ScheduledTickUseCase`) secara otomatis menjalankan pemindaian kerapian dan *auto-healing* basis pengetahuan secara internal di memori setiap 1 jam sekali tanpa perlu melakukan *forking child process*.

---

### Perintah Alternatif Skrip Python (Opsional / Scripting):
- **Lihat Seluruh Workspace**:
  ```bash
  python3 scripts/workspace_manager.py list
  ```
- **Buat Workspace Baru**:
  ```bash
  python3 scripts/workspace_manager.py create bps --title "Badan Pusat Statistik" --domain "Pengolahan data sensus & indikator makro"
  ```
- **Buat Kegiatan / Proyek Berkala**:
  ```bash
  python3 scripts/workspace_manager.py create-activity bps "Sakernas Agustus" "2026-08" \
    --kategori survey \
    --deadline "2026-08-10:Batas Pemutakhiran Rumah Tangga" \
    --deadline "2026-08-31:Batas Akhir Pencacahan CAPI"
  ```
- **Lacak Jadwal & Deadline (Deterministik)**:
  ```bash
  # Tampilkan seluruh jadwal
  python3 scripts/workspace_manager.py schedule
  
  # Filter deadline minggu ini atau bulan ini
  python3 scripts/workspace_manager.py schedule --week
  python3 scripts/workspace_manager.py schedule --month
  
  # Cek deadline yang terlewat (overdue)
  python3 scripts/workspace_manager.py schedule --overdue
  ```
- **Rapikan Knowledge Base (Grooming Routine)**:
  ```bash
  python3 scripts/workspace_manager.py groom bps
  ```
  *Skrip ini akan menyisir seluruh dokumen umum dan sub-kegiatan, mengekstrak metadata YAML frontmatter, menyusun matriks kegiatan aktif, dan mengompilasi agenda tenggat waktu terdekat ke dalam `knowledge/index.md` secara otomatis.*

---

## 🧹 Linter Kerapian & Closed-Loop Auto-Healing (`kb_linter.py`)

Aina dilengkapi detektor deterministik ultra-cepat (<50ms, **0 kuota token LLM**) untuk memvalidasi kriteria kerapian basis pengetahuan:
- ✅ Format penamaan folder kegiatan & periode (`kegiatan/<slug>/<periode>/`)
- ✅ Kelengkapan frontmatter YAML & validitas tanggal `deadlines`
- ✅ Deteksi keusangan indeks (`knowledge/index.md` stale check)
- ✅ Deteksi file nyasar/berkas sampah (`*.tmp`, `.DS_Store`, file biner di luar `data/`)

```bash
# Periksa kepatuhan kerapian seluruh workspace
python3 scripts/kb_linter.py

# Periksa workspace tertentu
python3 scripts/kb_linter.py default

# Jalankan dengan mode Closed-Loop Auto-Healing
# (Jika ada inkonsistensi, otomatis memicu grooming lalu verifikasi ulang hingga 100% rapi)
python3 scripts/kb_linter.py --auto-heal
```

> [!TIP]
> **Rekomendasi Cron Otomatis (Tiap 1 Jam)**:
> Anda dapat memasang cron job di server untuk menjalankan deteksi berkala tanpa membebani LLM:
> ```cron
> 0 * * * * python3 /app/scripts/kb_linter.py --auto-heal > /dev/null 2>&1
> ```

---

## 🛡️ Audit Trail CLI Antigravity (`audit_agent.py`)

Seluruh tindakan fisik Antigravity CLI (eksekusi perintah shell, pengeditan berkas, pencarian web) dicatat secara presisi di log native sistem (`transcript.jsonl` dan SQLite). Gunakan skrip `audit_agent.py` untuk mengaudit seluruh aktivitas Aina melalui terminal:

```bash
# 1. Tampilkan 20 aksi terakhir secara kronologis
python3 scripts/audit_agent.py --limit 20

# 2. Cari aksi berdasarkan kata kunci (perintah shell, path berkas, dsb.)
python3 scripts/audit_agent.py --query "git"
python3 scripts/audit_agent.py --query "workspace"

# 3. Filter berdasarkan jenis alat (run_command, replace_file_content, write_to_file)
python3 scripts/audit_agent.py --type run_command
python3 scripts/audit_agent.py --type replace_file_content

# 4. Filter rentang waktu (misal: 30 menit terakhir atau 24 jam terakhir)
python3 scripts/audit_agent.py --since 30m
python3 scripts/audit_agent.py --since 24h

# 5. Filter kegagalan / error saja
python3 scripts/audit_agent.py --errors-only

# 6. Ekspor hasil ke JSON untuk integrasi SIEM / dashboard pemantauan
python3 scripts/audit_agent.py --since 24h --json > audit_harian.json
```

---

## 📦 Engine Arsip & Ekspor Chat WhatsApp (Temporal Search & Import)

Karena batasan protokol resmi Meta yang hanya menyinkronkan pesan-pesan terkini ke perangkat pendamping (*linked device*), riwayat percakapan bertahun-tahun (1 s.d. 3+ tahun) dari grup kantor sering kali diekspor langsung dari ponsel berupa berkas `.zip` atau `.txt`.

Aina menyediakan engine impor berkinerja tinggi (*streaming regex* & SQLite FTS5) terintegrasi langsung di CLI biner untuk membedah ratusan ribu baris pesan dalam beberapa detik saja:

```bash
# 1. Impor berkas ekspor chat WhatsApp (.zip / .txt) ke workspace via Native CLI
aina archive import /path/ke/chat.zip --slug "grup-kantor"
# Atau lewati ekstraksi media:
aina archive import /path/ke/chat.txt --slug "tim-proyek" --no-media

# 2. Pencarian teks super cepat (<5ms) & Filter Temporal (Anti-Halusinasi Waktu)
# Cari pesan 7 hari terakhir:
aina archive search "reimbursement" --since 7d

# Cari pesan dalam kurun tanggal tertentu:
aina archive search "SOP pencacahan" --from 2026-09-01 --to 2026-09-10

# Output format JSON terstruktur untuk diproses agent:
aina archive search "anggaran" --json

# 3. Tampilkan statistik & anggota grup teraktif selama bertahun-tahun
aina archive stats --workspace default

# 4. Alternatif skrip Python (Legacy Fallback):
python3 scripts/chat_importer.py import /path/ke/chat.zip --workspace default --name "grup-kantor"
python3 scripts/chat_importer.py search "grup-kantor" --query "reimbursement"
python3 scripts/chat_importer.py links "grup-kantor" --domain "sheets"
```

---

## 🔒 Keamanan & Privasi Data (Security & Privacy)

Aina didesain dengan prinsip **Privacy-First & Zero Leakage** untuk lingkungan kerja dan organisasi:

1. **100% Self-Hosted & Local Storage**:
   - Seluruh basis data riwayat percakapan, ringkasan rapat, dan indeks pencarian tersimpan di database SQLite lokal di server Anda (`/app/data/aina.db`).
   - Tidak ada data percakapan yang dikirim ke server analitik atau telemetri pihak ketiga.
2. **Zero Privacy Leakage pada Companion Sensor**:
   - Pesan pribadi (DM) dari kontak keluarga, teman, atau pihak luar yang masuk ke nomor pribadi Anda (Sesi Companion) **diabaikan seketika** oleh `Gatekeeper` dan tidak pernah dimasukkan ke LLM maupun disimpan ke basis data.
   - Sesi Companion hanya membaca obrolan grup kerja sebagai sensor konteks pasif (*ambient recording*) atau merespons jika Anda secara eksplisit memanggilnya dengan awalan `!aina`.
3. **Kredensial & Token Terisolasi**:
   - Token OAuth Google Antigravity CLI disimpan pada volume penyimpanan persisten yang terisolasi (`/root/.gemini/`) dengan hak akses terbatas.
   - Web Setup Wizard dilindungi oleh kode acak sekali pakai (*one-time setup code*) dan otomatis terkunci permanen setelah token terverifikasi.
4. **Audit Trail Deterministik**:
   - Seluruh tindakan eksekusi terminal atau modifikasi berkas dicatat transparan di log sistem dan dapat diaudit sewaktu-waktu melalui perintah `aina audit`.
5. **Pengasuhan Berkas & Discretionary Access Control (Data & File Custodianship)**:
   - Pengguna (Companion, Staf, atau Atasan) dapat menitipkan berkas kerja (PDF laporan, spreadsheet, dokumen Word, draf kebijakan, skrip kode, maupun dataset analitis) dengan perlindungan kepemilikan data (*Data/File Custodian*).
   - Berkas dilindungi oleh gerbang **Zero-Disclosure**: jika ada pihak lain meminta isi berkas, ringkasan, atau unduhan tanpa izin, Aina menolak membeberkannya dan secara transparan mengarahkan peminta untuk meminta izin langsung kepada pemilik berkas.
   - Akses baru dibuka setelah pemilik berkas memberikan persetujuan eksplisit melalui chat (misal: *"Aina, izinkan @Budi akses berkas laporan_keuangan"*), yang kemudian diverifikasi dan dicatat ke dalam audit trail rantai hash SHA-256.

---

## ⚙️ Ringkasan Environment Variables

| Variabel | Default | Deskripsi |
| :--- | :--- | :--- |
| `SERVER_PORT` / `PORT` | `8090` | Port HTTP listening server Aina |
| `SERVER_HOST` | `0.0.0.0` | Host bind server |
| `WHATSMEOW_BASE_URL` | `http://localhost:3000` | Base URL REST API instance Whatsmeow |
| `WHATSMEOW_API_KEY` | `default-secret` | API Key autentikasi ke Whatsmeow Gateway |
| `WHATSMEOW_BOT_JID` | - | JID WhatsApp bot resmi (contoh: `62896xxxx@s.whatsapp.net`) |
| `WHATSMEOW_BOT_NAME` | `Aina` | Nama panggilan bot di obrolan WhatsApp |
| `WHATSMEOW_BOT_SESSION_ID` | `default` | ID sesi Whatsmeow gateway untuk bot utama |
| `WHATSMEOW_COMPANION_JID` | - | *(Opsional)* JID WhatsApp pribadi untuk Companion Sensor |
| `WHATSMEOW_COMPANION_NAME` | `Personal Account` | *(Opsional)* Label nama akun companion di dashboard & simulator |
| `WHATSMEOW_COMPANION_SESSION_ID` | `companion` | *(Opsional)* ID sesi Whatsmeow gateway untuk akun companion |
| `WHATSMEOW_SEND_ENDPOINT` | `/api/v1/messages/send-text` | Endpoint kirim pesan teks Whatsmeow (fallback: `/send/message`) |
| `WHATSMEOW_PRESENCE_ENDPOINT` | `/send/presence` | Endpoint penanda *typing presence* Whatsmeow |
| `AGENT_BINARY_PATH` | `agy` | Lokasi biner Antigravity CLI (otomatis mendeteksi PATH) |
| `AGENT_MODEL` | `cli-default` | Mode model AI (`cli-default` memakai default server `agy` tanpa `--model`; bisa diisi ID model spesifik atau `auto`) |
| `AGENT_WORKSPACE` | `./workspaces/default` | Direktori kerja/scratch aktif bawaan agen (`/app/workspaces/default` di container) |
| `AINA_KB_DIR` / `KNOWLEDGE_BASE_DIR` | *(Opsional)* | Path direktori repositori Knowledge Base eksternal yang ditempelkan (*plugged KB*) |
| `KNOWLEDGE_BASE_REPO` / `AINA_KB_REPO` | *(Opsional)* | URL Git repositori Knowledge Base eksternal untuk auto-clone & sync saat startup |
| `AGENT_TIMEOUT_SECONDS` | `300` | Batas waktu timeout eksekusi agent dalam detik |
| `DATABASE_PATH` | `data/aina.db` | Path berkas SQLite database (`/app/data/aina.db` di container) |
| `ADMIN_KEY` / `AINA_ADMIN_KEY` | *(Auto-generated)* | Kunci rahasia untuk membuka kunci Web Simulator & Wizard |
| `ADMIN_JID` / `AINA_ADMIN_JID` | - | Identitas Root of Trust yang boleh mengubah otorisasi. Boleh **daftar dipisah koma**: `628xxx@s.whatsapp.net,123456789012345@lid` (nomor telepon untuk DM + LID untuk grup). Jika kosong, otomatis memakai `WHATSMEOW_COMPANION_JID` |
| `ADMIN_LID` / `AINA_ADMIN_LID` | - | Alternatif ringkas untuk menambahkan identitas `…@lid` ke Root of Trust tanpa menulis ulang `ADMIN_JID` |
| `AINA_TOKEN_STRATEGY` | `round_robin` | Strategi rotasi pool akun: `round_robin` (diputar merata) atau `sticky` (prioritas sampai limit) |
| `AINA_OAUTH_TOKEN` | - | *(Opsional)* Token OAuth Antigravity CLI mentah (JSON) untuk auto-injeksi di Coolify/Docker |
| `ANTIGRAVITY_TOKEN_PATH` | `/root/.gemini/antigravity-cli/antigravity-oauth-token` | Path berkas token Antigravity aktif di server |
| `AINA_PERSONA_TEXT` | - | *(Opsional)* Teks persona kustom untuk meng-override isi `config/persona.md` |
| `AINA_ORGANIZATION_TEXT` | - | *(Opsional)* Konteks organisasi kustom untuk meng-override `config/organization.md` |
| `SCHEDULER_ENABLED` | `true` | Mengaktifkan pemindaian berkala in-process otomatis |
| `SCHEDULER_INTERVAL_SECONDS` | `60` | Interval pemeriksaan scheduler berkala dalam detik |
| `TZ` / `AINA_TIMEZONE` | `Asia/Jakarta` | Zona waktu operasional (WIB: UTC+7) |
| `AINA_LOCALE` | `id-ID` | Standar locale bahasa dan penanggalan |

---

## 🏛️ Arsitektur Kode (Clean Architecture)

```text
src/
├── core/                        # CORE BUSINESS LOGIC (Murni, Bebas Framework)
│   ├── domain/                  # Entitas & Domain Logic
│   │   ├── message.rs           # Pesan, Pengirim, SenderType, TargetType
│   │   ├── sensor.rs            # Multi-Session WhatsApp (PrimaryBot, UserCompanion, Shadow Sensor)
│   │   ├── gatekeeper.rs        # Evaluasi Mention, DM, & Aturan Privasi Kompanion
│   │   ├── persona.rs           # Persona Engine, Anti-Markdown-Table Formatting
│   │   ├── knowledge.rs         # Linter, Grooming, & GitHub Device Code Flow
│   │   ├── archive.rs           # SQLite FTS5 Full-Text Search BM25 Engine
│   │   └── audit.rs             # Audit Trail Jejak Eksekusi Antigravity
│   ├── ports/                   # Port Interfaces (Dependency Inversion)
│   │   ├── agent_engine.rs      # Trait AgentEnginePort (LLM Invocation, Token Pool & Models)
│   │   ├── whatsapp.rs          # Trait WhatsAppPort (Multi-Session Dispatch & Presence)
│   │   ├── session_store.rs     # Trait SessionStorePort (Chat History & Active Jobs)
│   │   └── ingestion.rs         # Trait KnowledgeIngestionPort & SourceRegistryPort
│   └── usecases/                # Orchestration Use Cases
│       ├── process_message.rs   # ProcessIncomingMessageUseCase (Dual-Session Pipeline)
│       └── scheduled_tick.rs    # ScheduledTickUseCase (Background Grooming & Auto-Healing)
├── adapters/
│   ├── driving/                 # Driving / Inbound Adapters
│   │   ├── webhook.rs           # Axum HTTP Server, Web Simulator, REST API (/api/*)
│   │   ├── scheduler.rs         # In-Process Background Scheduler Runner
│   │   └── cli.rs               # Unified Rust CLI Dispatcher (`aina [subcommand]`)
│   └── driven/                  # Driven / Outbound Adapters
│       ├── agy_cli.rs           # Google Antigravity CLI Adapter (`agy`) & Multi-Account Pool
│       ├── whatsmeow_http.rs    # Whatsmeow Multi-Session REST Client
│       └── sqlite_store.rs      # SQLite Persistence Adapter + FTS5 Search
├── config/                      # Pengaturan aplikasi & pemuat persona
└── main.rs                      # Composition Root & Dependency Injection
```

---

## ❓ Tanya Jawab & Troubleshooting (FAQ)

<details>
<summary><b>1. Aina tidak membalas pesan saya di grup WhatsApp. Mengapa?</b></summary>
Pastikan Anda memanggil atau me-mention Aina:
- Pada <b>Sesi Bot Utama</b>: Sebut nama <code>@Aina</code> atau tag nomor bot. Jika Anda hanya mengirim obrolan biasa tanpa mention, Aina bertindak sebagai <i>Gatekeeper</i> cerdas dan mencatatnya sebagai konteks pasif agar tidak mengganggu alur grup kerja.
- Pada <b>Sesi Companion (Nomor Pribadi)</b>: Awali pesan dengan <code>!aina</code> (contoh: <code>!aina tolong rangkum poin rapat di atas</code>) atau kirim pesan ke nomor sendiri (<i>Message Yourself</i>).
</details>

<details>
<summary><b>2. Bagaimana cara menemukan kode setup jika terminal log terlewat?</b></summary>
Jika Anda belum menyelesaikan wizard <code>/setup</code>, periksa log container dengan perintah:
<pre><code>docker compose logs aina | grep "SETUP / ADMIN CODE"</code></pre>
Atau jika menggunakan Coolify, periksa tab <b>Logs</b> pada aplikasi Aina Anda.
</details>

<details>
<summary><b>3. Muncul pesan status "Unauthenticated" pada Dashboard. Bagaimana solusinya?</b></summary>
Pastikan volume persistent <code>aina_gemini</code> terpasang di <code>/root/.gemini</code> pada Docker/Coolify. Anda tidak perlu repot menyalin file JSON—cukup buka <code>https://aina.domainkamu.com</code>, masukkan Admin Key, dan klik tombol <b><code>⚡ Tambah Akun Google via OAuth Cepat</code></b> langsung dari browser Anda!
</details>

<details>
<summary><b>4. Apakah saya butuh kartu kredit atau API key LLM berbayar pihak ketiga?</b></summary>
Tidak. Aina memanfaatkan antarmuka langsung <b>Google Antigravity CLI (<code>agy</code>)</b> yang terhubung dengan akun Google pengembang Anda, sehingga model-model canggih seperti <b>Gemini 3.8 Flash</b> dan <b>Gemini 3.1 Pro</b> dapat langsung beroperasi secara gratis.
</details>

<details>
<summary><b>5. Bagaimana jika kuota harian Google Gemini / Antigravity habis?</b></summary>
Aina telah dilengkapi fitur <b>Multi-Account Pool</b>! Anda dapat menambahkan 5 s.d. 11 akun Google cadangan. Jika satu akun mencapai kuota (<i>429 Too Many Requests / Resource Exhausted</i>), Aina secara otomatis mengistirahatkan akun tersebut dan <b>seketika mengalihkan request ke akun berikutnya (Round-Robin / Failover)</b> tanpa membuat obrolan di WhatsApp terputus.
</details>

<details>
<summary><b>6. Apakah saya bisa setup Aina tanpa memiliki laptop (hanya dari HP Android)?</b></summary>
Bisa 100%! Anda dapat membuka Dashboard Web Aina langsung dari Google Chrome di HP Anda, lalu gunakan tombol <b><code>⚡ Tambah Akun Google via OAuth Cepat</code></b> (tersedia tombol 1-klik tempel clipboard). Anda juga bisa menjalankan script <code>python3 scripts/login_account.py</code> langsung di terminal Termux Android.
</details>

<details>
<summary><b>7. Bagaimana jika Whatsmeow mengalami putus koneksi (disconnected)?</b></summary>
Cek status koneksi seketika melalui CLI server:
<pre><code>aina status</code></pre>
Jika salah satu sesi terputus, buka antarmuka gateway Whatsmeow Anda dan lakukan tautkan ulang (<i>re-link device</i>) dengan scan QR code baru.
</details>

---

## 📜 Lisensi & Panduan Kontribusi

Proyek ini adalah perangkat lunak sumber terbuka (*open source*) yang dilisensikan di bawah naungan [MIT License](LICENSE).

Kami sangat menyambut kontribusi dari komunitas! Baik berupa perbaikan bug, integrasi sensor data baru, maupun penyempurnaan persona. Silakan baca panduan kontribusi lengkap di **[CONTRIBUTING.md](CONTRIBUTING.md)** sebelum mengajukan *Pull Request*.

```bash
# Menjalankan pengujian regresi lokal sebelum membuat Pull Request:
make test          # cargo nextest (paralel, proses-per-test) + cargo test --doc
make test-fast     # hanya unit test library, untuk iterasi cepat
cargo clippy --all-targets --all-features -- -D warnings
```

`cargo test` tetap didukung, tetapi `cargo nextest` 10–20× lebih cepat pada
suite ini karena setiap test berjalan di proses terpisah dan paralel. Konfigurasi
timeout per test ada di `.config/nextest.toml` (warn 10 s, terminate 60 s), jadi
satu test yang menggantung tidak lagi memblokir seluruh suite. Doc-test tetap
dijalankan terpisah karena nextest tidak menjalankannya.

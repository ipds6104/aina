#!/usr/bin/env python3
"""
skills/activity-reflection/scripts/reflect.py
--------------------------------------------
Engine Refleksi Aktivitas & Adaptasi Diri Otonom Aina:
1. Memanen bukti empiris dari run scheduler (`scheduled_task_runs`), jurnal visual (`status_journal.jsonl`),
   dan jejak aksi WhatsApp (`whatsapp_action_audits`).
2. Menghitung metrik variasi (Boredom & Repetition Score) serta rotasi kuliner/destinasi Pontianak.
3. Mengambil data cuaca faktual Pontianak (real-time via Open-Meteo) untuk grounding fisik.
4. Menghasilkan saran adaptasi nyata dan mengeksekusi modifikasi aktivitas via CLI `aina activity edit`.
"""

import os
import re
import sys
import json
import shlex
import random
import shutil
import sqlite3
import argparse
import subprocess
import urllib.request
import urllib.error
from datetime import datetime, timezone, timedelta
from typing import Dict, Any, List, Optional, Tuple

WIB = timezone(timedelta(hours=7))

# Aksi adaptasi yang aman dieksekusi langsung sebagai perintah CLI di `cmd_adapt --apply`.
# Aksi diagnostik/advisory (`experience_distill`, `promotion_candidate`, `calibration_drift_review`,
# `kb_probe_review`) hanya dicetak sebagai panduan untuk agen agar tidak dieksekusi mentah ke shell.
EXECUTABLE_ADAPT_ACTIONS = {"edit", "discover_interest", "cli"}

# Pontianak Geolocation (Khatulistiwa)
PONTIANAK_LAT = -0.0263
PONTIANAK_LON = 109.3425

# Resolusi path direktori kerja (realpath mencegah split-brain symlink)
_SCRIPT_DIR = os.path.dirname(os.path.realpath(__file__))
SKILL_DIR = os.path.abspath(os.path.join(_SCRIPT_DIR, ".."))
PROJECT_ROOT = os.path.abspath(os.path.join(SKILL_DIR, "..", ".."))

_SCRIPTS_PATH = os.path.join(PROJECT_ROOT, "scripts")
if _SCRIPTS_PATH not in sys.path:
    sys.path.insert(0, _SCRIPTS_PATH)

try:
    from persona.interest import InterestDiscoveryEngine
except Exception:
    InterestDiscoveryEngine = None

# Database & Data Paths (Mendukung container /app dan lokal)
DEFAULT_DB_PATH = os.environ.get(
    "DATABASE_PATH",
    os.path.join(PROJECT_ROOT, "data", "aina.db") if os.path.isdir(os.path.join(PROJECT_ROOT, "data")) else "/app/data/aina.db"
)
DEFAULT_JOURNAL_PATH = os.environ.get(
    "STATUS_JOURNAL_PATH",
    os.path.join(PROJECT_ROOT, "data", "status_journal.jsonl") if os.path.isdir(os.path.join(PROJECT_ROOT, "data")) else "/app/data/status_journal.jsonl"
)
DEFAULT_INTEREST_JOURNAL_PATH = os.environ.get(
    "INTEREST_JOURNAL_PATH",
    os.path.join(PROJECT_ROOT, "data", "interest_journal.jsonl") if os.path.isdir(os.path.join(PROJECT_ROOT, "data")) else "/app/data/interest_journal.jsonl"
)
DEFAULT_ACTIVITIES_DIR = os.environ.get(
    "ACTIVITIES_DIR",
    os.path.join(PROJECT_ROOT, "data", "activities") if os.path.isdir(os.path.join(PROJECT_ROOT, "data")) else "/app/data/activities"
)
DEFAULT_BASELINE_FILE = os.path.join(PROJECT_ROOT, "config", "activities.default.json")

# Ikon Kuliner Khas Pontianak & Sekitarnya untuk Rotasi Variasi (anti-lock + serve_temp)
PONTIANAK_CULINARY_CATALOG = [
    {
        "name": "Es Lidah Buaya",
        "category": "beverage_cold",
        "serve_temp": "cold",
        "best_for": ["siang", "panas", "terik"],
        "keywords": ["lidah buaya", "lidah_buaya"],
        "desc": "Minuman segar es lidah buaya khas Pontianak dengan sirup manis dan selasih, pelepas dahaga di siang khatulistiwa."
    },
    {
        "name": "Ce Hun Tiau",
        "category": "beverage_cold",
        "serve_temp": "cold",
        "best_for": ["siang", "sore", "panas", "terik"],
        "keywords": ["ce hun tiau", "ce_hun_tiau"],
        "desc": "Dessert dingin khas Pontianak berisi tepung sagu kenyal, kacang merah, ketan hitam, santan gurih, dan gula merah."
    },
    {
        "name": "Es Krim Angi (Es Krim Petrus)",
        "category": "dessert",
        "serve_temp": "cold",
        "best_for": ["siang", "sore", "panas", "terik"],
        "keywords": ["es krim angi", "es krim petrus", "es_krim_angi"],
        "desc": "Es krim legendaris Pontianak aneka rasa klasik dengan topping kacang merah, cincau, dan roti tawar."
    },
    {
        "name": "Es Jeruk Pontianak & Madu",
        "category": "beverage_cold",
        "serve_temp": "cold",
        "best_for": ["siang", "panas", "terik"],
        "keywords": ["es jeruk", "jeruk pontianak"],
        "desc": "Perasan jeruk siam Pontianak segar dengan es batu dan sedikit madu alami untuk menyegarkan siang hari."
    },
    {
        "name": "Chai Kwe Siam",
        "category": "snack",
        "serve_temp": "warm",
        "best_for": ["siang", "sore", "gerimis", "santai"],
        "keywords": ["chaikwe", "chai kwe", "chai_kwe", "choipan", "choi pan"],
        "desc": "Chai Kwe kukus/goreng isi bengkuang, kucai, dan talas dengan taburan bawang putih goreng renyah dan sambal pedas manis."
    },
    {
        "name": "Bubur Pedas Pontianak/Sambas",
        "category": "meal_warm",
        "serve_temp": "warm",
        "best_for": ["pagi", "sore", "malam", "hujan", "dingin"],
        "keywords": ["bubur pedas", "bubur_pedas"],
        "desc": "Bubur gurih kaya rempah dan sayuran daun kesum, pakis, taburan kacang tanah goreng dan teri renyah yang menghangatkan suasana."
    },
    {
        "name": "Pisang Goreng Selai Srikaya",
        "category": "snack",
        "serve_temp": "warm",
        "best_for": ["pagi", "sore", "kopi", "gerimis"],
        "keywords": ["pisang goreng", "pisang srikaya", "pisang_srikaya"],
        "desc": "Pisang goreng kipas renyah berbalur selai srikaya legit khas warung kopi Pontianak."
    },
    {
        "name": "Roti Srikaya / Kaya Toast Warkop",
        "category": "snack",
        "serve_temp": "warm",
        "best_for": ["pagi", "sore", "kopi", "hujan"],
        "keywords": ["roti srikaya", "roti kaya", "roti_kaya", "kaya toast"],
        "desc": "Roti panggang hangat beroles mentega dan selai srikaya pandan khas pagi di warkop Pontianak."
    },
    {
        "name": "Lek Tau Suan Hangat",
        "category": "dessert",
        "serve_temp": "warm",
        "best_for": ["sore", "malam", "hujan", "gerimis", "dingin"],
        "keywords": ["tau suan", "tau_suan"],
        "desc": "Dessert hangat kacang hijau kupas berkuah kental pandan dengan taburan cakwe goreng renyah."
    },
    {
        "name": "Pengkang Peniti (Ketan Bakar Ebi)",
        "category": "snack",
        "serve_temp": "warm",
        "best_for": ["sore", "santai", "gerimis"],
        "keywords": ["pengkang"],
        "desc": "Ketan bakar isi ebi khas Kalimantan Barat yang dibungkus daun pisang dengan aroma smoky dan sambal kepah."
    },
    {
        "name": "Kopi Saring Panas (Kopi Kohie)",
        "category": "beverage_warm",
        "serve_temp": "warm",
        "best_for": ["pagi", "sore", "malam", "hujan"],
        "keywords": ["kopi saring", "kopi_saring", "kohie"],
        "desc": "Kopi saring pekat aroma khas warung kopi Jalan Gajah Mada / Reformasi Pontianak."
    },
    {
        "name": "Mie Tiaw Apollo / Pattimura",
        "category": "meal_warm",
        "serve_temp": "warm",
        "best_for": ["siang", "sore", "malam", "makan_malam", "hujan"],
        "keywords": ["mie tiaw", "mie_tiaw", "kwetiau"],
        "desc": "Kwetiau goreng sapi atau siram Pontianak beraroma wok-hei yang sedap dan mengenyangkan."
    },
    {
        "name": "Sotong Pangkong & Sambal Kacang",
        "category": "snack",
        "serve_temp": "warm",
        "best_for": ["malam", "sore", "santai"],
        "keywords": ["sotong pangkong", "sotong_pangkong"],
        "desc": "Cumi kering bakar yang dipipihkan khas Pontianak dengan cocolan sambal kacang dan asam pedas."
    },
    {
        "name": "Bubur Ikan Ahian Hangat",
        "category": "meal_warm",
        "serve_temp": "warm",
        "best_for": ["pagi", "malam", "hujan", "dingin"],
        "keywords": ["bubur ikan", "bubur_ikan"],
        "desc": "Bubur ikan kuah jahe hangat beraroma lembut yang menenangkan saat udara sejuk atau gerimis."
    },
    {
        "name": "Bakmi Kepiting Pontianak",
        "category": "meal_warm",
        "serve_temp": "warm",
        "best_for": ["pagi", "siang", "santai"],
        "keywords": ["bakmi kepiting", "bakmi_kepiting"],
        "desc": "Mie lembut khas Pontianak dengan suwiran daging kepiting segar, pangsit rebus, dan kuah kaldu gurih."
    },
    {
        "name": "Es Matcha Oat / Manual Brew V60",
        "category": "beverage_cold",
        "serve_temp": "cold",
        "best_for": ["pagi", "siang", "sore", "santai"],
        "keywords": ["matcha", "v60", "manual brew", "cold brew"],
        "desc": "Seduhan matcha oat dingin atau manual brew V60 single-origin segar teman kerja santai di kafe lokal."
    },
]

# Minuman hangat malam untuk rotasi (tidak lagi mengunci Kopi Saring setiap malam)
NIGHT_DRINK_CATALOG = [
    {"name": "Teh Chamomile & Madu Hangat", "keywords": ["chamomile"]},
    {"name": "Wedang Jahe Madu & Serai", "keywords": ["jahe madu", "teh jahe", "wedang jahe"]},
    {"name": "Cokelat Panas Kayu Manis", "keywords": ["cokelat panas", "coklat panas", "hot chocolate"]},
    {"name": "Teh Serai Pandan Hangat", "keywords": ["serai pandan", "teh serai"]},
    {"name": "Susu Oat & Vanila Hangat", "keywords": ["susu oat", "oat milk"]},
    {"name": "Kopi Saring Pontianak", "keywords": ["kopi saring", "kopi_saring", "kohie"]},
    {"name": "Teh Oolong / Melati Hangat", "keywords": ["oolong", "teh melati"]},
]

# Destinasi Jalan-jalan & Refreshing Khas Pontianak
PONTIANAK_DESTINATIONS = [
    {
        "slug": "waterfront_kapuas",
        "name": "Waterfront Tepian Sungai Kapuas",
        "vibes": ["senja", "sore", "malam", "angin_sepoi", "outdoor"],
        "keywords": ["waterfront", "tepian kapuas", "tepian_kapuas"],
        "desc": "Menikmati semilir angin tepi Sungai Kapuas saat senja, kapal wisata berlalu-lalang, dan lampu kota mulai gemerlap."
    },
    {
        "slug": "taman_digulis",
        "name": "Taman Digulis Untan (Tugu Digulis)",
        "vibes": ["pagi", "sore", "olahraga", "teduh", "outdoor"],
        "keywords": ["digulis"],
        "desc": "Jalan santai di bawah rindangnya pepohonan taman kota Untan, suasana segar menyegarkan pikiran."
    },
    {
        "slug": "taman_akcaya",
        "name": "Taman Akcaya & Sentra Kuliner",
        "vibes": ["sore", "senja", "santai", "jajanan", "outdoor"],
        "keywords": ["akcaya"],
        "desc": "Duduk santai di bangku taman sore hari sambil menikmati aneka kudapan ringan."
    },
    {
        "slug": "taman_alun_kapuas",
        "name": "Taman Alun-Alun Kapuas",
        "vibes": ["pagi", "sore", "senja", "outdoor"],
        "keywords": ["alun-alun", "alun_alun"],
        "desc": "Ruang terbuka hijau tepi sungai dengan angin sepoi dan pemandangan lalu-lalang perahu."
    },
    {
        "slug": "arboretum_sylva",
        "name": "Hutan Kota Arboretum Sylva Untan",
        "vibes": ["pagi", "sore", "teduh", "outdoor"],
        "keywords": ["arboretum", "sylva"],
        "desc": "Menghirup udara sejuk di bawah kanopi hutan kota kecil yang rindang dan tenang."
    },
    {
        "slug": "warkop_gajah_mada",
        "name": "Kawasan Warung Kopi Jalan Gajah Mada",
        "vibes": ["pagi", "malam", "kerja_santai", "sosial", "indoor"],
        "keywords": ["gajah mada", "warkop"],
        "desc": "Menyeruput kopi atau teh di sudut warkop yang hidup dan penuh interaksi khas Pontianak."
    },
    {
        "slug": "kafe_buku_roastery",
        "name": "Sudut Kafe Buku & Roastery Lokal",
        "vibes": ["pagi", "siang", "sore", "malam", "tenang", "indoor"],
        "keywords": ["roastery", "kafe buku", "hidden gem"],
        "desc": "Pojok nyaman kafe artisan bernuansa kayu hangat, cocok untuk membaca dan ganti suasana kerja saat gerimis."
    },
    {
        "slug": "perpustakaan_daerah",
        "name": "Ruang Baca Perpustakaan Kota",
        "vibes": ["pagi", "siang", "sore", "tenang", "indoor"],
        "keywords": ["perpustakaan", "ruang baca"],
        "desc": "Menikmati ketenangan di antara deretan rak buku dan jendela kaca besar saat di luar panas atau hujan."
    },
    {
        "slug": "teras_stargazing",
        "name": "Teras Rumah Menatap Langit Malam",
        "vibes": ["malam", "tenang", "stargaze", "hening", "indoor"],
        "keywords": ["teras rumah", "balkon", "stargazing"],
        "desc": "Duduk di teras rumah memandang langit khatulistiwa malam hari dengan minuman hangat."
    },
    {
        "slug": "sudut_kerja_jendela",
        "name": "Sudut Kerja Dekat Jendela Rumah",
        "vibes": ["pagi", "siang", "sore", "malam", "tenang", "indoor"],
        "keywords": ["meja kerja", "jendela rumah", "jendela kamar"],
        "desc": "Suasana WFH tenang di balik jendela kamar ditemani aroma minuman hangat dan musik instrumental lembut."
    },
]

# Katalog busana untuk rotasi dinamis (mengurangi dominasi wfh_cozy & outdoor_nature)
OUTFIT_POOL = [
    ("wfh_cozy", "oversized knit sweater lembut nyaman untuk cuaca sejuk atau bersantai di rumah."),
    ("smart_casual", "kemeja katun rapi dan knit vest yang fleksibel untuk kerja maupun kafe."),
    ("outdoor_nature", "blus katun pastel dan celana linen longgar yang sejuk berangin."),
    ("night_stargaze", "hoodie fleece navy hangat yang nyaman untuk udara malam tenang."),
    ("muslimah_chic", "pashmina soft silver-lavender flowy dan outer beige dengan bros bulan sabit perak di sisi kiri hijab."),
    ("muslimah_cozy", "hijab jersey krem nyaman dengan cardigan rajut lavender dan bros celestial perak."),
    ("muslimah_syari", "khimar dusty-lavender anggun dan abaya earth-tone sejuk dengan bros bulan sabit perak."),
    ("celestial_sig", "gaun navy-blue bernuansa rasi bintang lembut untuk suasana malam spesial."),
]


def get_wib_now() -> datetime:
    return datetime.now(WIB)


def fetch_pontianak_weather() -> Dict[str, Any]:
    """Mengambil kondisi cuaca faktual Pontianak secara real-time dari Open-Meteo."""
    url = (
        f"https://api.open-meteo.com/v1/forecast?"
        f"latitude={PONTIANAK_LAT}&longitude={PONTIANAK_LON}&"
        f"current=temperature_2m,relative_humidity_2m,weather_code,is_day,precipitation,rain"
    )
    req = urllib.request.Request(
        url,
        headers={"User-Agent": "AinaPersona/0.2 (Pontianak; AutonomousAgent)"}
    )

    try:
        with urllib.request.urlopen(req, timeout=4.0) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            current = data.get("current", {})
            temp = current.get("temperature_2m", 28.0)
            humidity = current.get("relative_humidity_2m", 85)
            wmo_code = current.get("weather_code", 0)
            precip = current.get("precipitation", 0.0)
            rain = current.get("rain", 0.0)

            # Terjemahan WMO Weather Code
            condition, is_rainy = parse_wmo_code(wmo_code, precip, rain)

            return {
                "source": "open-meteo",
                "location": "Pontianak, Kalimantan Barat",
                "temperature_c": temp,
                "humidity_pct": humidity,
                "weather_code": wmo_code,
                "condition": condition,
                "is_rainy": is_rainy,
                "precipitation_mm": precip,
                "summary": f"{condition}, {temp}°C, kelembapan {humidity}%"
            }
    except Exception as e:
        # Fallback estimasi tropis khatulistiwa bila offline
        now = get_wib_now()
        is_afternoon = 13 <= now.hour <= 17
        temp_est = 31.0 if is_afternoon else 26.5
        return {
            "source": "offline_tropical_fallback",
            "location": "Pontianak, Kalimantan Barat",
            "temperature_c": temp_est,
            "humidity_pct": 85,
            "weather_code": 1,
            "condition": "Sebagian Berawan (Estimasi Khatulistiwa)",
            "is_rainy": False,
            "precipitation_mm": 0.0,
            "summary": f"Sebagian Berawan, {temp_est}°C (perkiraan lokal: {e})"
        }


def parse_wmo_code(code: int, precip: float, rain: float) -> Tuple[str, bool]:
    """Menerjemahkan kode cuaca WMO ke bahasa Indonesia yang ramah."""
    if code == 0:
        return "Cerah Lapang", False
    elif code in [1, 2]:
        return "Cerah Berawan", False
    elif code == 3:
        return "Mendung / Berawan Tebal", False
    elif code in [45, 48]:
        return "Berkabut Tipis", False
    elif code in [51, 53, 55]:
        return "Gerimis Halus", True
    elif code in [61, 63, 65]:
        return "Hujan Basah", True
    elif code in [80, 81, 82]:
        return "Hujan Rintik-Rintik / Hujan Lokal", True
    elif code in [95, 96, 99]:
        return "Hujan Disertai Petir (Badai Tropis)", True
    else:
        if precip > 0.1 or rain > 0.1:
            return "Gerimis Tropis", True
        return "Berawan Khatulistiwa", False


def get_sqlite_conn(db_path: str = DEFAULT_DB_PATH) -> Optional[sqlite3.Connection]:
    if not os.path.isfile(db_path):
        return None
    try:
        conn = sqlite3.connect(db_path)
        conn.row_factory = sqlite3.Row
        return conn
    except Exception:
        return None


def harvest_daily_runs(db_path: str = DEFAULT_DB_PATH, limit: int = 15) -> List[Dict[str, Any]]:
    """Mengambil riwayat eksekusi scheduled_task_runs hari ini."""
    conn = get_sqlite_conn(db_path)
    if not conn:
        return []

    try:
        cur = conn.cursor()
        # Periksa apakah tabel ada
        cur.execute("SELECT name FROM sqlite_master WHERE type='table' AND name='scheduled_task_runs'")
        if not cur.fetchone():
            return []

        # Ambil awal hari ini dalam WIB (epoch seconds)
        now_wib = get_wib_now()
        start_of_day = datetime(now_wib.year, now_wib.month, now_wib.day, 0, 0, 0, tzinfo=WIB)
        start_epoch = int(start_of_day.timestamp())

        cur.execute(
            """
            SELECT id, task_id, task_title, target_jid, status, duration_secs, error_message, output_preview, executed_at_epoch
            FROM scheduled_task_runs
            WHERE executed_at_epoch >= ?
            ORDER BY executed_at_epoch DESC
            LIMIT ?
            """,
            (start_epoch, limit)
        )
        rows = cur.fetchall()
        runs = []
        for r in rows:
            dt = datetime.fromtimestamp(r["executed_at_epoch"], tz=WIB)
            runs.append({
                "id": r["id"],
                "task_id": r["task_id"],
                "title": r["task_title"],
                "target_jid": r["target_jid"],
                "status": r["status"],
                "duration_secs": r["duration_secs"],
                "error": r["error_message"],
                "output_preview": r["output_preview"][:150] if r["output_preview"] else None,
                "time_str": dt.strftime("%H:%M:%S WIB"),
                "epoch": r["executed_at_epoch"]
            })
        return runs
    except Exception as e:
        sys.stderr.write(f"Gagal memanen scheduled_task_runs: {e}\n")
        return []
    finally:
        conn.close()


def resolve_aina_bin() -> Optional[str]:
    """Mencari binary `aina` kanonik dari AINA_BIN atau PATH tanpa menduplikasi logika Rust."""
    env_bin = os.environ.get("AINA_BIN")
    if env_bin and os.path.isfile(env_bin) and os.access(env_bin, os.X_OK):
        return env_bin
    return shutil.which("aina")


def run_aina_json(
    subargs: List[str],
    db_path: Optional[str] = None,
    timeout: int = 15,
) -> Optional[Dict[str, Any]]:
    """Memanggil subcommand `aina ... --json` secara non-interaktif sebagai single source of truth."""
    aina_bin = resolve_aina_bin()
    if not aina_bin:
        return None
    env = os.environ.copy()
    if db_path:
        env["DATABASE_PATH"] = db_path
    cmd = [aina_bin, *subargs]
    if "--json" not in cmd:
        cmd.append("--json")
    try:
        proc = subprocess.run(
            cmd,
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        if proc.returncode != 0 or not proc.stdout.strip():
            return None
        return json.loads(proc.stdout)
    except Exception:
        return None


def harvest_compositional_health(db_path: str = DEFAULT_DB_PATH) -> Dict[str, Any]:
    """Mengumpulkan metrik Fase 23-28 dari CLI Rust kanonik (`aina metacog reflect` & `aina kb probe`)."""
    return {
        "metacog": run_aina_json(["metacog", "reflect", "--hours", "24"], db_path=db_path),
        "kb_probe": run_aina_json(["kb", "probe"]),
    }


def harvest_experience_records(db_path: str = DEFAULT_DB_PATH, limit: int = 5) -> List[Dict[str, Any]]:
    """Membaca catatan pengalaman teknis aktif (non-consolidated, non-placeholder) dari SQLite."""
    conn = get_sqlite_conn(db_path)
    if not conn:
        return []
    try:
        cur = conn.cursor()
        cur.execute("SELECT name FROM sqlite_master WHERE type='table' AND name='experience_records'")
        if not cur.fetchone():
            return []
        cur.execute("PRAGMA table_info(experience_records)")
        cols = {r[1] for r in cur.fetchall()}
        where_clauses = [
            "TRIM(lesson) NOT LIKE '<%>'",
            "TRIM(cue) NOT LIKE '<%>'",
            "TRIM(lesson) != ''",
        ]
        if "consolidated_into" in cols:
            where_clauses.append("consolidated_into IS NULL")
        reuse_col = "reuse_count" if "reuse_count" in cols else "1 AS reuse_count"
        order_col = "reuse_count DESC, created_at_epoch DESC" if "reuse_count" in cols else "created_at_epoch DESC"
        cur.execute(
            f"""
            SELECT id, domain, cue, lesson, evidence, confidence, task_id, {reuse_col}, created_at_epoch
            FROM experience_records
            WHERE {' AND '.join(where_clauses)}
            ORDER BY {order_col}
            LIMIT ?
            """,
            (limit,),
        )
        rows = cur.fetchall()
        return [
            {
                "id": r["id"],
                "domain": r["domain"],
                "cue": r["cue"],
                "lesson": r["lesson"],
                "evidence": r["evidence"],
                "confidence": r["confidence"],
                "task_id": r["task_id"],
                "reuse_count": r["reuse_count"],
            }
            for r in rows
        ]
    except Exception as e:
        sys.stderr.write(f"Gagal memanen experience_records: {e}\n")
        return []
    finally:
        conn.close()


def _significant_tokens(text: str) -> set:
    stopwords = {"yang", "dan", "atau", "untuk", "dari", "dengan", "pada", "dalam", "gagal", "error", "the", "and", "for"}
    return {
        tok
        for tok in re.findall(r"[a-z0-9_-]{3,}", text.lower())
        if tok not in stopwords
    }


def find_matching_experience(query: str, db_path: str = DEFAULT_DB_PATH) -> Optional[Dict[str, Any]]:
    """Mencari pelajaran pengalaman aktif teruji dengan overlap token bermakna (menghindari child terkonsolidasi)."""
    q_tokens = _significant_tokens(query)
    if not q_tokens:
        return None
    active = harvest_experience_records(db_path, limit=100)
    best: Optional[Tuple[int, Dict[str, Any]]] = None
    min_overlap = 1 if len(q_tokens) <= 2 else 2
    for rec in active:
        rec_tokens = _significant_tokens(f"{rec['cue']} {rec['lesson']}")
        overlap = len(q_tokens & rec_tokens)
        if overlap >= min_overlap and (best is None or overlap > best[0]):
            best = (overlap, rec)
    return best[1] if best else None


def harvest_recent_status_journal(journal_path: str = DEFAULT_JOURNAL_PATH, limit: int = 10) -> List[Dict[str, Any]]:
    """Membaca riwayat publikasi status WhatsApp dari file journal."""
    if not os.path.isfile(journal_path):
        return []

    entries = []
    try:
        with open(journal_path, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    entries.append(json.loads(line))
                except json.JSONDecodeError:
                    continue
        return entries[-limit:]
    except Exception as e:
        sys.stderr.write(f"Gagal membaca status_journal: {e}\n")
        return []


def harvest_chat_audits(db_path: str = DEFAULT_DB_PATH, limit: int = 10) -> List[Dict[str, Any]]:
    """Membaca interaksi obrolan WhatsApp hari ini dari whatsapp_action_audits."""
    conn = get_sqlite_conn(db_path)
    if not conn:
        return []

    try:
        cur = conn.cursor()
        cur.execute("SELECT name FROM sqlite_master WHERE type='table' AND name='whatsapp_action_audits'")
        if not cur.fetchone():
            return []

        now_wib = get_wib_now()
        start_of_day = datetime(now_wib.year, now_wib.month, now_wib.day, 0, 0, 0, tzinfo=WIB)
        start_epoch = int(start_of_day.timestamp())

        cur.execute(
            """
            SELECT id, sender_jid, chat_jid, tools_invoked, duration_seconds, status, error_message, created_at_epoch, usecase
            FROM whatsapp_action_audits
            WHERE created_at_epoch >= ?
            ORDER BY created_at_epoch DESC
            LIMIT ?
            """,
            (start_epoch, limit)
        )
        rows = cur.fetchall()
        audits = []
        for r in rows:
            dt = datetime.fromtimestamp(r["created_at_epoch"], tz=WIB)
            audits.append({
                "id": r["id"],
                "sender_jid": r["sender_jid"],
                "chat_jid": r["chat_jid"],
                "tools": json.loads(r["tools_invoked"]) if r["tools_invoked"] else [],
                "duration_secs": r["duration_seconds"],
                "status": r["status"],
                "error": r["error_message"],
                "usecase": r["usecase"],
                "time_str": dt.strftime("%H:%M:%S WIB")
            })
        return audits
    except Exception as e:
        sys.stderr.write(f"Gagal memanen whatsapp_action_audits: {e}\n")
        return []
    finally:
        conn.close()


def _entry_blob(entry: Dict[str, Any]) -> str:
    return " ".join([
        str(entry.get("theme", "")),
        str(entry.get("caption", "")),
        str(entry.get("novelty_twist", "")),
        str(entry.get("boredom_reflection", "")),
        str(entry.get("outfit", "")),
    ]).lower()


def _keyword_recency_penalty(
    journal: List[Dict[str, Any]],
    keywords: List[str],
    window: int = 12,
) -> Tuple[int, int]:
    """Mengembalikan (penalti_skor, jumlah_kemunculan) untuk motif dalam N entri terakhir."""
    if not journal or not keywords:
        return 0, 0
    recent = journal[-window:]
    hits = 0
    penalty = 0
    total = len(recent)
    for idx, entry in enumerate(recent):
        blob = _entry_blob(entry)
        if any(kw.lower() in blob for kw in keywords):
            hits += 1
            # Entri makin baru mendapat penalti makin besar
            age = total - 1 - idx
            penalty += 10 if age < 3 else 6
    return penalty, hits


def _pick_weighted_best(
    scored_items: List[Tuple[int, Dict[str, Any]]],
    rng: Optional[random.Random] = None,
) -> Dict[str, Any]:
    """Memilih secara acak di antara kandidat skor tertinggi (menghilangkan bias urutan indeks)."""
    chooser = rng or random
    scored_items.sort(key=lambda x: x[0], reverse=True)
    best_score = scored_items[0][0]
    top_pool = [item for sc, item in scored_items if sc == best_score]
    return chooser.choice(top_pool)


def harvest_recent_interests(
    interest_journal_path: str = DEFAULT_INTEREST_JOURNAL_PATH,
    limit: int = 10,
) -> List[Dict[str, Any]]:
    """Membaca riwayat penemuan minat dari interest_journal.jsonl."""
    if not os.path.isfile(interest_journal_path):
        return []
    entries = []
    try:
        with open(interest_journal_path, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    entries.append(json.loads(line))
                except json.JSONDecodeError:
                    continue
        return entries[-limit:]
    except Exception:
        return []


def evaluate_daily_experience(
    runs: List[Dict[str, Any]],
    journal: List[Dict[str, Any]],
    weather: Dict[str, Any],
    compositional_health: Optional[Dict[str, Any]] = None,
    interests: Optional[List[Dict[str, Any]]] = None,
    rng: Optional[random.Random] = None,
) -> Dict[str, Any]:
    """
    Mengevaluasi keseimbangan aktivitas, tingkat kebosanan (boredom score),
    serta merumuskan rekomendasi rotasi anti-duplikat (kuliner siang/senja,
    minuman malam, destinasi, busana, dan topik minat baru).
    """
    now_wib = get_wib_now()

    # 1. Analisis Kinerja Eksekusi
    total_runs = len(runs)
    success_runs = sum(1 for r in runs if r["status"] == "success")
    failed_runs = sum(1 for r in runs if r["status"] != "success")
    failed_task_items = [r for r in runs if r["status"] != "success"]

    # 2. Analisis Kejenuhan Tema, Motif & Busana dari Jurnal
    recent_themes = [j.get("theme", "") for j in journal[-5:]]
    recent_outfits = [j.get("outfit", "") for j in journal[-5:]]

    theme_counts: Dict[str, int] = {}
    for t in recent_themes:
        if t:
            theme_counts[t] = theme_counts.get(t, 0) + 1

    outfit_counts: Dict[str, int] = {}
    for o in recent_outfits:
        if o:
            outfit_counts[o] = outfit_counts.get(o, 0) + 1

    # Deteksi motif berulang (kuliner/destinasi/minuman) lintas variasi slug
    repeated_avoid_terms: List[str] = []
    motif_penalties_summary: Dict[str, int] = {}
    for item in PONTIANAK_CULINARY_CATALOG:
        _, hits = _keyword_recency_penalty(journal, item.get("keywords", []), window=12)
        if hits >= 2:
            repeated_avoid_terms.append(item["name"])
            motif_penalties_summary[item["name"]] = hits
    for dest in PONTIANAK_DESTINATIONS:
        _, hits = _keyword_recency_penalty(journal, dest.get("keywords", []), window=12)
        if hits >= 2:
            repeated_avoid_terms.append(dest["name"])
            motif_penalties_summary[dest["name"]] = hits

    # Skor kebosanan (0.0 = segar, 1.0 = sangat jenuh)
    max_theme_rep = max(theme_counts.values()) if theme_counts else 1
    max_outfit_rep = max(outfit_counts.values()) if outfit_counts else 1
    motif_boredom = min(0.4, 0.15 * len(repeated_avoid_terms))
    boredom_score = min(1.0, (max_theme_rep * 0.25) + (max_outfit_rep * 0.25) + motif_boredom)

    # 3. Pemilihan Rekomendasi Kuliner Terpisah per Slot dengan Cooldown Anti-Repeat
    is_rain = weather.get("is_rainy", False)
    temp = weather.get("temperature_c", 28.0)
    hour = now_wib.hour

    # 3a. Kuliner Sore/Senja (atau rekomendasi utama sesuai cuaca saat ini)
    senja_scored: List[Tuple[int, Dict[str, Any]]] = []
    for item in PONTIANAK_CULINARY_CATALOG:
        score = 0
        if is_rain and any(v in item["best_for"] for v in ["hujan", "dingin", "gerimis"]):
            score += 3
        if temp >= 30.0 and any(v in item["best_for"] for v in ["panas", "terik"]):
            score += 3
        if hour < 11 and "pagi" in item["best_for"]:
            score += 2
        elif 11 <= hour < 15 and "siang" in item["best_for"]:
            score += 2
        elif 15 <= hour < 19 and "sore" in item["best_for"]:
            score += 2
        elif hour >= 19 and "malam" in item["best_for"]:
            score += 2
        pen, _ = _keyword_recency_penalty(journal, item.get("keywords", []), window=12)
        score -= pen
        senja_scored.append((score, item))
    recommended_food = _pick_weighted_best(senja_scored, rng=rng)

    # 3b. Minuman/Hidangan Siang (hanya serve_temp == 'cold' agar TIDAK pernah muncul "Chai Kwe Siam dingin")
    siang_candidates = [
        item for item in PONTIANAK_CULINARY_CATALOG
        if item.get("serve_temp") == "cold"
    ] or PONTIANAK_CULINARY_CATALOG
    siang_scored: List[Tuple[int, Dict[str, Any]]] = []
    for item in siang_candidates:
        score = 2 if ("siang" in item["best_for"] or "panas" in item["best_for"]) else 0
        if item["name"] == recommended_food["name"]:
            score -= 5
        pen, _ = _keyword_recency_penalty(journal, item.get("keywords", []), window=12)
        score -= pen
        siang_scored.append((score, item))
    recommended_food_siang = _pick_weighted_best(siang_scored, rng=rng)

    # 3c. Sarapan/Fokus Pagi
    pagi_candidates = [
        item for item in PONTIANAK_CULINARY_CATALOG
        if "pagi" in item.get("best_for", [])
    ] or PONTIANAK_CULINARY_CATALOG
    pagi_scored: List[Tuple[int, Dict[str, Any]]] = []
    for item in pagi_candidates:
        score = 2
        if item["name"] in {recommended_food["name"], recommended_food_siang["name"]}:
            score -= 5
        pen, _ = _keyword_recency_penalty(journal, item.get("keywords", []), window=12)
        score -= pen
        pagi_scored.append((score, item))
    recommended_food_pagi = _pick_weighted_best(pagi_scored, rng=rng)

    # 3d. Minuman Malam Hangat (rotasi penuh, tidak hardcode Kopi Saring)
    malam_scored: List[Tuple[int, Dict[str, Any]]] = []
    for drink in NIGHT_DRINK_CATALOG:
        pen, _ = _keyword_recency_penalty(journal, drink.get("keywords", []), window=12)
        malam_scored.append((-pen, drink))
    recommended_drink_malam = _pick_weighted_best(malam_scored, rng=rng)

    # 4. Pemilihan Rekomendasi Destinasi Jalan-jalan dengan Cooldown Anti-Repeat
    suitable_dest: List[Tuple[int, Dict[str, Any]]] = []
    for dest in PONTIANAK_DESTINATIONS:
        score = 0
        if is_rain:
            if "outdoor" in dest["vibes"]:
                score -= 2
            if "indoor" in dest["vibes"]:
                score += 3
        else:
            if "outdoor" in dest["vibes"]:
                score += 2
        if 16 <= hour <= 18 and "senja" in dest["vibes"]:
            score += 2
        elif hour >= 19 and "malam" in dest["vibes"]:
            score += 2
        pen, _ = _keyword_recency_penalty(journal, dest.get("keywords", []), window=12)
        score -= pen
        suitable_dest.append((score, dest))
    recommended_destination = _pick_weighted_best(suitable_dest, rng=rng)

    # 5. Rekomendasi Busana Berdasarkan Cuaca & Cooldown Riwayat 5 Status Terakhir
    outfit_scored: List[Tuple[int, Dict[str, Any]]] = []
    for preset, reason in OUTFIT_POOL:
        score = 0
        if is_rain and preset in {"wfh_cozy", "muslimah_cozy", "smart_casual"}:
            score += 3
        elif not is_rain and ("waterfront" in recommended_destination["slug"] or "taman" in recommended_destination["slug"] or "arboretum" in recommended_destination["slug"]):
            if preset in {"outdoor_nature", "muslimah_chic", "smart_casual"}:
                score += 3
        elif hour >= 20 and preset in {"night_stargaze", "celestial_sig", "muslimah_cozy"}:
            score += 3
        elif preset in {"smart_casual", "muslimah_chic", "muslimah_syari"}:
            score += 2
        # Penalti kuat bila mendominasi 5 status terakhir
        rep_recent = outfit_counts.get(preset, 0)
        score -= rep_recent * 4
        if recent_outfits and recent_outfits[-1] == preset:
            score -= 6
        outfit_scored.append((score, {"preset": preset, "reason": reason}))
    chosen_outfit = _pick_weighted_best(outfit_scored, rng=rng)
    recommended_outfit = chosen_outfit["preset"]
    outfit_reason = chosen_outfit["reason"]

    # Ambil hingga 2 topik segar berbeda dari interest_journal (prioritaskan hasil search_web `dyn_*`)
    fresh_interest = None
    fresh_interest_malam = None
    if interests:
        chooser = rng or random
        recent_blob = " ".join(_entry_blob(e) for e in journal[-10:])
        dyn_pool = []
        seed_pool = []
        seen_titles = set()
        for item in reversed(interests[-25:]):
            title = (item.get("title") or "").strip()
            if not title or title.lower() in seen_titles:
                continue
            words = [w for w in title.lower().split() if len(w) >= 5][:3]
            if words and sum(1 for w in words if w in recent_blob) >= 2:
                continue
            seen_titles.add(title.lower())
            if str(item.get("id", "")).startswith("dyn_"):
                dyn_pool.append(item)
            else:
                seed_pool.append(item)
        pool = dyn_pool if dyn_pool else (seed_pool or list(interests[-5:]))
        pool_copy = list(pool)
        chooser.shuffle(pool_copy)
        fresh_interest = pool_copy[0]
        if len(pool_copy) > 1:
            fresh_interest_malam = pool_copy[1]
        elif seed_pool:
            fresh_interest_malam = chooser.choice(seed_pool)
        else:
            fresh_interest_malam = fresh_interest

    # 6. Formulasi Kebutuhan Riset Web Terarah (Gated Novelty Web Search)
    web_search_prompts = []
    month_year = now_wib.strftime("%B %Y")

    if is_rain:
        web_search_prompts.append({
            "topic": "Cuaca & Peringatan Dini BMKG",
            "query": "prakiraan cuaca bmkg pontianak hari ini dan besok",
            "reason": "Memastikan durasi hujan rintik dan potensi petir di Pontianak sebelum merencanakan aktivitas luar."
        })
    else:
        web_search_prompts.append({
            "topic": "Suhu & Kenyamanan Luar Ruangan",
            "query": "suhu dan cuaca pontianak sore ini",
            "reason": "Memverifikasi kenyamanan suhu di luar ruangan sebelum merencanakan jalan santai."
        })

    if boredom_score >= 0.5 or now_wib.weekday() in [4, 5, 6]:
        web_search_prompts.append({
            "topic": "Eksplorasi Destinasi Baru / Event",
            "query": f"rekomendasi coffee shop santai hidden gem pontianak {now_wib.year}",
            "reason": "Mencari inspirasi sudut kota atau kedai kopi baru di Pontianak untuk mengatasi kejenuhan rutinitas."
        })
    else:
        web_search_prompts.append({
            "topic": "Eksplorasi Kuliner Lokal",
            "query": f"kuliner khas pontianak legendaris {recommended_food['name']}",
            "reason": "Memperkaya wawasan sensorik dan kisah budaya di balik hidangan khas Pontianak."
        })

    if hour >= 18:
        web_search_prompts.append({
            "topic": "Fenomena Astronomi Langit Malam",
            "query": f"fenomena astronomi langit malam indonesia {month_year}",
            "reason": "Mencari inspirasi adegan stargazing khatulistiwa (fase bulan, hujan meteor, konjungsi planet)."
        })

    if InterestDiscoveryEngine:
        sampled_interest = InterestDiscoveryEngine.sample_interest()
        web_search_prompts.append({
            "topic": f"Penemuan Ketertarikan Baru ({sampled_interest['category'].replace('_', ' ').title()})",
            "query": sampled_interest.get("search_query", "tren inovasi teknologi lifestyle terkini"),
            "reason": f"Mengeksplorasi wawasan baru '{sampled_interest.get('title')}' untuk memperkaya status WhatsApp Aina."
        })

    return {
        "timestamp_wib": now_wib.strftime("%Y-%m-%d %H:%M:%S WIB"),
        "performance": {
            "total_runs_today": total_runs,
            "success_runs": success_runs,
            "failed_runs": failed_runs,
            "failed_task_items": failed_task_items
        },
        "novelty": {
            "boredom_score": round(boredom_score, 2),
            "recent_themes": recent_themes,
            "recent_outfits": recent_outfits,
            "avoid_terms": repeated_avoid_terms,
            "repeated_motif_counts": motif_penalties_summary,
            "is_stagnant": boredom_score >= 0.7 or bool(repeated_avoid_terms),
        },
        "recommendations": {
            "food": recommended_food,
            "food_pagi": recommended_food_pagi,
            "food_siang": recommended_food_siang,
            "drink_malam": recommended_drink_malam,
            "destination": recommended_destination,
            "outfit": {
                "preset": recommended_outfit,
                "reason": outfit_reason
            },
            "fresh_interest": fresh_interest,
            "fresh_interest_malam": fresh_interest_malam,
        },
        "compositional_health": compositional_health or {"metacog": None, "kb_probe": None},
        "web_search_prompts": web_search_prompts
    }


def generate_adaptation_suggestions(
    eval_result: Dict[str, Any],
    weather: Dict[str, Any]
) -> List[Dict[str, str]]:
    """Menyusun saran modifikasi perintah CLI `aina activity edit` konkret & aman dari shell substitution."""
    now_wib = get_wib_now()
    recs = eval_result["recommendations"]
    food_senja = recs["food"]
    food_siang = recs.get("food_siang") or food_senja
    food_pagi = recs.get("food_pagi") or food_senja
    drink_malam = recs.get("drink_malam") or {"name": "Teh Chamomile & Madu Hangat"}
    dest = recs["destination"]
    outfit = recs["outfit"]
    fresh_interest = recs.get("fresh_interest")
    fresh_interest_malam = recs.get("fresh_interest_malam") or fresh_interest
    avoid_terms = eval_result.get("novelty", {}).get("avoid_terms") or []
    avoid_clause = (
        f" Hindari mengulang: {', '.join(avoid_terms[:4])}."
        if avoid_terms
        else ""
    )
    interest_clause = (
        f" Boleh selipkan inspirasi segar: {fresh_interest.get('title')}."
        if fresh_interest and fresh_interest.get("title")
        else ""
    )
    interest_clause_malam = (
        f" Boleh selipkan inspirasi segar: {fresh_interest_malam.get('title')}."
        if fresh_interest_malam and fresh_interest_malam.get("title")
        else ""
    )

    weather_cond = weather["condition"]
    temp = weather["temperature_c"]

    suggestions = []

    # 1. Modifikasi Status Pagi (rotasi minuman/kuliner pagi + minat segar + anti-repeat)
    pagi_note = (
        f"[Konteks Harian] Inspirasi pagi: {food_pagi['name']} ({food_pagi['desc']}) "
        f"dengan suasana santai sebelum mulai aktivitas.{interest_clause}{avoid_clause} "
        f"Cek cuaca aktual saat eksekusi."
    )
    suggestions.append({
        "slug": "status_pagi",
        "action": "edit",
        "cmd": f"aina activity edit status_pagi --append {json.dumps(pagi_note, ensure_ascii=False)} --file",
        "description": f"Semai inspirasi pagi baru ({food_pagi['name']}) dan cooldown anti-repeat ke status pagi."
    })

    # 2. Modifikasi Status Senja / Sore (TANPA backtick agar tidak terpotong shell substitution!)
    senja_note = (
        f"[Konteks Harian] Cuaca Pontianak sore terakhir terpantau: {weather_cond} ({temp}°C). "
        f"Ide sore: {food_senja['name']} ({food_senja['desc']}) atau mampir ke {dest['name']}. "
        f"Rekomendasi busana: {outfit['preset']}.{avoid_clause}"
    )
    suggestions.append({
        "slug": "status_senja",
        "action": "edit",
        "cmd": f"aina activity edit status_senja --append {json.dumps(senja_note, ensure_ascii=False)} --file",
        "description": f"Sematkan nuansa sore Pontianak ({food_senja['name']} & {dest['name']}) ke status senja hari ini."
    })

    # 3. Modifikasi Status Siang (khusus minuman/dessert dingin + tanpa klaim suhu sore sebagai siang)
    siang_note = (
        f"[Konteks Harian] Ide jeda siang segar: {food_siang['name']} ({food_siang['desc']}). "
        f"Cek cuaca aktual Pontianak saat jam 12:15 WIB agar suasana tetap relevan.{avoid_clause}"
    )
    suggestions.append({
        "slug": "status_siang",
        "action": "edit",
        "cmd": f"aina activity edit status_siang --append {json.dumps(siang_note, ensure_ascii=False)} --file",
        "description": f"Tambahkan variasi penyegar siang ({food_siang['name']}) tanpa menempelkan snack panas/suhu kemarin."
    })

    # 4. Modifikasi Status Malam (minuman hangat ter-rotasi, tidak lagi hardcode Kopi Saring)
    malam_note = (
        f"[Konteks Harian] Refleksi malam khatulistiwa di {dest['name']} "
        f"sambil mengenakan {outfit['preset']} ditemani {drink_malam['name']}.{interest_clause_malam}{avoid_clause}"
    )
    suggestions.append({
        "slug": "status_malam",
        "action": "edit",
        "cmd": f"aina activity edit status_malam --append {json.dumps(malam_note, ensure_ascii=False)} --file",
        "description": f"Tambahkan suasana malam di {dest['name']} dengan {drink_malam['name']}."
    })

    # 5. Injeksi Kebaruan (Novelty Discovery) jika jenuh atau memasuki akhir pekan
    novelty_info = eval_result.get("novelty", {})
    if novelty_info.get("boredom_score", 0.0) >= 0.5 or avoid_terms or now_wib.weekday() in [4, 5, 6]:
        prompts = eval_result.get("web_search_prompts", [])
        top_query = prompts[-1]["query"] if prompts else "tren teknologi AI inovasi gaya hidup 2026"
        suggestions.append({
            "slug": "novelty_discovery",
            "action": "discover_interest",
            "cmd": "python3 scripts/persona_status.py discover --today --recency today",
            "description": f"Picu eksplorasi minat baru (Novelty Curiosity Engine) untuk memperkaya wawasan dan variasi status Aina (rekomendasi query: {top_query})."
        })

    # 5. Bridge ke Experience Library: Kristalisasi Pelajaran jika Ada Tugas yang Gagal
    perf = eval_result.get("performance", {})
    failed_items = perf.get("failed_task_items", [])
    for fr in failed_items:
        err_msg = (fr.get("error") or "execution error").replace('"', "'")[:40]
        sug_cmd = (
            f'Diagnosa akar masalah "{fr["title"]} gagal: {err_msg}" lalu catat solusi nyata: '
            f'aina experience add --cue "{fr["title"]} gagal: {err_msg}" '
            f'--lesson "JELASKAN_AKAR_MASALAH_DAN_SOLUSI_VERIFIED" '
            f'--evidence "Tercatat di run #{fr["id"]}" --domain "system"'
        )
        suggestions.append({
            "slug": f"experience_{fr['id']}",
            "action": "experience_distill",
            "cmd": sug_cmd,
            "description": f"Kristalisasi kegagalan teknis tugas `{fr['title']}` ke Experience Library setelah solusi terverifikasi (placeholder <...> akan ditolak CLI)."
        })

    # 6. Koherensi Komposisional Paper (Fase 24, 26, 27, 28): MDL Distill, Calibration Drift, KB Probe
    comp = eval_result.get("compositional_health") or {}
    metacog = comp.get("metacog") or {}
    distill = metacog.get("distillation") or {}
    if distill.get("clusters_found", 0) > 0:
        suggestions.append({
            "slug": "experience_mdl_distill",
            "action": "cli",
            "cmd": "aina experience distill --apply --json",
            "description": f"Konsolidasikan {distill['clusters_found']} klaster pengalaman MDL menjadi abstraksi komposisional."
        })

    promo = distill.get("promotion_candidates") or []
    if promo:
        top = promo[0]
        suggestions.append({
            "slug": "skill_promotion_review",
            "action": "promotion_candidate",
            "cmd": f"Tinjau promosi kandidat skill (reuse={top.get('reuse_count', 2)}x): `{top.get('cue', '')[:60]}` via `aina skill scaffold` jika pola stabil.",
            "description": f"Ditemukan {len(promo)} pola pengalaman dengan reuse tinggi yang layak dipertimbangkan sebagai skill persisten."
        })

    drift = metacog.get("drift") or {}
    if drift.get("calibration_shift") == "drifting" or drift.get("drifted_domains"):
        doms = ", ".join(d.get("domain", "?") for d in (drift.get("drifted_domains") or [])) or "global"
        suggestions.append({
            "slug": "metacog_calibration_drift",
            "action": "calibration_drift_review",
            "cmd": f"Periksa calibration drift domain [{doms}] memakai `aina metacog reflect --hours 24` dan turunkan/sesuaikan kompleksitas atau perbaiki akar gagalnya.",
            "description": f"Deteksi nonstationary calibration drift ({drift.get('calibration_shift')}) pada domain: {doms}."
        })

    kb_probe = comp.get("kb_probe") or {}
    if kb_probe and kb_probe.get("is_clean") is False:
        suggestions.append({
            "slug": "kb_composition_probe",
            "action": "kb_probe_review",
            "cmd": f"Jalankan `aina kb probe` untuk menyelesaikan {kb_probe.get('warnings_count', 1)} peringatan komposisi KB lintas-skala.",
            "description": "Repository Knowledge Base terpasang masih memiliki peringatan adaptasi lintas-skala."
        })

    return suggestions


def _collect_evaluation(args: argparse.Namespace) -> Tuple[Dict[str, Any], Dict[str, Any]]:
    """Helper tunggal mengumpulkan evaluasi harian beserta sinyal komposisional (tanpa duplikasi)."""
    runs = harvest_daily_runs(args.db, limit=args.limit)
    journal_limit = max(args.limit, 15)
    journal = harvest_recent_status_journal(args.journal, limit=journal_limit)
    interests = harvest_recent_interests(getattr(args, "interest_journal", DEFAULT_INTEREST_JOURNAL_PATH), limit=10)
    weather = fetch_pontianak_weather()
    comp = harvest_compositional_health(args.db)
    res = evaluate_daily_experience(runs, journal, weather, compositional_health=comp, interests=interests)
    return res, weather


def _print_compositional_health_lines(comp: Optional[Dict[str, Any]]) -> None:
    if not comp:
        return
    metacog = comp.get("metacog")
    kb_probe = comp.get("kb_probe")
    print("-" * 68)
    print("🧬 Koherensi Komposisional & Kalibrasi Metakognisi (Fase 24-28):")
    if metacog:
        cal = metacog.get("calibration") or {}
        drift = metacog.get("drift") or {}
        distill = metacog.get("distillation") or {}
        print(
            f"   • Kalibrasi Brier : {cal.get('mean_brier_score', 0.0):.4f} "
            f"(BSS: {cal.get('brier_skill_score', 0.0):.4f}, Selesai: {cal.get('resolved_predictions', 0)})"
        )
        print(
            f"   • Drift 24 Jam    : {drift.get('calibration_shift', 'unknown')} "
            f"({drift.get('recent_resolved', 0)} prediksi, fail={drift.get('recent_failure_rate', 0.0) * 100:.1f}%)"
        )
        print(
            f"   • Experience MDL  : {distill.get('total_active_before', 0)} aktif | "
            f"{distill.get('clusters_found', 0)} klaster | {len(distill.get('promotion_candidates') or [])} kandidat promosi"
        )
    else:
        print("   • Metakognisi CLI : (binary `aina` tidak tersedia di PATH; dilewati)")
    if kb_probe:
        status_str = "BERSIH" if kb_probe.get("is_clean") else f"PERINGATAN ({kb_probe.get('warnings_count', 0)})"
        print(f"   • KB Probe        : {status_str} ({kb_probe.get('skills_checked', 0)} skill diperiksa)")


def cmd_inspect(args: argparse.Namespace) -> None:
    """Menampilkan ringkasan apa yang telah dikerjakan Aina hari ini."""
    runs = harvest_daily_runs(args.db, limit=args.limit)
    journal = harvest_recent_status_journal(args.journal, limit=args.limit)
    audits = harvest_chat_audits(args.db, limit=args.limit)
    weather = fetch_pontianak_weather()
    comp = harvest_compositional_health(args.db)

    if args.json:
        print(json.dumps({
            "weather": weather,
            "scheduled_runs_today": runs,
            "recent_status_journal": journal,
            "chat_audits_today": audits,
            "compositional_health": comp,
        }, indent=2, ensure_ascii=False))
        return

    print("=" * 68)
    print("🌅 RINGKASAN AKTIVITAS HARIAN AINA (EMPIRICAL INSPECTION)")
    print("=" * 68)
    print(f"📍 Lokasi & Cuaca: {weather['summary']}")
    print(f"⏰ Waktu Sekarang: {get_wib_now().strftime('%A, %d %B %Y - %H:%M:%S WIB')}")
    print("-" * 68)

    print(f"📋 Tugas Terjadwal Berjalan Hari Ini ({len(runs)} eksekusi):")
    if not runs:
        print("   (Belum ada eksekusi tugas terjadwal tercatat hari ini)")
    else:
        for r in runs:
            icon = "✅" if r["status"] == "success" else "❌"
            print(f"   {icon} [{r['time_str']}] {r['title']} ({r['duration_secs']:.1f}s)")
            if r["error"]:
                print(f"      ⚠️ Error: {r['error']}")
                matching = find_matching_experience(r["error"][:30], args.db) or find_matching_experience(r["title"], args.db)
                if matching:
                    print(f"      💡 Solusi Teruji (Experience Library): \"{matching['lesson']}\"")
                else:
                    print(f"      👉 Rekomendasi: diagnosa error `{r['error'][:40]}`, lalu jalankan `aina experience add --cue \"{r['title']} error: {r['error'][:40]}\" --lesson \"ISI_SOLUSI_NYATA\" --evidence \"Run {r['id']}\"`")
            elif r["output_preview"]:
                print(f"      💬 Output: {r['output_preview']}")

    print("-" * 68)
    exps = harvest_experience_records(args.db, limit=3)
    print(f"🧠 Perpustakaan Pengalaman Teknis Terkini ({len(exps)} entri teruji):")
    if not exps:
        print("   (Belum ada entri pengalaman. Simpan via `aina experience add`)")
    else:
        for e in exps:
            print(f"   • [{e['domain']}] Pemicu: \"{e['cue']}\"")
            print(f"     -> Pelajaran: \"{e['lesson']}\" (Confidence: {e['confidence']:.2f})")

    print("-" * 68)
    print(f"📸 Riwayat Status WhatsApp ({len(journal)} publikasi terakhir):")
    if not journal:
        print("   (Belum ada publikasi status WhatsApp di file jurnal)")
    else:
        for j in journal[-4:]:
            print(f"   • [{j.get('time_str', 'N/A')}] Tema: {j.get('theme', 'N/A')} | Outfit: {j.get('outfit', 'N/A')}")
            print(f"     \"{j.get('caption', '')[:100]}...\"")

    print("-" * 68)
    print(f"💬 Interaksi Chat Terkini ({len(audits)} aksi):")
    if not audits:
        print("   (Nihil aksi chat tercatat hari ini)")
    else:
        for a in audits[-3:]:
            tools = ", ".join(a["tools"]) if a["tools"] else "none"
            print(f"   • [{a['time_str']}] Chat: {a['chat_jid'][:15]}... | Tools: [{tools}] ({a['duration_secs']:.1f}s)")

    _print_compositional_health_lines(comp)
    print("=" * 68)


def cmd_weather(args: argparse.Namespace) -> None:
    """Mengambil kondisi cuaca Pontianak terkini."""
    w = fetch_pontianak_weather()
    if args.json:
        print(json.dumps(w, indent=2, ensure_ascii=False))
    else:
        print(f"🌤️ Cuaca Faktual Pontianak: {w['summary']}")
        print(f"   Suhu: {w['temperature_c']}°C | Kelembapan: {w['humidity_pct']}% | Curah Hujan: {w['precipitation_mm']}mm")
        print(f"   Status Hujan: {'Ya (Gerimis/Hujan)' if w['is_rainy'] else 'Tidak (Kering/Cerah/Berawan)'}")


def cmd_evaluate(args: argparse.Namespace) -> None:
    """Mengevaluasi pengalaman hari ini dan menghitung tingkat kebosanan & variasi."""
    res, weather = _collect_evaluation(args)
    if args.json:
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return

    perf = res["performance"]
    nov = res["novelty"]
    recs = res["recommendations"]

    print("=" * 68)
    print("🧠 EVALUASI REFLEKSI DIRI & VARIASI RUTINITAS AINA")
    print("=" * 68)
    print(f"📅 Waktu Evaluasi: {res['timestamp_wib']}")
    print(f"🌤️ Kondisi Cuaca : {weather['summary']}")
    print("-" * 68)
    print("📊 Kinerja Pelaksanaan Tugas:")
    print(f"   • Total Run Hari Ini: {perf['total_runs_today']}")
    print(f"   • Berhasil          : {perf['success_runs']}")
    print(f"   • Gagal/Kendala     : {perf['failed_runs']}")
    print("-" * 68)
    print("🎨 Analisis Variasi & Deteksi Kebosanan:")
    print(f"   • Skor Kebosanan    : {nov['boredom_score']} (0.0=Segar, 1.0=Jenuh)")
    print(f"   • Status Kejenuhan  : {'⚠️ PERLU VARIASI BARU' if nov['is_stagnant'] else '✅ Variasi Masih Terjaga'}")
    print(f"   • Tema Terakhir     : {', '.join(nov['recent_themes']) if nov['recent_themes'] else '-'}")
    print(f"   • Busana Terakhir   : {', '.join(nov['recent_outfits']) if nov['recent_outfits'] else '-'}")
    if nov.get("avoid_terms"):
        print(f"   • Cooldown (Hindari): {', '.join(nov['avoid_terms'])}")
    print("-" * 68)
    print("💡 Rekomendasi Adaptasi Harmonis:")
    if recs.get("food_pagi"):
        print(f"   🌅 Pagi             : {recs['food_pagi']['name']}")
    if recs.get("food_siang"):
        print(f"   ☀️ Siang (Segar)    : {recs['food_siang']['name']}")
    print(f"   🍲 Sore / Senja     : {recs['food']['name']}")
    print(f"      \"{recs['food']['desc']}\"")
    if recs.get("drink_malam"):
        print(f"   🌙 Minuman Malam    : {recs['drink_malam']['name']}")
    print(f"   🚶 Destinasi Santai : {recs['destination']['name']}")
    print(f"      \"{recs['destination']['desc']}\"")
    print(f"   👗 Pilihan Busana   : `{recs['outfit']['preset']}`")
    print(f"      Alasan: {recs['outfit']['reason']}")
    if recs.get("fresh_interest"):
        print(f"   ✨ Inspirasi Segar  : {recs['fresh_interest'].get('title', '-')}")
    _print_compositional_health_lines(res.get("compositional_health"))
    print("=" * 68)


def cmd_suggest(args: argparse.Namespace) -> None:
    """Menyusun saran modifikasi perintah aktivitas CLI yang siap dieksekusi."""
    res, weather = _collect_evaluation(args)
    suggestions = generate_adaptation_suggestions(res, weather)

    if args.json:
        print(json.dumps({
            "evaluation": res,
            "suggestions": suggestions
        }, indent=2, ensure_ascii=False))
        return

    print("=" * 68)
    print("🛠️ SARAN MODIFIKASI AKTIVITAS OTONOM (SELF-ADAPTATION)")
    print("=" * 68)
    print(f"Refleksi hari ini menghasilkan {len(suggestions)} rekomendasi adaptasi:")
    print("-" * 68)
    for i, s in enumerate(suggestions, 1):
        print(f"[{i}] Target Aktivitas: `{s['slug']}`")
        print(f"    Tujuan: {s['description']}")
        print(f"    Perintah CLI Siap Eksekusi:")
        print(f"    👉  {s['cmd']}")
        print()
    if res.get("web_search_prompts"):
        print("-" * 68)
        print("🌐 REKOMENDASI RISET WEB TERARAH (GATED NOVELTY WEB SEARCH):")
        print("Gunakan tool `search_web` untuk verifikasi fakta riil dan bumbu sensorik baru:")
        for i, wp in enumerate(res["web_search_prompts"], 1):
            print(f"   [{i}] Topik : {wp['topic']}")
            print(f"       Query : search_web: \"{wp['query']}\"")
            print(f"       Alasan: {wp['reason']}")

    print("=" * 68)
    print("💡 Petunjuk: Anda dapat menyalin perintah di atas atau menjalankan:")
    print("   python3 skills/activity-reflection/scripts/reflect.py adapt --apply")
    print("=" * 68)


def cmd_adapt(args: argparse.Namespace) -> None:
    """Mengeksekusi penyesuaian aktivitas CLI secara aman (advisory tidak dieksekusi ke shell)."""
    res, weather = _collect_evaluation(args)
    suggestions = generate_adaptation_suggestions(res, weather)

    if not suggestions:
        print("Tidak ada aktivitas yang memerlukan adaptasi saat ini. Rutinitas berjalan optimal.")
        return

    print(f"Ditemukan {len(suggestions)} saran adaptasi aktivitas.")
    for s in suggestions:
        cmd = s["cmd"]
        action = s.get("action", "")
        if action not in EXECUTABLE_ADAPT_ACTIONS:
            print(f"\n[Panduan Diagnosa Agent ({action})]: {cmd}")
            continue
        print(f"\n[Menjalankan]: {cmd}")
        if args.apply:
            try:
                argv = shlex.split(cmd)
                ret = subprocess.run(argv, shell=False, capture_output=True, text=True)
                if ret.returncode == 0:
                    print(f"✅ Sukses: {ret.stdout.strip()}")
                else:
                    print(f"⚠️ Gagal (exit {ret.returncode}): {ret.stderr.strip()}")
            except Exception as e:
                print(f"❌ Error eksekusi: {e}")
        else:
            print("   (Dry-Run: gunakan flag `--apply` untuk mengeksekusi langsung ke sistem)")



def cmd_search_queries(args: argparse.Namespace) -> None:
    """Menampilkan query riset web yang direkomendasikan berdasarkan kondisi saat ini."""
    res, _weather = _collect_evaluation(args)
    prompts = res.get("web_search_prompts", [])

    if args.json:
        print(json.dumps(prompts, indent=2, ensure_ascii=False))
        return

    print("=" * 68)
    print("🌐 FORMULASI RISET WEB TERARAH (GATED WEB SEARCH QUERIES)")
    print("=" * 68)
    for i, p in enumerate(prompts, 1):
        print(f"[{i}] Topik  : {p['topic']}")
        print(f"    Query  : search_web: \"{p['query']}\"")
        print(f"    Alasan : {p['reason']}")
        print()
    print("=" * 68)


def cmd_experience(args: argparse.Namespace) -> None:
    """Bridge ke Experience Library (Harness² Paradigm): memantau pelajaran teknis teruji."""
    exps = harvest_experience_records(args.db, limit=args.limit)
    if args.json:
        print(json.dumps(exps, indent=2, ensure_ascii=False))
        return

    print("=" * 68)
    print("🧠 BRIDGE: EXPERIENCE LIBRARY AINA (HARNESS² PARADIGM)")
    print("=" * 68)
    if not exps:
        print("Belum ada pelajaran teknis teruji di perpustakaan pengalaman.")
        print("Tambahkan dengan perintah: aina experience add --cue ... --lesson ... --evidence ...")
    else:
        print(f"Ditemukan {len(exps)} entri pelajaran teruji tersimpan:\n")
        for i, e in enumerate(exps, 1):
            print(f"[{i}] ID: `{e['id']}` (Domain: `{e['domain']}` | Confidence: {e['confidence']:.2f})")
            print(f"    🎯 Pemicu   : \"{e['cue']}\"")
            print(f"    💡 Pelajaran : \"{e['lesson']}\"")
            print(f"    🔬 Bukti     : \"{e['evidence']}\"")
            print()
    print("=" * 68)


def main():
    parent_parser = argparse.ArgumentParser(add_help=False)
    parent_parser.add_argument("--db", default=DEFAULT_DB_PATH, help="Path ke database SQLite aina.db")
    parent_parser.add_argument("--journal", default=DEFAULT_JOURNAL_PATH, help="Path ke status_journal.jsonl")
    parent_parser.add_argument("--interest-journal", default=DEFAULT_INTEREST_JOURNAL_PATH, help="Path ke interest_journal.jsonl")
    parent_parser.add_argument("--limit", type=int, default=12, help="Jumlah baris riwayat yang dibaca")
    parent_parser.add_argument("--json", action="store_true", help="Output dalam format JSON murni")

    parser = argparse.ArgumentParser(
        description="Aina Autonomous Activity Reflection & Self-Adaptation Engine",
        parents=[parent_parser]
    )

    subparsers = parser.add_subparsers(dest="subcommand", required=True)

    # Subcommand: inspect
    p_inspect = subparsers.add_parser("inspect", parents=[parent_parser], help="Ringkasan apa yang telah dikerjakan hari ini")
    p_inspect.set_defaults(func=cmd_inspect)

    # Subcommand: weather
    p_weather = subparsers.add_parser("weather", parents=[parent_parser], help="Cek cuaca faktual Pontianak secara real-time")
    p_weather.set_defaults(func=cmd_weather)

    # Subcommand: evaluate
    p_eval = subparsers.add_parser("evaluate", parents=[parent_parser], help="Evaluasi kebosanan, variasi, dan rekomendasi harmonis")
    p_eval.set_defaults(func=cmd_evaluate)

    # Subcommand: suggest
    p_sugg = subparsers.add_parser("suggest", parents=[parent_parser], help="Saran modifikasi perintah aktivitas CLI yang siap pakai")
    p_sugg.set_defaults(func=cmd_suggest)

    # Subcommand: search-queries
    p_search = subparsers.add_parser("search-queries", parents=[parent_parser], help="Rekomendasi query pencarian web terarah")
    p_search.set_defaults(func=cmd_search_queries)

    # Subcommand: experience (Bridge ke Harness² Experience Library)
    p_exp = subparsers.add_parser("experience", parents=[parent_parser], help="Pantau pelajaran teknis teruji dari Experience Library")
    p_exp.set_defaults(func=cmd_experience)

    # Subcommand: adapt
    p_adapt = subparsers.add_parser("adapt", parents=[parent_parser], help="Terapkan adaptasi aktivitas ke scheduler dan database")
    p_adapt.add_argument("--apply", action="store_true", help="Eksekusi perubahan secara nyata (bukan dry-run)")
    p_adapt.set_defaults(func=cmd_adapt)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()

# IQ Bill — Billing ISP / RT-RW Net & Manajemen PPPoE MikroTik (Laravel for Rust)

**IQ Bill** adalah aplikasi full-stack manajemen billing ISP / RT-RW Net, orkestrasi multi-router **MikroTik (RouterOS v6 & v7)**, pembayaran otomatis **QRIS (Sumopod)**, notifikasi & broadcast **WhatsApp (Go-WhatsApp / GOWA v7 & v8+)**, serta **Customer Self-Service Portal** yang dibangun di atas **[Laravel for Rust](https://laravel.com/rust/docs)** (`Axum` + `Tokio`) dan **Inertia v3 + React + TypeScript + Tailwind CSS v4**.

Seluruh aplikasi dikompilasi menjadi **satu binary native Rust** yang ringan, aman, konkuren tinggi, dengan migrasi database terintegrasi dan enkripsi kredensial *at-rest*.

---

## Daftar Isi

1. [Fitur Utama](#fitur-utama)
2. [Tech Stack & Struktur Proyek](#tech-stack--struktur-proyek)
3. [Prasyarat Sistem](#prasyarat-sistem)
4. [Instalasi Cepat di Linux (Easy Install Interaktif `iqbill.sh`)](#instalasi-cepat-di-linux-easy-install-interaktif-iqbillsh)
5. [Deployment Menggunakan Docker & Docker Compose](#deployment-menggunakan-docker--docker-compose)
6. [Instalasi & Menjalankan di Lokal (Development)](#instalasi--menjalankan-di-lokal-development)
7. [Daftar Perintah CLI (`laravel` / Binary)](#daftar-perintah-cli-laravel--binary)
8. [Panduan Lengkap Deployment Bare-Metal / Systemd](#panduan-lengkap-deployment-production)
   - [1. Build Binary Release & Aset Frontend](#1-build-binary-release--aset-frontend)
   - [2. Struktur Direktori di Server Produksi](#2-struktur-direktori-di-server-produksi)
   - [3. Konfigurasi `.env` Production](#3-konfigurasi-env-production)
   - [4. Menggunakan PostgreSQL / MySQL (Opsional)](#4-menggunakan-postgresql--mysql-opsional)
   - [5. Migrasi, Seeding & Sinkronisasi Awal](#5-migrasi-seeding--sinkronisasi-awal)
   - [6. Menjalankan Service dengan Systemd (Linux)](#6-menjalankan-service-dengan-systemd-linux)
   - [7. Reverse Proxy (Nginx / Caddy) & Cloudflare Tunnel](#7-reverse-proxy-nginx--caddy--cloudflare-tunnel)
   - [8. Menjalankan Go-WhatsApp (GOWA v8+)](#8-menjalankan-go-whatsapp-gowa-v8)
   - [9. Konfigurasi Webhook Sumopod QRIS](#9-konfigurasi-webhook-sumopod-qris)
   - [10. Prosedur Update Release & Backup/Restore (`.iqb`)](#10-prosedur-update-release--backuprestore-iqb)
9. [Keamanan & Checklist Sebelum Push ke GitHub](#keamanan--checklist-sebelum-push-ke-github)
10. [Pengujian & Kualitas Kode](#pengujian--kualitas-kode)

---

## Fitur Utama

### 1. Operasional Pelanggan & Paket Layanan
- **Onboarding Pelanggan Terpadu:** Registrasi identitas pelanggan, koordinat GPS / Google Maps pin, pembuatan akun Portal Pelanggan otomatis, provisioning langganan PPPoE, dan pilihan pembayaran awal (**Online QRIS** otomatis kirim link pembayaran via WhatsApp, atau **Cash Instant Active**).
- **Manajemen Paket & Burst Limit MikroTik:** Kalkulator otomatis MikroTik Burst Limit (`rate-limit` UL/DL lengkap dengan *Limit-At*, *Threshold*, *Burst Time*, dan *Priority*) serta pembatasan paket per router (*multi-router assignment*).
- **Bulk Active Period Adjustment:** Perpanjang atau kurangi masa aktif pelanggan aktif secara massal maupun individual lengkap dengan pencatatan *Audit Log* dan *Auto-Restore* pelanggan terisolir.
- **Import & Export Excel (`.xlsx`):** Ekspor data pelanggan, unduh template `.xlsx`, dan impor massal dengan sanitasi otomatis terhadap *Spreadsheet Formula Injection*.
- **Quick Customer Search (`Ctrl+K`):** Command palette global untuk mencari ID pelanggan (`IQ-...`), nama, nomor WhatsApp, username PPPoE, atau IP statik secara instan.

### 2. Multi-Router MikroTik (RouterOS v7 REST API & v6 Binary API)
- **Sinkronisasi Satu Arah (DB → MikroTik):** Otomatis membuat/memperbarui **PPPoE Profile** sesuai `rate-limit` paket sebelum membuat/memperbarui **PPPoE Secret** (password, profile, IP statik, status, komentar).
- **Isolir & Rekonsiliasi Otomatis:** Penjadwalan isolir otomatis pada `23:59 WIB` untuk tagihan jatuh tempo, antrean rekonsiliasi otomatis setiap 2 menit apabila router sempat offline, dan instalasi rule firewall isolir satu klik.
- **PPPoE Manager & Live Traffic Monitor:** Pantau sesi PPPoE aktif, putuskan sesi (*disconnect*), kelola secret & profile langsung di router, serta grafik/angka trafik *real-time* (`Rx`/`Tx` Mbps polling 3 detik).
- **Pencatatan Pemakaian Bandwidth & Backup `.rsc`:** Sinkronisasi pemakaian kuota harian per pelanggan setiap 5 menit dan ekspor konfigurasi `.rsc` MikroTik yang disimpan terenkripsi *at-rest*.

### 3. Billing, Sumopod QRIS & Laporan Keuangan
- **Smart Payment Link (`/bayar/{public_token}`):** Pelanggan dapat membuka link pembayaran dari WhatsApp dan langsung melihat QRIS tanpa harus login ke portal.
- **Sumopod Managed QRIS:** Mendukung mode **Sandbox** & **Live**, skema biaya *Merchant* maupun *Customer / Pass-Through Fee*, hitung mundur kedaluwarsa QR, polling status otomatis, dan verifikasi webhook **Svix HMAC-SHA256** atau `X-Webhook-Token` secara *idempotent*.
- **Pembayaran Kasir Tunai (`Receive Cash`):** Pelunasan tunai satu klik dari halaman Invoice, Subscriptions, atau detail Pelanggan dengan perpanjangan siklus otomatis.
- **Laporan Keuangan & Ekspor `.xlsx`:** Agregasi *Gross Revenue*, *Gateway Fees*, *Net Revenue*, rincian per kanal pembayaran, dan ekspor laporan Excel berdasarkan rentang tanggal.

### 4. Go-WhatsApp Multidevice (GOWA v7 & v8+)
- **Manajemen Device Terintegrasi:** Auto-registrasi slot device pada GOWA v8+, tautkan nomor WhatsApp langsung dari dashboard melalui **Scan QR Code** (diproses aman melalui proxy backend) atau **8-Digit Pairing Code**.
- **Template Pesan & Live WhatsApp Bubble Preview:** Kustomisasi template tagihan terbit, pengingat `H-7` / `H-3` / `H-1`, bukti pembayaran, isolir, pemulihan layanan, dan update tiket dengan variabel dinamis (`{customer_name}`, `{package}`, `{amount}`, `{payment_link}`, dll.).
- **Bulk WhatsApp Broadcast:** Pengiriman pengumuman massal berdasarkan segmen pelanggan, router, paket, atau checklist manual disertai log pengiriman per penerima.

### 5. Portal Mandiri Pelanggan & Tiket Bantuan
- **Customer Portal (`/portal/dashboard`):** Ringkasan status langganan, total pemakaian data bulan berjalan, daftar & cetak invoice resmi, pembayaran QRIS interaktif, pengaturan email/password, dan pengajuan tiket gangguan teknis.
- **Helpdesk & Trouble Ticket:** Klaim tiket oleh teknisi NOC, diskusi dua arah dengan pelanggan, catatan internal (*internal notes* tersembunyi dari pelanggan), serta notifikasi perubahan status tiket via WhatsApp.

### 6. Keamanan, Monitoring & Backup Sistem (`.iqb`)
- **Role-Based Access Control (RBAC):** `Super Admin`, `Finance`, `NOC`, dan `Customer`, dilengkapi kewajiban ganti password awal (*First-Deployment Force Password Change*) untuk Super Admin.
- **Enkripsi Kredensial *At-Rest*:** Password router MikroTik, API key & signing secret Sumopod, password/token GOWA, token Bot Telegram, API key Google Maps, dan isi backup `.rsc` disimpan terenkripsi menggunakan `APP_KEY`.
- **Encrypted System Backup (`.iqb`):** Backup penuh database + konfigurasi terkompresi & terenkripsi autentik dengan verifikasi checksum SHA-256, jadwal backup otomatis harian/mingguan/bulanan, retensi lokal, dan pengiriman arsip `.iqb` otomatis ke Bot Telegram Admin.
- **System Health & Observability:** Pantauan heartbeat Scheduler & Queue Worker, status konektivitas router/gateway, serta endpoint health check `/up` dan `/api/health`.

---

## Tech Stack & Struktur Proyek

| Lapisan | Teknologi |
| --- | --- |
| **Backend** | Rust `1.99+` (Edition 2024), `laravel-rust 0.3`, Axum, Tokio |
| **Database** | SQLite (default, siap pakai), mendukung PostgreSQL & MySQL |
| **Frontend** | Inertia.js v3, React 19, TypeScript 5, Tailwind CSS v4, Vite Plus (`vp`) |
| **Spreadsheet** | `rust_xlsxwriter` (ekspor `.xlsx`) & `calamine` / `csv` (impor `.xlsx`/`.csv`) |
| **Kriptografi** | Enkripsi `APP_KEY` Laravel, HMAC-SHA256 (`hmac`, `sha2`), perbandingan waktu konstan (`subtle`) |

```text
.
├── Cargo.toml                 # Dependensi & konfigurasi crate Rust
├── Dockerfile                 # Multi-stage Docker build (Node Vite Plus + Rust release + Debian slim)
├── docker-compose.yml         # Stack produksi Docker (app, queue, scheduler, gowa)
├── .dockerignore              # Pengecualian file sensitif & artefak lokal dari Docker build context
├── docker/
│   └── entrypoint.sh          # Entrypoint multi-role container (app, queue, scheduler)
├── iqbill.sh                  # Easy Installer & Operations Manager Linux interaktif
├── package.json               # Dependensi frontend & skrip Vite Plus
├── vite.config.ts             # Konfigurasi bundler, linter, formatter Vite Plus
├── .env.example               # Template konfigurasi environment (tersamarkan)
├── database/
│   ├── migrations/            # Migrasi SQL berurutan (users, billing, mikrotik, wa, backups)
│   └── seeders/mod.rs         # Seeder awal (CompanySetting, Super Admin, Paket, Template WA)
├── public/                    # Aset statik publik (logo, favicon, hasil build di public/build/)
├── resources/
│   ├── css/app.css            # Styling global Tailwind CSS v4 & form base
│   ├── views/app.html         # Root HTML template Inertia
│   └── js/
│       ├── components/        # Komponen bersama (Modal, QuickSearchFab, Pagination, QrCodeSvg, dll.)
│       ├── layouts/           # AppLayout (Sidebar navigasi, header status, toast)
│       └── pages/             # Halaman Inertia React (Admin/*, Portal/*, Auth/*, Public/*)
├── src/
│   ├── app.rs                 # Bootstrap aplikasi, auth, routing, trusted proxies & middleware
│   ├── main.rs                # Entrypoint binary aplikasi
│   ├── actions/               # Domain actions (billing, onboarding, ekspor/impor spreadsheet)
│   ├── console/               # Custom CLI commands & jadwal tugas otomatis (scheduler)
│   ├── http/
│   │   ├── handlers/          # HTTP request handlers (admin, portal, auth, public_payments, api)
│   │   └── middleware/        # RBAC role guard, force password change, security headers, Inertia
│   ├── jobs/                  # Background queued jobs (MikroTik, WhatsApp, Telegram, Heartbeat)
│   ├── models/                # Model database, relasi, enkripsi kolom, dan factory pengujian
│   ├── routes/                # Definisi route (web.rs, api.rs, channels.rs)
│   └── services/              # Klien integrasi (MikroTik ROS6/7, Sumopod, GOWA, Telegram, Backup, Health)
└── tests/                     # Integration & feature test suite (#[laravel::test])
```

---

## Prasyarat Sistem

- **Rust** `1.99` atau lebih baru (instal via [rustup.rs](https://rustup.rs/), jalankan `rustup update`)
- **Node.js** `20 LTS` / `22 LTS` atau lebih baru beserta `npm`
- **Git**
- *(Opsional tapi disarankan)* **Laravel CLI** untuk Rust:
  - **Linux / macOS:**
    ```bash
    curl -fsSL https://laravel.com/rust/install.sh | sh
    ```
  - **Windows (PowerShell):**
    ```powershell
    irm https://laravel.com/rust/install.ps1 | iex
    ```
  *(Jika `laravel` CLI tidak diinstal, seluruh perintah `laravel <cmd>` di bawah dapat dijalankan menggunakan `cargo run -- <cmd>` pada tahap development atau `./iqbil-rust <cmd>` pada binary produksi).*

---

## Instalasi Cepat di Linux (Easy Install Interaktif `iqbill.sh`)

Cara termudah untuk men-deploy **IQ Bill (Laravel for Rust)** di VPS / Server Linux (**Ubuntu, Debian, CentOS, RHEL, Rocky Linux, AlmaLinux, Fedora** — `amd64` & `arm64`) adalah menggunakan skrip interaktif [`iqbill.sh`](iqbill.sh).

### Fitur Utama `iqbill.sh`
- **Live Status Panel:** Langsung menampilkan status aplikasi (`● ACTIVE` / `◐ PARTIAL` / `○ INACTIVE`), status Docker, port HTTP & Go-WhatsApp yang sedang digunakan, URL aplikasi, hasil probe healthcheck `/up`, dan status 4 container (`app`, `queue`, `scheduler`, `gowa`).
- **Auto-Install Dependensi & Docker Engine:** Otomatis mendeteksi distro OS, menginstal paket prasyarat (`curl`, `git`, `openssl`, `iproute2`, dll.), serta memasang **Docker Engine, Buildx, & Docker Compose v2** resmi jika belum terpasang.
- **Custom Port & Cek Bentrok Port:** Bebas memilih custom port HTTP web (`APP_PORT`) dan port loopback Go-WhatsApp (`GOWA_HOST_PORT`), lengkap dengan deteksi port terpakai dan opsi **Change Custom Port** kapan saja tanpa rebuild image.
- **Auto-Generate Secret Aman:** Menghasilkan `APP_KEY` unik (`base64:...`), password awal Super Admin, dan password Basic Auth Go-WhatsApp secara acak kriptografis (`chmod 600 .env`).
- **Multi-Instance Terisolasi:** Dapat menjalankan beberapa instance IQ Bill di satu server (misalnya `iqbill_cabang1`, `iqbill_cabang2`) dengan container, volume, cookie, dan port terpisah.
- **Manajemen Operasional Lengkap:** Start, stop, restart, update & rebuild (`git pull`), streaming logs per service, sinkronisasi GOWA, hot backup SQLite + `.iqb`, hingga uninstaller aman dengan backup otomatis sebelum menghapus volume.

### Menjalankan Menu Interaktif
```bash
git clone https://github.com/nasrulmufid/iqbill-rust.git /opt/iqbill
cd /opt/iqbill
chmod +x iqbill.sh
sudo bash iqbill.sh
```

Atau jalankan langsung menggunakan subcommand CLI:

```bash
# 1. Install otomatis (cek OS -> install dependensi & Docker -> custom port -> build & deploy)
sudo bash iqbill.sh install

# Install dengan custom port langsung
sudo bash iqbill.sh install --port 8090 --gowa-port 3001

# Install instance ke-2 di server yang sama (multi-instance)
sudo bash iqbill.sh install --instance iqbill_cabang2 --dir /opt/iqbill_cabang2 --port 8091 --gowa-port 3002

# 2. Cek apakah aplikasi aktif, berjalan di port berapa, dan status container
sudo bash iqbill.sh status

# 3. Ganti custom port kapan saja (otomatis update .env & recreate container)
sudo bash iqbill.sh port
# atau langsung:
sudo bash iqbill.sh port --port 9000 --gowa-port 3005

# 4. Kontrol lifecycle, update, log, sinkronisasi GOWA & backup
sudo bash iqbill.sh start
sudo bash iqbill.sh stop
sudo bash iqbill.sh restart
sudo bash iqbill.sh update
sudo bash iqbill.sh logs app        # app | queue | scheduler | gowa (atau kosong untuk semua)
sudo bash iqbill.sh gowa-sync
sudo bash iqbill.sh backup
sudo bash iqbill.sh list

# 5. Uninstall aman (interaktif dengan opsi backup SQLite & hapus volume/image/direktori)
sudo bash iqbill.sh uninstall
```

---

## Deployment Menggunakan Docker & Docker Compose

Jika Anda ingin mengelola stack Docker secara manual tanpa `iqbill.sh`, proyek ini telah dilengkapi [`Dockerfile`](Dockerfile) (multi-stage build: Node 22 Vite Plus → Rust release → Debian Bookworm slim non-root) dan [`docker-compose.yml`](docker-compose.yml).

### Arsitektur Container (5 Service Produksi)

| Service | Peran | Port | Volume |
| --- | --- | --- | --- |
| **`mysql`** | Database MySQL 8.4 LTS (`utf8mb4`, private network `app_net`) | Internal (`3306`) | `mysql_data:/var/lib/mysql` |
| **`app`** | HTTP Server Axum/Tokio + Aset Statik + Auto-Migrate & Seed | `${APP_HOST_BIND:-0.0.0.0}:${APP_PORT:-8080}:8000` | `app_storage:/app/storage/app` |
| **`queue`** | Queue Worker background (MikroTik, WhatsApp, Telegram) | Internal | `app_storage:/app/storage/app` |
| **`scheduler`** | Task Scheduler otomatis (Invoice, Reminder, Isolir, Backup) | Internal | `app_storage:/app/storage/app` |
| **`gowa`** | Go-WhatsApp Web Multidevice (`v8+`) | `127.0.0.1:${GOWA_HOST_PORT:-3000}:3000` | `gowa_storages`, `gowa_statics` |

> Binary Rust melayani HTTP dan aset produksi secara native di port `8000`, terhubung ke container **`mysql:8.4`** di jaringan internal Docker (`app_net`), dan file backup/unggah disimpan di volume `app_storage`.

### Langkah Instalasi Manual Docker Compose

1. **Salin `.env.example` menjadi `.env` dan isi nilai wajib:**
   ```bash
   cp .env.example .env
   chmod 600 .env
   ```

   Pastikan variabel berikut sudah diatur pada `.env`:
   ```dotenv
   COMPOSE_PROJECT_NAME=iqbill
   APP_ENV=production
   APP_DEBUG=false
   APP_KEY=base64:ISI_HASIL_OPENSSL_RAND_BASE64_32
   # Wajib sesuai domain atau http://<IP_PUBLIC>:8080 yang dibuka di browser
   APP_URL=http://203.0.113.10:8080
   # Opsional: daftar host tambahan (pisah koma, mis. 203.0.113.10,billing.isp.id,*.isp.id atau *)
   APP_TRUSTED_HOSTS=

   # Custom port host (ubah sesuai kebutuhan, contoh 8080 atau 9000)
   APP_HOST_BIND=0.0.0.0
   APP_PORT=8080

   # Database MySQL 8.4 (bundled container di docker-compose.yml)
   MYSQL_IMAGE=mysql:8.4
   DB_CONNECTION=mysql
   DB_HOST=mysql
   DB_PORT=3306
   DB_DATABASE=iqbill
   DB_USERNAME=iqbill
   DB_PASSWORD=GantiPasswordDbKuat123
   DB_ROOT_PASSWORD=GantiPasswordRootDbKuat123
   DATABASE_URL=mysql://iqbill:GantiPasswordDbKuat123@mysql:3306/iqbill

   # Super Admin awal (wajib ganti password saat login pertama)
   ADMIN_EMAIL=admin@domain-isp-anda.id
   ADMIN_PASSWORD=GantiPasswordAwalKuat123!
   ADMIN_REQUIRE_PASSWORD_CHANGE=true

   # Go-WhatsApp internal Docker network
   GOWA_API_URL=http://gowa:3000
   GOWA_BASIC_AUTH_USER=iqbill
   GOWA_BASIC_AUTH_PASSWORD=GantiPasswordGowaKuat123!
   GOWA_DEVICE_ID=iqbill
   GOWA_HOST_BIND=127.0.0.1
   GOWA_HOST_PORT=3000
   ```

   Generate `APP_KEY` cepat di Linux:
   ```bash
   echo "base64:$(openssl rand -base64 32)"
   ```

2. **Build & jalankan seluruh container:**
   ```bash
   docker compose pull mysql gowa
   docker compose build app
   docker compose up -d
   ```

3. **Verifikasi status & healthcheck:**
   ```bash
   docker compose ps
   curl -fsS http://127.0.0.1:${APP_PORT:-8080}/up
   docker compose logs -f app
   ```

4. **Mengubah Custom Port di Docker Compose:**
   Ubah `APP_PORT` (dan/atau `APP_HOST_BIND`, `APP_URL`, `APP_TRUSTED_HOSTS`, `GOWA_HOST_PORT`) pada `.env`, lalu terapkan tanpa perlu build ulang:
   ```bash
   docker compose up -d --force-recreate app gowa
   ```

5. **Update & Rebuild ke Versi Terbaru:**
   ```bash
   git pull --ff-only
   docker compose build app
   docker compose up -d --remove-orphans
   ```
   Migrasi database baru akan dijalankan otomatis oleh `docker/entrypoint.sh` saat container `app` dinyalakan (`AUTO_MIGRATE=true`).

---

## Instalasi & Menjalankan di Lokal (Development)

1. **Salin file konfigurasi `.env`:**
   ```bash
   cp .env.example .env
   ```
   *(Di Windows PowerShell: `Copy-Item .env.example .env`)*

2. **Generate `APP_KEY` enkripsi aplikasi:**
   ```bash
   laravel key:generate
   ```
   *(Atau via Cargo: `cargo run -- key:generate`)*

3. **Instal dependensi frontend:**
   ```bash
   npm install
   ```

4. **Jalankan migrasi database & seeder awal:**
   ```bash
   laravel migrate
   laravel db:seed
   ```
   > Secara default aplikasi menggunakan SQLite di `storage/app/database.sqlite` yang akan dibuat otomatis (`?mode=rwc`). Seeder akan membuat pengaturan awal, contoh paket internet, template pesan WhatsApp, dan akun **Super Admin** awal sesuai variabel `ADMIN_EMAIL` & `ADMIN_PASSWORD` di `.env` (saat pertama kali login, sistem akan meminta Anda mengganti password awal tersebut).

5. **(Opsional) Sinkronisasi konfigurasi Go-WhatsApp dari `.env`:**
   Jika Anda mengisi `GOWA_API_URL`, `GOWA_BASIC_AUTH_USER`, `GOWA_BASIC_AUTH_PASSWORD`, dan `GOWA_DEVICE_ID` di `.env`, jalankan:
   ```bash
   laravel gowa:sync-config --force
   ```

6. **Jalankan server development:**
   ```bash
   laravel dev
   ```
   Perintah `laravel dev` menyalakan web server (`http://127.0.0.1:8000`), queue worker, dan Vite HMR secara bersamaan.

   Jika menjalankan tanpa `laravel` CLI, build aset frontend sekali lalu jalankan Cargo:
   ```bash
   npm run build
   cargo run
   ```

---

## Daftar Perintah CLI (`laravel` / Binary)

Semua perintah berikut dapat dijalankan melalui `laravel <command>`, `cargo run -- <command>`, atau `./iqbil-rust <command>` di server produksi:

| Perintah | Deskripsi |
| --- | --- |
| *(tanpa argumen)* | Menjalankan HTTP server aplikasi (`SERVER_HOST:SERVER_PORT`) |
| `migrate` | Menjalankan migrasi database yang belum diaplikasikan |
| `db:seed` | Mengisi data awal (Company settings, Super Admin, Paket, Template WA) |
| `queue:work` | Menjalankan worker antrean background (MikroTik, WA, Telegram) |
| `schedule:work` | Menjalankan daemon scheduler tugas berkala |
| `schedule:run` | Mengeksekusi tugas terjadwal yang jatuh tempo saat ini (untuk `cron`) |
| `schedule:list` | Menampilkan seluruh jadwal tugas otomatis yang terdaftar |
| `route:list` | Menampilkan seluruh tabel HTTP route aplikasi |
| `gowa:sync-config [--force]` | Menyinkronkan URL & kredensial GOWA dari `.env` ke database terenkripsi |
| `billing:generate-invoices` | Menerbitkan invoice otomatis untuk langganan yang memasuki siklus tagih |
| `billing:send-reminders` | Mengirim pengingat WhatsApp `H-7`, `H-3`, dan `H-1` sebelum jatuh tempo |
| `billing:isolate-overdue` | Mengisolir langganan yang melewati tanggal jatuh tempo / `isolir_day` |
| `billing:sync-pppoe-usage` | Mencatat pemakaian trafik Rx/Tx sesi PPPoE aktif dari semua router |
| `mikrotik:reconcile-pending` | Merekonsiliasi aksi provisioning MikroTik yang masih tertunda (`pending`) |
| `system:auto-backup [--force]` | Menjalankan backup sistem terenkripsi `.iqb` sesuai jadwal (atau paksa dengan `--force`) |

---

## Panduan Lengkap Deployment Production

### 1. Build Binary Release & Aset Frontend

Jalankan proses kompilasi di mesin build atau langsung di server:

```bash
# 1. Instal dependensi frontend bersih & build aset produksi ke public/build/
npm ci
npm run build

# 2. Kompilasi binary Rust mode release (teroptimasi penuh)
cargo build --release
```

Hasil kompilasi binary tunggal berada di:
- **Linux:** `target/release/iqbil-rust`
- **Windows:** `target\release\iqbil-rust.exe`

> **Penting:** Pastikan file `public/hot` **tidak ada** di produksi (`rm -f public/hot`), agar aplikasi selalu menyajikan bundle produksi dari `public/build/`.

---

### 2. Struktur Direktori di Server Produksi

Migrasi SQL sudah tertanam (*embedded*) di dalam binary `iqbil-rust`. Anda hanya perlu menyalin struktur berikut ke server produksi (misalnya `/opt/iqbill`):

```text
/opt/iqbill/
├── iqbil-rust          # Binary dari target/release/iqbil-rust (chmod +x)
├── .env                # File konfigurasi produksi (chmod 600)
├── public/             # Seluruh isi folder public/ termasuk public/build/
├── resources/views/    # Root HTML template Inertia (app.html)
└── storage/
    ├── app/            # Database SQLite (jika pakai SQLite) & file backup .iqb / .rsc
    └── logs/           # Log aplikasi (jika LOG_CHANNEL=daily/stack)
```

Atur kepemilikan dan izin direktori secara ketat (contoh user `iqbill` di Linux):

```bash
sudo useradd --system --home /opt/iqbill --shell /usr/sbin/nologin iqbill
sudo chown -R iqbill:iqbill /opt/iqbill
sudo chmod 750 /opt/iqbill
sudo chmod 600 /opt/iqbill/.env
sudo chmod +x /opt/iqbill/iqbil-rust
```

---

### 3. Konfigurasi `.env` Production

Buat `/opt/iqbill/.env` dari `.env.example` dan pastikan pengaturan produksi berikut diterapkan:

```dotenv
APP_NAME="IQ Bill"
APP_ENV=production
APP_KEY=base64:GENERATE_KUNCI_UNIK_32_BYTE_DISINI
APP_DEBUG=false
APP_URL=https://billing.domain-isp-anda.id

# Bind ke loopback jika berada di balik Nginx/Caddy/Cloudflare Tunnel pada host yang sama,
# atau 0.0.0.0 jika dijalankan di dalam container Docker.
SERVER_HOST=127.0.0.1
SERVER_PORT=8000

LOG_CHANNEL=stderr
LOG_LEVEL=info

# SQLite Produksi (pastikan folder storage/app writable oleh user service)
DB_CONNECTION=sqlite
DATABASE_URL=sqlite:///opt/iqbill/storage/app/database.sqlite?mode=rwc

SESSION_DRIVER=database
SESSION_LIFETIME=120
SESSION_ENCRYPT=true

CACHE_STORE=database
QUEUE_CONNECTION=database
BCRYPT_ROUNDS=12

# Seeder Super Admin Awal (ganti sebelum menjalankan db:seed pertama kali)
ADMIN_EMAIL=admin@domain-isp-anda.id
ADMIN_PASSWORD=GantiDenganPasswordAwalYangKuat123!
ADMIN_REQUIRE_PASSWORD_CHANGE=true

# Go-WhatsApp (GOWA)
GOWA_API_URL=http://127.0.0.1:3000
GOWA_BASIC_AUTH_USER=gowa_admin
GOWA_BASIC_AUTH_PASSWORD=GantiDenganPasswordGowaYangKuat!
GOWA_DEVICE_ID=iqbill
```

Generate `APP_KEY` unik di server produksi:
```bash
/opt/iqbill/iqbil-rust key:generate
```

> **Peringatan Keamanan:**
> - **Wajib** set `APP_ENV=production` dan `APP_DEBUG=false`. Jika `APP_DEBUG=true`, halaman error akan menampilkan detail internal request.
> - Simpan salinan `APP_KEY` Anda di password manager. `APP_KEY` digunakan untuk mengenkripsi sesi, cookie, dan seluruh kredensial integrasi (MikroTik, Sumopod, GOWA, Telegram) di database.

---

### 4. Menggunakan PostgreSQL / MySQL (Opsional)

Secara default `Cargo.toml` mengaktifkan feature `database-sqlite`. Jika Anda ingin memakai **PostgreSQL** atau **MySQL** untuk skala besar:

1. Ubah feature `laravel-rust` di `Cargo.toml` sebelum `cargo build --release`:
   ```toml
   # Untuk PostgreSQL:
   laravel-rust = { version = "0.3", features = ["database-postgres", "redis", "sqs"] }

   # Atau untuk MySQL:
   laravel-rust = { version = "0.3", features = ["database-mysql", "redis", "sqs"] }
   ```
2. Sesuaikan `DB_CONNECTION` dan `DATABASE_URL` di `.env`:
   ```dotenv
   DB_CONNECTION=postgres
   DATABASE_URL=postgres://iqbill_user:PASSWORD_KUAT@127.0.0.1:5432/iqbill
   ```
3. Kompilasi ulang dengan `cargo build --release`. Seluruh migrasi aplikasi kompatibel lintas SQLite, PostgreSQL, dan MySQL.

---

### 5. Migrasi, Seeding & Sinkronisasi Awal

Jalankan sekali sebagai user `iqbill` sebelum menyalakan service:

```bash
cd /opt/iqbill
sudo -u iqbill ./iqbil-rust migrate --force
sudo -u iqbill ./iqbil-rust db:seed --force
sudo -u iqbill ./iqbil-rust gowa:sync-config --force
```

---

### 6. Menjalankan Service dengan Systemd (Linux)

Untuk operasional penuh (Web Server + Antrean Background + Penjadwal Otomatis Isolir/Invoice/Backup), buat **3 unit systemd** berikut:

#### A. HTTP Web Server (`/etc/systemd/system/iqbill-web.service`)
```ini
[Unit]
Description=IQ Bill Web Server (Laravel for Rust)
After=network.target

[Service]
Type=simple
User=iqbill
Group=iqbill
WorkingDirectory=/opt/iqbill
ExecStart=/opt/iqbill/iqbil-rust
Restart=always
RestartSec=3
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
```

#### B. Queue Worker (`/etc/systemd/system/iqbill-worker.service`)
```ini
[Unit]
Description=IQ Bill Queue Worker
After=network.target iqbill-web.service

[Service]
Type=simple
User=iqbill
Group=iqbill
WorkingDirectory=/opt/iqbill
ExecStart=/opt/iqbill/iqbil-rust queue:work --concurrency=4 --sleep=3 --max-time=3600
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

#### C. Task Scheduler (`/etc/systemd/system/iqbill-scheduler.service`)
```ini
[Unit]
Description=IQ Bill Task Scheduler
After=network.target iqbill-web.service

[Service]
Type=simple
User=iqbill
Group=iqbill
WorkingDirectory=/opt/iqbill
ExecStart=/opt/iqbill/iqbil-rust schedule:work
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

Aktifkan dan jalankan ketiga service:
```bash
sudo systemctl daemon-reload
sudo systemctl enable --now iqbill-web iqbill-worker iqbill-scheduler
sudo systemctl status iqbill-web iqbill-worker iqbill-scheduler
```

> **Jadwal Otomatis yang Dijalankan oleh Scheduler (Zona Waktu WIB / UTC+7):**
> - `07:00 WIB` (`00:00 UTC`): `billing:generate-invoices` — Terbitkan invoice jatuh tempo
> - `08:30 WIB` (`01:30 UTC`): `billing:send-reminders` — Kirim pengingat WhatsApp H-7, H-3, H-1
> - `23:59 WIB` (`16:59 UTC`): `billing:isolate-overdue` — Isolir otomatis langganan menunggak
> - Setiap 2 menit: `mikrotik:reconcile-pending` — Rekonsiliasi router MikroTik
> - Setiap 5 menit: `billing:sync-pppoe-usage` & `QueueWorkerHeartbeatJob`
> - Setiap 1 menit: Heartbeat scheduler & pengecekan `system:auto-backup`

---

### 7. Reverse Proxy (Nginx / Caddy) & Cloudflare Tunnel

Aplikasi sudah mengonfigurasi `trust_proxies` untuk jaringan loopback (`127.0.0.1/32`, `::1/128`) dan jaringan privat RFC1918 di `src/app.rs`, sehingga header `X-Forwarded-Proto: https` dan IP asli pengunjung diteruskan dengan akurat.

#### Opsi A — Caddy (Otomatis HTTPS Let's Encrypt)
```caddyfile
billing.domain-isp-anda.id {
    encode zstd gzip
    reverse_proxy 127.0.0.1:8000 {
        health_uri /up
    }
}
```

#### Opsi B — Nginx
```nginx
server {
    listen 80;
    listen 443 ssl http2;
    server_name billing.domain-isp-anda.id;

    # ssl_certificate /etc/letsencrypt/live/billing.domain-isp-anda.id/fullchain.pem;
    # ssl_certificate_key /etc/letsencrypt/live/billing.domain-isp-anda.id/privkey.pem;

    client_max_body_size 25M;

    location / {
        proxy_pass http://127.0.0.1:8000;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 65s;
    }
}
```

#### Opsi C — Cloudflare Tunnel (`cloudflared`)
1. Arahkan service ingress tunnel Anda ke `http://127.0.0.1:8000`.
2. Set `APP_URL=https://billing.domain-isp-anda.id` di `.env`.
3. **Pastikan tidak menjalankan `laravel dev`** saat diakses lewat Cloudflare Tunnel dan pastikan file `public/hot` tidak ada — jalankan binary `./iqbil-rust` (atau `cargo run --release`) setelah `npm run build` agar seluruh aset JS/CSS dimuat melalui port `8000` dari `public/build/`.

---

### 8. Menjalankan Go-WhatsApp (GOWA v8+)

Contoh menjalankan **Go-WhatsApp Web Multidevice** menggunakan Docker di server yang sama (hanya bind ke `127.0.0.1:3000` agar tidak terekspos ke internet publik):

```yaml
# docker-compose.gowa.yml
services:
  gowa:
    image: aldinokemal2104/go-whatsapp-web-multidevice:latest
    container_name: iqbill-gowa
    restart: unless-stopped
    ports:
      - "127.0.0.1:3000:3000"
    environment:
      - APP_PORT=3000
      - APP_BASIC_AUTH=gowa_admin:GantiDenganPasswordGowaYangKuat!
      - WHATSAPP_CHAT_STORAGE=false
    volumes:
      - gowa_data:/app/storages

volumes:
  gowa_data:
```

Setelah container berjalan:
1. Sesuaikan `GOWA_API_URL=http://127.0.0.1:3000`, `GOWA_BASIC_AUTH_USER`, dan `GOWA_BASIC_AUTH_PASSWORD` di `.env`, lalu jalankan `./iqbil-rust gowa:sync-config --force` (atau simpan langsung dari menu **Admin → Go-WhatsApp Device**).
2. Buka `/admin/whatsapp/device`, klik **Show Login QR** (atau gunakan **Pairing Code**), lalu scan dari aplikasi WhatsApp HP Anda.

---

### 9. Konfigurasi Webhook Sumopod QRIS

1. Login sebagai **Super Admin** → buka menu **Settings → Payment & Integrations** (`/admin/settings/payment`).
2. Salin **Webhook Endpoint URL** yang tampil di bagian atas halaman:
   ```text
   https://billing.domain-isp-anda.id/api/webhooks/sumopod
   ```
3. Daftarkan URL tersebut di **Sumopod Dashboard → Webhooks** untuk event `payment.completed`, `payment.failed`, dan `payment.expired`.
4. Masukkan **X-Api-Key** dan **Svix Signing Secret (`whsec_...`)** ke form Sumopod di IQ Bill, pilih environment (`Sandbox` atau `Live`), lalu klik **Save All Settings**.
5. > **Catatan Biaya QRIS:** Jika akun Sumopod Dashboard Anda sudah diatur membebankan biaya QRIS ke pelanggan (*pass-through fee*), biarkan opsi **QRIS Fee Bearer** di IQ Bill pada posisi **`Merchant`** agar pelanggan tidak dikenai biaya dua kali. IQ Bill otomatis mengenali dan merekonsiliasi *pass-through fee* pada saat pembuatan sesi maupun settlement webhook.

---

### 10. Prosedur Update Release & Backup/Restore (`.iqb`)

#### Update Aplikasi ke Versi Baru
```bash
cd /path/to/source
git pull
npm ci && npm run build
cargo build --release

# Salin binary & aset build terbaru ke /opt/iqbill
sudo cp target/release/iqbil-rust /opt/iqbill/iqbil-rust
sudo rsync -a --delete public/build/ /opt/iqbill/public/build/
sudo chown -R iqbill:iqbill /opt/iqbill/public/build /opt/iqbill/iqbil-rust

# Jalankan migrasi baru & restart seluruh proses (web + worker + scheduler)
cd /opt/iqbill
sudo -u iqbill ./iqbil-rust migrate --force
sudo systemctl restart iqbill-web iqbill-worker iqbill-scheduler
```

#### Backup & Disaster Recovery (`.iqb`)
- Buka menu **Admin → Backup & Restore** (`/admin/system-backups`) untuk membuat arsip terenkripsi `.iqb` secara manual atau mengaktifkan **Automated Backup Schedule** lengkap dengan pengiriman otomatis file `.iqb` ke **Telegram Bot Admin**.
- Arsip `.iqb` bersifat *cross-server portable*: seluruh kredensial yang terenkripsi dengan `APP_KEY` lama dapat dipulihkan dan di-enkripsi ulang secara aman di server baru selama Anda memasukkan **Backup Encryption Passphrase** yang benar.

---

## Keamanan & Checklist Sebelum Push ke GitHub

Repositori ini telah dikonfigurasi dengan `.gitignore` ketat agar data sensitif tidak ikut ter-commit. Sebelum melakukan `git push` ke GitHub, selalu pastikan:

1. **File `.env` tidak pernah ter-commit:** Hanya `.env.example` (dengan nilai placeholder kosong/tersamarkan) yang masuk ke Git.
2. **Database & Arsip Backup dikecualikan:** Seluruh file `*.sqlite*`, `*.db`, `*.iqb`, `*.rsc`, dan isi `storage/app/*` diabaikan oleh Git.
3. **Kredensial Pihak Ketiga Disimpan Terenkripsi di Database:** API Key Sumopod, Svix Signing Secret, Password MikroTik, Password/Token GOWA, Token Bot Telegram, dan API Key Google Maps diinput melalui UI Admin (terenkripsi `APP_KEY` di database), bukan di-hardcode di source code.
4. **Cek cepat sebelum push:**
   ```bash
   git status
   git diff --cached
   ```
   Jika suatu kredensial pernah tidak sengaja ter-ekspos, segera **rotasi/ganti** kredensial tersebut (API key, password router/GOWA, bot token, dan `APP_KEY`).

---

## Pengujian & Kualitas Kode

Jalankan seluruh rangkaian pemeriksaan sebelum merilis perubahan:

```bash
# Menjalankan seluruh feature & integration test Rust
cargo test

# Memeriksa lint Rust (tanpa toleransi warning)
cargo clippy --all-targets -- -D warnings

# Memeriksa format, lint, dan tipe TypeScript frontend
npm run check
npm run types:check

# Memastikan build frontend produksi berhasil
npm run build
```

---

## Lisensi

Dilindungi di bawah lisensi [MIT](LICENSE.md).

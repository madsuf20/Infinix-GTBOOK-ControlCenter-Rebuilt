# Ide fitur

## Back zone (light bar): efek kustom lewat software

Status: **ide, belum dikerjakan**. Butuh uji di hardware sebelum dibangun.

### 1. Efek satu warna (perintah Always berulang)

Light bar menerima paket `Always` (satu warna RGB + kecerahan) kapan saja.
Mengirimnya berulang dengan warna yang berganti menghasilkan efek di sisi
aplikasi, sama seperti efek keyboard di `engine.rs`.

- Kandidat mode: **Strobe**, **Rainbow / Color cycle**, **Flash**,
  Breath dengan kecepatan/warna kustom.
- Laju aman ±20 Hz (mode Music bawaan sudah mengirim paket tiap 50 ms).
- Batas: satu warna untuk seluruh bar; kecerahan diskalakan bawaan ke maks 44.

### 2. "Segmen semu" lewat mode Rhythm (mimikri beat)

Paket mode `RHYTHM`/`JUMP` membawa 4 byte "level audio"; firmware yang
mengubahnya menjadi jumlah segmen yang menyala. Byte itu bisa diisi angka
buatan (bukan audio) → aplikasi mengatur *berapa banyak* bar yang menyala
dari waktu ke waktu, dan warnanya bisa diganti tiap paket.

- Kandidat mode (pakai Rhythm, nyala dari tengah ke luar):
  - **Pulse / Expand** — bar mengembang-menyusut berirama.
  - **Meter** — panjang bar = CPU/GPU usage, suhu, atau volume.
  - **Strobe + lebar** — kedip dengan lebar berubah.
  - **Notifikasi** — mis. bar penuh berkedip saat baterai lemah.
- Batas:
  - Pola nyala ditentukan firmware: hanya "berapa banyak", bukan segmen mana.
    Wave / warna per segmen tetap tidak bisa.
  - `JUMP` memakai posisi acak dari firmware → praktis hanya `RHYTHM`.
  - Pemetaan level belum diketahui (rentang 0–16 atau 0–255? dihaluskan
    firmware? simetris dari tengah?). Preview di aplikasi hanya meniru UI
    bawaan, bukan firmware.

### Langkah pertama

Alat uji: slider yang mengirim nilai level mentah dalam mode Rhythm ke light
bar, lalu amati jumlah segmen yang menyala → catat pemetaannya di sini, baru
bangun mode-mode di atas.

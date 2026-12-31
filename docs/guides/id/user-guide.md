# Panduan Pengguna PlanetaryMesh

## Tujuan dan Gambaran Umum

PlanetaryMesh adalah runtime komputasi terdistribusi tanpa instalasi yang berjalan langsung di dalam peramban web konsumen modern. Sistem ini menggabungkan banyak peramban web melalui WebGPU, WebAssembly, WebRTC, WebTransport, dan penyimpanan lokal OPFS untuk menjalankan komputasi ilmiah serta inferensi model secara terverifikasi tanpa mempercayai perangkat lain di jaringan.

Seluruh kode inti bebas pelacak, bebas cookie pelacakan, dan dipublikasikan oleh Anonymous Author (Independent Systems Contributor).

## Persyaratan Peramban

- Peramban berbasis Chromium modern (Chrome, Edge, Brave), Firefox, atau Safari yang mendukung WebGPU, WebAssembly SIMD dan Atomics, SharedArrayBuffer (header COOP/COEP/CORP aktif), serta Origin Private File System (OPFS).
- Koneksi jaringan standar rumah tangga atau seluler (fiber, kabel, Wi-Fi, atau 5G) tanpa perlu membuka port router secara manual.

## Mulai Cepat Tanpa Instalasi

1. Buka alamat aplikasi PlanetaryMesh melalui peramban web pada konteks aman HTTPS dengan isolasi lintas-asal aktif.
2. Pada 20 milidetik pertama, runtime menjalankan kalibrasi perangkat keras 5-epoch secara otomatis (pengukuran resolusi timer, bandwidth memori, serta kemampuan WebGPU) tanpa mengganggu antarmuka.
3. Setelah terhubung ke jaringan peer-to-peer, perangkat Anda otomatis memperoleh kuota tugas sesuai kemampuan perangkat keras dan batas keselamatan yang Anda tetapkan.
4. Secara bawaan, mode pekerja headless berjalan tanpa antarmuka grafis (0 byte beban UI). Buka kokpit ilmiah WebGPU hanya jika Anda ingin memantau telemetri secara langsung.

## Menggunakan Kokpit Ilmiah WebGPU

Kokpit ilmiah dimuat secara malas (lazy-load) dengan batas 48 KiB Brotli-11 (terukur 46.292 byte), anggaran maksimum 300 mikrodetik per frame (1,80 persen pada 60 Hz), dan otomatis berhenti ke 0 mikrodetik saat tab disembunyikan. Tiga indikator di bilah atas mengonfirmasi `COOP/COEP`, `SAB 5.1 MiB`, dan `WASM 73 fn`.

- Tombol 1 hingga 5: berpindah di antara lima lensa studio (Poincare, Bumi, LatticeFold+, SAB Bus, dan Chaos).
- Tombol A: berganti mode tampilan `OPT`, `ASCII`, dan `SPLIT`.
- Tombol T: berganti tema `Studio Dark`, `Studio Light`, dan `Gruvbox`.
- Tombol V: membuka tab `WASM` dan menjalankan `Verify Suite` langsung pada `73` ekspor C-ABI WASM (ZK-Sumcheck, LatticeFold16, PQ-Ratchet dengan sakelar bersih atau rusak, tanda terima slashing RLN 128 byte, FEC Gilbert-Elliott, dan pemilihan tile Roofline `<= 300 us`).
- Tombol F: menyuntikkan gangguan uji terkendali di WASM untuk memeriksa digest `FNV64=` serta tombol `Export JSON` pada Flight Recorder.
- Tombol K: membuka atau menutup laci perintah panggung.
- Tombol P: beralih halus antara proyeksi Bola Dunia Orbital Sferis dan peta datar 2D Equal-Earth.
- Tombol R: mengembalikan kamera ke posisi bawaan.
- Tombol Spasi: menjeda atau melanjutkan seluruh komputasi lokal secara instan.
- Pemilih Bahasa di pojok kanan atas: mengganti bahasa antarmuka secara langsung antara Bahasa Indonesia, Inggris, Mandarin, Jepang, Spanyol, dan Jerman.

## Kendali Keselamatan Perangkat Lokal

Panel Batas Keselamatan Perangkat di bilah kanan memungkinkan Anda mengunci batas keras penggunaan sumber daya perangkat keras:

- Batas VRAM GPU (128 MiB hingga 4.096 MiB, bawaan 512 MiB): mencegah alokasi memori grafis melebihi kuota yang Anda izinkan.
- Batas Termal dan Siklus Tugas (20 persen hingga 85 persen, bawaan 60 persen): menurunkan frekuensi dispatch WebGPU secara otomatis untuk menjaga suhu laptop atau ponsel tetap dingin.
- Batas Bandwidth Jaringan (1 Mbps hingga 100 Mbps, bawaan 15 Mbps): menjaga koneksi internet rumah tidak tersaturasi.
- Kuota Disk OPFS (64 MiB hingga 2.048 MiB, bawaan 256 MiB): membatasi ruang penyimpanan lokal untuk shard data terproteksi LRC(8,4,2).
- Tombol Jeda Komputasi: menghentikan seluruh eksekusi komputasi ke 0 persen GPU tanpa menutup tab.

## Privasi dan Keamanan Data

- Prompt pengguna dan bobot model sensitif diproses melalui protokol 3-Party RSS, autentikasi SPDZ MAC aktif, dan ratchet epoch Dual-PRF ML-KEM-768 waktu konstan (payload 1.120 byte dengan penolakan implisit dan keamanan pascakompromi) sehingga tidak ada satu peramban pun yang dapat membaca data mentah.
- Seluruh hasil komputasi diverifikasi secara matematis dan kriptografis; pensinyalan ganda pada satu epoch menghasilkan tanda terima slashing RLN 128 byte (`PMSL`) untuk karantina otomatis di DAG.
- Rilis `v1.2.0` didukung `140/140` berkas pembuktian formal terverifikasi mesin pada tujuh pembukti (ditambah `1` spesifikasi EasyCrypt audit struktural), `54/54` skenario Chaos FMEA, serta bundel atestasi deterministik luring.
- Tidak ada akun pribadi, tidak ada telemetri pemasaran, dan tidak ada pengumpulan identitas pengguna.

## Pemecahan Masalah

- WebGPU tidak terdeteksi: pastikan peramban versi terbaru dan akselerasi perangkat keras aktif di pengaturan peramban. Kokpit tetap menampilkan telemetri numerik SAB dalam mode baca teks meski WebGPU nonaktif.
- SharedArrayBuffer ditolak: pastikan server pengantar mengirimkan header Cross-Origin-Opener-Policy same-origin dan Cross-Origin-Embedder-Policy require-corp.
- Reputasi awal belum masuk kuorum: node baru mulai pada reputasi 0,05 dan mencapai ambang kepercayaan 0,70 secara deterministik setelah 77 epoch jujur (sekitar 6,42 jam).
- Penghapusan penyimpanan otomatis pada Safari: bila browser membersihkan halaman OPFS lokal, sistem otomatis memicu perbaikan LRC(8,4,2) untuk memulihkan fragmen yang hilang.
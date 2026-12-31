# PlanetaryMesh Benutzerhandbuch

## Zweck und Überblick

PlanetaryMesh ist eine installationsfreie, byzantinisch fehlertolerante verteilte Rechenlaufzeitumgebung, die direkt in handelsüblichen Webbrowsern ausgeführt wird. Durch das Zusammenspiel von WebGPU, WebAssembly, WebRTC, WebTransport und dem Origin Private File System (OPFS) lassen sich wissenschaftliche Berechnungen und neuronale Inferenz verifizierbar über nicht vertrauenswürdige Endgeräte ausführen, ohne zentrale Cloud-Anbieter zu benötigen.

Das System enthält keinerlei Tracking-Skripte oder Analyse-Cookies und wird unter strikter Anonymität von Anonymous Author (Independent Systems Contributor) veröffentlicht.

## Browser-Voraussetzungen

- Ein aktueller Chromium-Browser (Chrome, Edge, Brave), Firefox oder Safari mit Unterstützung für WebGPU, WebAssembly SIMD und Atomics, SharedArrayBuffer unter Cross-Origin-Isolation (COOP/COEP/CORP) sowie OPFS.
- Regulärer Privat- oder Mobilfunkanschluss (Glasfaser, Kabel, WLAN oder 5G) ohne manuelle Router-Portfreigaben.

## Installationsfreier Schnellstart

1. Öffnen Sie die PlanetaryMesh-Webanwendung über HTTPS in einem Cross-Origin-isolierten Browser-Kontext.
2. In den ersten 20,0 Millisekunden führt die Laufzeit automatisch eine 5-Epochen-Mikrokalibrierung durch, um Zeitgeber-Auflösung, Speicherdurchsatz und WebGPU-Bereitschaft zu bestimmen.
3. Nach dem Beitritt zum Peer-to-Peer-Netzwerk erhält der Browser verifizierte Teilaufgaben entsprechend seinem Hardwareprofil und Ihren lokalen Schutzgrenzen.
4. Im Headless-Worker-Modus entstehen 0 Byte UI-Last. Das wissenschaftliche WebGPU-Cockpit wird nur bei Bedarf nachgeladen.

## Bedienung des Wissenschaftlichen WebGPU-Cockpits

Das Cockpit wird innerhalb einer Obergrenze von 48 KiB (Brotli-11, gemessen 46.292 Byte) verzögert geladen, nutzt höchstens 300 Mikrosekunden GPU-Zeit pro Bild (1,80 Prozent bei 60 Hz) und sinkt bei verdecktem Tab sofort auf 0 Mikrosekunden. In der oberen Leiste bestätigen drei Statusanzeigen `COOP/COEP`, `SAB 5.1 MiB` und `WASM 73 fn`.

- Tasten 1 bis 5: Wechsel zwischen den fünf Analyse-Linsen (Poincaré, Erde, LatticeFold+, SAB Bus und Chaos).
- Taste A: wechselt zwischen den Ansichtsmodi `OPT`, `ASCII` und `SPLIT`.
- Taste T: wechselt zwischen den Farbschemata `Studio Dark`, `Studio Light` und `Gruvbox`.
- Taste V: öffnet die `WASM`-Ansicht und startet die interaktive `Verify Suite` über die `73` WASM-C-ABI-Exporte (einschließlich ZK-Sumcheck, LatticeFold16, PQ-Ratchet mit Umschalter für intakte und manipulierte Pakete, `128`-Byte-RLN-Slashing-Beleg, Gilbert-Elliott-FEC und Roofline-Kachelwahl bis `300 us`).
- Taste F: löst einen lokal im WASM gekapselten Testfehler aus, um den `FNV64=`-Prüfwert und den `Export JSON`-Abruf im Flugschreiber zu prüfen.
- Taste K: öffnet oder schließt die Befehlsleiste der Bühne.
- Taste P: stufenloser Übergang zwischen sphärischem Orbitalglobus und ebener Equal-Earth-Projektion (2D).
- Taste R: setzt Kamera-Drehung und Zoom auf die Ausgangsposition zurück.
- Leertaste: pausiert oder startet die gesamte lokale Rechenlast augenblicklich.
- Sprachwahl oben rechts: sofortiger Wechsel zwischen Indonesisch, Englisch, Chinesisch, Japanisch, Spanisch und Deutsch.

## Lokale Geräteschutz-Grenzwerte

Im rechten Bedienfeld legen Sie verbindliche Hardware-Obergrenzen für Ihr eigenes Gerät fest:

- GPU-VRAM-Limit (128 MiB bis 4.096 MiB, Standard 512 MiB): harte Obergrenze im TLSF-Grafikspeicher-Allokator.
- Thermo- und Auslastungslimit (20 Prozent bis 85 Prozent, Standard 60 Prozent): begrenzt die GPU-Einschaltdauer gegen Überhitzung auf Notebooks und Mobilgeräten.
- Bandbreitenlimit (1 Mbps bis 100 Mbps, Standard 15 Mbps): schützt den Internetanschluss vor Überlastung.
- OPFS-Speicherlimit (64 MiB bis 2.048 MiB, Standard 256 MiB): begrenzt lokal gespeicherte LRC(8,4,2)-Fragmente.
- Rechenpause-Schalter: senkt die lokale GPU-Berechnung sofort auf 0 Prozent, ohne den Tab zu schließen.

## Datenschutz und Kryptografische Integrität

- Vertrauliche Inferenz schützt Nutzereingaben und Modellgewichte mittels 3-Parteien-Replicated-Secret-Sharing (RSS), aktiver SPDZ-MAC-Prüfung und des konstantzeitigen Dual-PRF-ML-KEM-768-Epochen-Ratchets (`1.120`-Byte-Nutzlast mit impliziter Ablehnung und Post-Compromise-Sicherheit), sodass kein einzelner kompromittierter Browser Klartextdaten auslesen kann.
- Jedes Rechenergebnis wird algebraisch geprüft; wiederholtes Doppel-Signalisieren in derselben Epoche erzeugt einen `128`-Byte-RLN-Slashing-Beleg (`PMSL`) zur automatischen Quarantäne im DAG.
- Das Release `v1.2.0` ist durch `140/140` maschinell geprüfte formale Beweisdateien über sieben Verifizierer (plus eine strukturell geprüfte EasyCrypt-Spezifikation), `54/54` Chaos-FMEA-Szenarien und ein deterministisches Offline-Attestierungspaket abgesichert.
- Strikte Anonymität schließt Benutzerkonten, Telemetrie-Tracker und personenbezogene Daten vollständig aus.

## Fehlerbehebung

- WebGPU nicht verfügbar: Browser aktualisieren und Hardwarebeschleunigung aktivieren. Das Cockpit zeigt weiterhin alle SharedArrayBuffer-Zahlenwerte im Textmodus an.
- SharedArrayBuffer blockiert: sicherstellen, dass der Server die Header Cross-Origin-Opener-Policy same-origin und Cross-Origin-Embedder-Policy require-corp ausliefert.
- Anlaufphase der Reputation: neue Knoten beginnen bei 0,05 und erreichen die Vertrauensschwelle von 0,70 nach genau 77 ehrlichen Epochen (6,42 Stunden).
- Automatische OPFS-Bereinigung unter Safari: bei lokalem Seitenverlust stellt die LRC(8,4,2)-Reparatur fehlende Fragmente selbstständig über Nachbarknoten wieder her.
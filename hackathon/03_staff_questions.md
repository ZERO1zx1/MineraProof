# 03 · Зохион Байгуулагчаас Тодруулах Асуултууд ба Бэлтгэлийн Чеклист (v9.0)

## 1. Зохион Байгуулагчид Тавих 4 Асуулт
1. **Хуваарийн зөрүү:** `/hackathon/` хуудсанд `12/03 Final`, харин `/program` хуудсанд `12/03 12:00–20:00 Dev Day @ IT Park` болон `12/04 13:00–17:00 Final @ TenGer TV` гэж бичигдсэн тул аль нь эцсийн хуваарь болохыг баталгаажуулах.
2. **Тайзны Проектор ба Кабель:** TenGer TV дээр Arch Linux ноутбукийн дэлгэц (Web Portal + USB `scrcpy` Redmi Note 12 Pro) зэрэг харуулахад HDMI / USB-C адаптер бэлэн эсэх.
3. **Танхимын Wi-Fi ба Локал Нөөц:** Wi-Fi тасарсан тохиолдолд локал Backend + `adb reverse tcp:8080 tcp:8080` + Anvil локал нод дээр бүрэн амьд демо үзүүлэхийг зөвшөөрөх эсэх.
4. **Tsagaan Tolgoi Жишиг Кейс:** Global MPC-ийн жишиг кейсийг дурдах бол "0 JORC/NI 43-101 нөөцийн үнэлгээтэй" анхааруулгын форматыг баталгаажуулах.

## 2. Тайзны Техникийн Бэлэн Байдлын Чеклист
- Redmi Note 12 Pro дээр `USB debugging` + `USB debugging (Security settings)` асааж **дахин асаасан (reboot)** байх.
- HyperOS дээр MineraProof аппыг *Battery: No restrictions*, *Background autostart: ON*, *Recents padlock* түгжсэн байх.
- `app-arm64-v8a-release.apk` (debug биш, R8 ProGuard шалгасан release APK) суулгаж тайзны өмнө бодит QR/NFC скан туршсан байх.
- `adb wait-for-device && adb reverse tcp:8080 tcp:8080 && scrcpy --stay-awake --max-size=1920 --max-fps=60 --video-codec=h265 --no-audio --always-on-top` коммандыг бэлэн скрипт болгосон байх.

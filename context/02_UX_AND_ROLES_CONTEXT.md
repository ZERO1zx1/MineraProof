# 02 · UX & ROLES CONTEXT — 6 дүр, Гэрээний гүйцэтгэл, Нарийн RBAC Матриц ба 3 Клиент (v9.1)

## 1. 6 Дүрийн RBAC ба Клиентүүдийн хуваарилалт
| Дүр (Role) | Үндсэн клиент | QR/NFC скан ба нэвтрэх эрхийн хүрээ |
| :--- | :--- | :--- |
| **`MINE_OPERATOR`** | Flutter Mobile, Tauri Desktop, Web | Багц үүсгэх, `MV-` лиценз ба GPS холбох, жинлүүрийн CSV, лац оноох, худалдааны гэрээ үүсгэх/зурах |
| **`DRIVER` (Жолооч)** | Flutter Mobile, Web, Desktop | Зөвхөн өөрийн жолооч/тээврийн хэрэгслийн мэдээлэл, оноогдсон `LOT-ID`, гэрээний тээврийн даалгавар (milestone), лац шалгах, маршрутын GPS. **Гэрээний үнэ харагдахгүй.** |
| **`ENERGY_PROVIDER`** | Web, Desktop | OLOLT I-REC / PPA Scope 2 гэрчилгээ холбох, гэрээний эрчим хүчний даалгавар хаах, Ed25519 гарын үсэг |
| **`LAB_AUDITOR`** | Web, Desktop | ISO 17025 PDF оруулах, Gemini API parser хянах (Screen 17), гэрээний шинжилгээний даалгавар хаах, Ed25519 баталгаажуулалт |
| **`CUSTOMS_BUYER`** | Web, Mobile | `EPCIS 2.0` / `EMRT 2.11` бүрэн паспорт, худалдааны гэрээний нөхцөл/үнэ харах, 1-Byte PDF Tamper Verifier, Export Decision Gate (Screen 25) |
| **`SECURITY_ADMIN`** | Web, Desktop | Org & DID Key Management (Screen 16), хэрэглэгчийн дүр оноох, 7 баганат Audit Log, sync зөрчил шийдэх |
| **`PUBLIC` (Нэвтрэлтгүй)** | Дурын утас / Web | Зөвхөн нийтийн баталгаа (`LOT-ID`, `MV-`, Verified/Voided, `effective_revision`, I-REC тэмдэг, milestone нийт явц). **Жолоочийн хувийн мэдээлэл ба гэрээний үнэ 100% харагдахгүй.** |

## 2. Нарийн Эрхийн Матриц (`resource:action` Scopes — API & RLS-д Заавал Мөрдөнө)
| Permission Scope | `MINE_OP` | `DRIVER` | `ENERGY` | `LAB` | `BUYER` | `SEC_ADMIN` | `PUBLIC` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `public:passport_read` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `lots:create` | ✓ | ✕ | ✕ | ✕ | ✕ | ✕ | ✕ |
| `lots:assign_driver_seal` | ✓ | ✕ | ✕ | ✕ | ✕ | ✕ | ✕ |
| `contract:create_sign` | ✓ | ✕ | ✕ | ✕ | ✓ | ✕ | ✕ |
| `contract:read_commercial_terms` | ✓ (own org) | ✕ | ✕ | ✕ | ✓ (buyer org) | ✓ (audit) | ✕ |
| `contract:read_milestones` | ✓ | ✓ (assigned) | ✓ (assigned) | ✓ (assigned) | ✓ | ✓ | Summary only |
| `gps:checkpoint_append` | ✓ | ✓ (assigned) | ✕ | ✕ | ✕ | ✕ | ✕ |
| `energy:irec_sign` | ✕ | ✕ | ✓ | ✕ | ✕ | ✕ | ✕ |
| `assay:pdf_parse_sign` | ✕ | ✕ | ✕ | ✓ | ✕ | ✕ | ✕ |
| `export_gate:decide` | ✕ | ✕ | ✕ | ✕ | ✓ | ✕ | ✕ |
| `sync:offline_push` | ✓ | ✓ | ✕ | ✕ | ✕ | ✕ | ✕ |
| `audit:logs_read` | ✕ | ✕ | ✕ | ✕ | ✕ | ✓ | ✕ |
| `org_keys:rotate_manage` | ✕ | ✕ | ✕ | ✕ | ✕ | ✓ | ✕ |
| `users:assign_role` | ✕ | ✕ | ✕ | ✕ | ✕ | ✓ | ✕ |
| `audit:logs_mutate_delete` | ✕ | ✕ | ✕ | ✕ | ✕ | ✕ (DB Trigger) | ✕ |

## 3. Zero Raw JSON UX & 7 баганат Audit Log
* Хэрэглэгчийн үндсэн дэлгэц дээр `{ }` JSON хэзээ ч харагдахгүй; `[Техникийн баримт / EPCIS]` зөвхөн далд товчоор нээгдэнэ.
* 7 баганат Audit Log: `#Seq + UTC` | `Role & Actor` | `Event Type` | `Lot & Rev` | `Location & Source (Android/Desktop/Web)` | `Hash Chain (prev → curr + Sig OK)` | `Inspect / Export`.

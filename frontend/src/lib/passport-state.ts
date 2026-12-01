export function passportStateLabel(value: string) {
  switch (value) {
    case "ANCHORED_EFFECTIVE": return "Бүртгэлд баталгаажсан";
    case "SUPERSEDED": return "Шинэ хувилбараар солигдсон";
    case "VOIDED":
    case "REVOKED": return "Хүчингүй";
    case "DISPUTED": return "Маргаантай, хүчинтэй биш";
    case "ANCHOR_SUBMITTED":
    case "QUEUED_FOR_ANCHOR": return "Баталгаажуулалт хүлээгдэж байна";
    default: return "Хүчинтэй гэж батлагдаагүй";
  }
}

// Translations in the sample backend. There is no model: Lena's message and the newsletter's heading
// have a written translation into a few languages, and any other text comes back as it is. A message
// in HTML comes back in HTML unless the user chose plain text, as the engine does.
import type { MessageDetail } from "../../types";
import { settings } from "./state";

const LAUNCH: Record<string, string> = {
  German: "Hallo Alex,\n\nDie aktualisierte Checkliste ist fertig. Könntest du die drei offenen Punkte prüfen und deine Freigabe bis Freitag um 15:00 Uhr schicken?\n\nTheo hat die Versionshinweise freigegeben. Ich teile die endgültige Fassung, sobald deine Prüfung da ist.\n\nDanke,\nLena",
  French: "Bonjour Alex,\n\nLa liste de contrôle mise à jour est prête. Pourrais-tu examiner les trois points ouverts et envoyer ton accord d’ici vendredi à 15 h ?\n\nTheo a approuvé les notes de version. Je partagerai la version finale dès que ta relecture sera faite.\n\nMerci,\nLena",
  Arabic: "مرحباً أليكس،\n\nقائمة التحقق المحدّثة جاهزة. هل يمكنك مراجعة النقاط الثلاث المفتوحة وإرسال موافقتك قبل الجمعة الساعة 15:00؟\n\nوافق ثيو على ملاحظات الإصدار. سأشارك النسخة النهائية فور وصول مراجعتك.\n\nشكراً،\nلينا",
  Spanish: "Hola Alex:\n\nLa lista de verificación actualizada está lista. ¿Podrías revisar los tres puntos abiertos y enviar tu aprobación antes del viernes a las 15:00?\n\nTheo ha aprobado las notas de la versión. Compartiré la versión final en cuanto tengas tu revisión.\n\nGracias,\nLena",
};

const HEADING = "A quieter workspace, a clearer inbox";
const HEADINGS: Record<string, string> = {
  German: "Ein ruhigerer Arbeitsplatz, ein klarerer Posteingang",
  French: "Un espace de travail plus calme, une boîte de réception plus claire",
  Arabic: "مساحة عمل أهدأ، وصندوق بريد أوضح",
  Spanish: "Un espacio de trabajo más tranquilo, una bandeja de entrada más clara",
};

export function sampleTranslation(m: MessageDetail, to: string): { text: string; html: string | null } {
  const words = (s: string) => (HEADINGS[to] ? s.replace(HEADING, HEADINGS[to]) : s);
  const text = (m.subject === "Launch checklist — final review" && LAUNCH[to]) || words(m.plain);
  return { text, html: m.html && settings.get("ai_translate_plain") !== "on" ? words(m.html) : null };
}

// Translations in the sample backend. There is no model: Lena's message has a written
// translation into a few languages, and any other text comes back as it is.
import type { MessageDetail } from "../../types";

const LAUNCH: Record<string, string> = {
  German: "Hallo Alex,\n\nDie aktualisierte Checkliste ist fertig. Könntest du die drei offenen Punkte prüfen und deine Freigabe bis Freitag um 15:00 Uhr schicken?\n\nTheo hat die Versionshinweise freigegeben. Ich teile die endgültige Fassung, sobald deine Prüfung da ist.\n\nDanke,\nLena",
  French: "Bonjour Alex,\n\nLa liste de contrôle mise à jour est prête. Pourrais-tu examiner les trois points ouverts et envoyer ton accord d’ici vendredi à 15 h ?\n\nTheo a approuvé les notes de version. Je partagerai la version finale dès que ta relecture sera faite.\n\nMerci,\nLena",
  Spanish: "Hola Alex:\n\nLa lista de verificación actualizada está lista. ¿Podrías revisar los tres puntos abiertos y enviar tu aprobación antes del viernes a las 15:00?\n\nTheo ha aprobado las notas de la versión. Compartiré la versión final en cuanto tengas tu revisión.\n\nGracias,\nLena",
};

export const sampleTranslation = (m: MessageDetail, to: string): string =>
  (m.subject === "Launch checklist — final review" && LAUNCH[to]) || m.plain;

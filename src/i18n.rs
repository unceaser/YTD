//! Translations for the texts that come from Rust (statuses and error messages).
//! The texts written in ui/app.slint are translated separately, in lang/*/LC_MESSAGES/uvd.po.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Interface languages, in the order the Settings switch shows them.
pub const LANGS: [&str; 5] = ["en", "uk", "de", "it", "es"];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Position of a language code such as "de" or "uk-UA" in `LANGS`; English if unknown.
pub fn index_of(code: &str) -> usize {
    let base = code.split(['-', '_', '.', '@']).next().unwrap_or("").to_lowercase();
    LANGS.iter().position(|l| *l == base).unwrap_or(0)
}

pub fn set_lang(code: &str) {
    CURRENT.store(index_of(code), Ordering::Relaxed);
}

/// The language Windows (or the system) is set to, if we have it; otherwise English.
pub fn system_lang() -> &'static str {
    LANGS[sys_locale::get_locale().map(|l| index_of(&l)).unwrap_or(0)]
}

pub fn lookup(lang: usize, en: &'static str) -> &'static str {
    if lang == 0 {
        return en;
    }
    TABLE.iter().find(|(key, _)| *key == en).map(|(_, tr)| tr[lang - 1]).unwrap_or(en)
}

/// Translate a fixed text into the current language.
pub fn tr(en: &'static str) -> String {
    lookup(CURRENT.load(Ordering::Relaxed), en).to_string()
}

/// Translate a text with `{}` placeholders and fill them in order.
pub fn trf(en: &'static str, args: &[&str]) -> String {
    fill(lookup(CURRENT.load(Ordering::Relaxed), en), args)
}

fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut parts = template.split("{}");
    out.push_str(parts.next().unwrap_or(""));
    for (i, part) in parts.enumerate() {
        out.push_str(args.get(i).copied().unwrap_or(""));
        out.push_str(part);
    }
    out
}

/// English text, then Ukrainian, German, Italian, Spanish.
static TABLE: &[(&str, [&str; 4])] = &[
    // statuses
    ("Getting video details…", ["Отримання відомостей про відео…", "Videodetails werden abgerufen…", "Recupero dei dettagli del video…", "Obteniendo los datos del vídeo…"]),
    ("Choose which videos to download…", ["Виберіть, які відео завантажити…", "Wähle aus, welche Videos geladen werden sollen…", "Scegli quali video scaricare…", "Elige qué vídeos descargar…"]),
    ("Waiting…", ["Очікування…", "Wartet…", "In attesa…", "En espera…"]),
    ("Starting…", ["Запуск…", "Startet…", "Avvio…", "Iniciando…"]),
    ("Finishing up (merging and converting)…", ["Завершення (об'єднання та конвертація)…", "Wird fertiggestellt (Zusammenfügen und Konvertieren)…", "Completamento (unione e conversione)…", "Finalizando (uniendo y convirtiendo)…"]),
    ("{} of {}", ["{} з {}", "{} von {}", "{} di {}", "{} de {}"]),
    ("{} left", ["залишилось {}", "noch {}", "{} rimanenti", "quedan {}"]),
    ("Cancelled", ["Скасовано", "Abgebrochen", "Annullato", "Cancelado"]),
    ("Saved", ["Збережено", "Gespeichert", "Salvato", "Guardado"]),
    ("Looking for photos and GIFs…", ["Пошук фото та GIF…", "Suche nach Fotos und GIFs…", "Ricerca di foto e GIF…", "Buscando fotos y GIF…"]),
    ("Downloading  ·  files: {}", ["Завантаження  ·  файлів: {}", "Lädt herunter  ·  Dateien: {}", "Download  ·  file: {}", "Descargando  ·  archivos: {}"]),
    ("Saved  ·  files: {}", ["Збережено  ·  файлів: {}", "Gespeichert  ·  Dateien: {}", "Salvato  ·  file: {}", "Guardado  ·  archivos: {}"]),
    ("Photos and GIFs", ["Фото та GIF", "Fotos und GIFs", "Foto e GIF", "Fotos y GIF"]),
    ("Audio", ["Аудіо", "Audio", "Audio", "Audio"]),
    ("Best", ["Найкраща", "Beste", "Migliore", "Mejor"]),
    ("Up to date", ["Актуальна версія", "Aktuell", "Aggiornato", "Actualizado"]),
    // first-run setup
    ("Getting things ready…", ["Підготовка…", "Vorbereitung…", "Preparazione…", "Preparando…"]),
    ("Downloading tools  ·  {} of {}", ["Завантаження інструментів  ·  {} з {}", "Werkzeuge werden geladen  ·  {} von {}", "Download degli strumenti  ·  {} di {}", "Descargando herramientas  ·  {} de {}"]),
    ("Unpacking…", ["Розпакування…", "Wird entpackt…", "Estrazione…", "Descomprimiendo…"]),
    ("Download failed ({}). Check your internet connection.", ["Не вдалося завантажити ({}). Перевірте з'єднання з інтернетом.", "Download fehlgeschlagen ({}). Prüfe deine Internetverbindung.", "Download non riuscito ({}). Controlla la connessione a Internet.", "Error de descarga ({}). Comprueba tu conexión a Internet."]),
    ("Download was interrupted. Check your internet connection.", ["Завантаження перервалося. Перевірте з'єднання з інтернетом.", "Der Download wurde unterbrochen. Prüfe deine Internetverbindung.", "Il download è stato interrotto. Controlla la connessione a Internet.", "La descarga se interrumpió. Comprueba tu conexión a Internet."]),
    // errors
    ("This playlist has no downloadable videos.", ["У цьому плейлисті немає відео для завантаження.", "Diese Playlist enthält keine herunterladbaren Videos.", "Questa playlist non contiene video scaricabili.", "Esta lista no contiene vídeos descargables."]),
    ("Couldn't read the browser's cookies. Close that browser and retry, or choose another browser or a cookies.txt file in Settings.", ["Не вдалося прочитати cookies браузера. Закрийте цей браузер і повторіть або виберіть інший браузер чи файл cookies.txt у налаштуваннях.", "Die Cookies des Browsers konnten nicht gelesen werden. Schließe den Browser und versuche es erneut oder wähle in den Einstellungen einen anderen Browser oder eine cookies.txt-Datei.", "Impossibile leggere i cookie del browser. Chiudi quel browser e riprova, oppure scegli un altro browser o un file cookies.txt nelle Impostazioni.", "No se pudieron leer las cookies del navegador. Cierra ese navegador y reinténtalo, o elige otro navegador o un archivo cookies.txt en Ajustes."]),
    ("Age-restricted video. Turn on “Browser cookies (18+)” and retry.", ["Відео з віковим обмеженням. Увімкніть «Cookies браузера (18+)» і повторіть.", "Video mit Altersbeschränkung. Aktiviere „Browser-Cookies (18+)“ und versuche es erneut.", "Video con limiti di età. Attiva «Cookie del browser (18+)» e riprova.", "Vídeo con restricción de edad. Activa «Cookies del navegador (18+)» y reinténtalo."]),
    ("Age-restricted video, and the cookies didn't unlock it. Check that you're signed in to the site with an adult account in the selected browser.", ["Відео з віковим обмеженням, і cookies його не відкрили. Перевірте, що у вибраному браузері ви увійшли на сайт з акаунтом повнолітнього.", "Video mit Altersbeschränkung, und die Cookies haben es nicht freigeschaltet. Prüfe, ob du im gewählten Browser mit einem Erwachsenenkonto auf der Seite angemeldet bist.", "Video con limiti di età, e i cookie non l'hanno sbloccato. Verifica di aver effettuato l'accesso al sito con un account adulto nel browser selezionato.", "Vídeo con restricción de edad, y las cookies no lo desbloquearon. Comprueba que has iniciado sesión en el sitio con una cuenta de adulto en el navegador seleccionado."]),
    ("The site is blocking this connection. Try again later, or turn on “Browser cookies (18+)” and retry.", ["Сайт блокує це з'єднання. Спробуйте пізніше або увімкніть «Cookies браузера (18+)» і повторіть.", "Die Seite blockiert diese Verbindung. Versuche es später noch einmal oder aktiviere „Browser-Cookies (18+)“ und versuche es erneut.", "Il sito sta bloccando questa connessione. Riprova più tardi, oppure attiva «Cookie del browser (18+)» e riprova.", "El sitio está bloqueando esta conexión. Inténtalo más tarde, o activa «Cookies del navegador (18+)» y reinténtalo."]),
    ("This one needs a signed-in account. Sign in to the site in your browser, turn on “Browser cookies (18+)” and retry.", ["Тут потрібен вхід в акаунт. Увійдіть на сайт у браузері, увімкніть «Cookies браузера (18+)» і повторіть.", "Hierfür ist ein angemeldetes Konto nötig. Melde dich im Browser auf der Seite an, aktiviere „Browser-Cookies (18+)“ und versuche es erneut.", "Qui serve un account con accesso effettuato. Accedi al sito nel browser, attiva «Cookie del browser (18+)» e riprova.", "Esto requiere una cuenta con sesión iniciada. Inicia sesión en el sitio en tu navegador, activa «Cookies del navegador (18+)» y reinténtalo."]),
    ("This one needs a signed-in account, and the cookies didn't help. Check that you're signed in to the site in the selected browser.", ["Тут потрібен вхід в акаунт, і cookies не допомогли. Перевірте, що ви увійшли на сайт у вибраному браузері.", "Hierfür ist ein angemeldetes Konto nötig, und die Cookies haben nicht geholfen. Prüfe, ob du im gewählten Browser auf der Seite angemeldet bist.", "Qui serve un account con accesso effettuato, e i cookie non sono bastati. Verifica di aver effettuato l'accesso al sito nel browser selezionato.", "Esto requiere una cuenta con sesión iniciada, y las cookies no sirvieron. Comprueba que has iniciado sesión en el sitio en el navegador seleccionado."]),
    ("TikTok won't show this post: it was deleted, or it's private or not available in your country.", ["TikTok не показує цей допис: його видалено, або він приватний чи недоступний у вашій країні.", "TikTok zeigt diesen Beitrag nicht an: Er wurde gelöscht, ist privat oder in deinem Land nicht verfügbar.", "TikTok non mostra questo post: è stato eliminato, oppure è privato o non disponibile nel tuo paese.", "TikTok no muestra esta publicación: se eliminó, o es privada o no está disponible en tu país."]),
    ("Nothing to download was found at this link: no video, photos or GIFs.", ["За цим посиланням не знайдено нічого для завантаження: ні відео, ні фото, ні GIF.", "Unter diesem Link wurde nichts zum Herunterladen gefunden: weder Video noch Fotos oder GIFs.", "A questo link non è stato trovato nulla da scaricare: né video, né foto, né GIF.", "No se encontró nada para descargar en este enlace: ni vídeo, ni fotos, ni GIF."]),
    ("Waiting for the yt-dlp update…", ["Очікування оновлення yt-dlp…", "Warte auf das yt-dlp-Update…", "In attesa dell'aggiornamento di yt-dlp…", "Esperando la actualización de yt-dlp…"]),
    ("This post has no video.", ["У цьому дописі немає відео.", "Dieser Beitrag enthält kein Video.", "Questo post non contiene video.", "Esta publicación no tiene vídeo."]),
    ("This video is private.", ["Це відео приватне.", "Dieses Video ist privat.", "Questo video è privato.", "Este vídeo es privado."]),
    ("This video is unavailable.", ["Це відео недоступне.", "Dieses Video ist nicht verfügbar.", "Questo video non è disponibile.", "Este vídeo no está disponible."]),
    ("This link isn't supported.", ["Це посилання не підтримується.", "Dieser Link wird nicht unterstützt.", "Questo link non è supportato.", "Este enlace no es compatible."]),
    ("Network problem. Check your internet connection and retry.", ["Проблема з мережею. Перевірте з'єднання з інтернетом і повторіть.", "Netzwerkproblem. Prüfe deine Internetverbindung und versuche es erneut.", "Problema di rete. Controlla la connessione a Internet e riprova.", "Problema de red. Comprueba tu conexión a Internet y reinténtalo."]),
    ("Download failed.", ["Не вдалося завантажити.", "Download fehlgeschlagen.", "Download non riuscito.", "Error de descarga."]),
    ("{} returned no information for this link.", ["{} не повернув відомостей про це посилання.", "{} hat keine Informationen zu diesem Link geliefert.", "{} non ha restituito informazioni per questo link.", "{} no devolvió información sobre este enlace."]),
    ("{} couldn't read this link.", ["{} не зміг прочитати це посилання.", "{} konnte diesen Link nicht lesen.", "{} non è riuscito a leggere questo link.", "{} no pudo leer este enlace."]),
    ("{} stopped unexpectedly.", ["{} несподівано зупинився.", "{} wurde unerwartet beendet.", "{} si è interrotto in modo imprevisto.", "{} se detuvo inesperadamente."]),
    ("Couldn't start {}: {}", ["Не вдалося запустити {}: {}", "{} konnte nicht gestartet werden: {}", "Impossibile avviare {}: {}", "No se pudo iniciar {}: {}"]),
    // sign-in
    ("Sign in in the browser window that opened. It closes by itself once you're signed in.", ["Увійдіть в акаунт у вікні браузера, що відкрилося. Воно закриється саме, щойно ви ввійдете.", "Melde dich im geöffneten Browserfenster an. Es schließt sich von selbst, sobald du angemeldet bist.", "Accedi nella finestra del browser che si è aperta. Si chiuderà da sola appena avrai effettuato l'accesso.", "Inicia sesión en la ventana del navegador que se abrió. Se cerrará sola en cuanto hayas iniciado sesión."]),
    ("Signed in. Failed downloads can now be retried.", ["Вхід виконано. Невдалі завантаження тепер можна повторити.", "Angemeldet. Fehlgeschlagene Downloads können jetzt wiederholt werden.", "Accesso effettuato. Ora puoi riprovare i download non riusciti.", "Sesión iniciada. Ya puedes reintentar las descargas fallidas."]),
    ("Signed out. The saved sign-in was deleted.", ["Ви вийшли. Збережений вхід видалено.", "Abgemeldet. Die gespeicherte Anmeldung wurde gelöscht.", "Disconnesso. L'accesso salvato è stato eliminato.", "Sesión cerrada. Se eliminó el inicio de sesión guardado."]),
    ("Sign in in the Firefox window that opened, then close that window.", ["Увійдіть в акаунт у вікні Firefox, що відкрилося, а потім закрийте це вікно.", "Melde dich im geöffneten Firefox-Fenster an und schließe das Fenster danach.", "Accedi nella finestra di Firefox che si è aperta, poi chiudi quella finestra.", "Inicia sesión en la ventana de Firefox que se abrió y luego cierra esa ventana."]),
    ("No supported browser was found on this computer.", ["На цьому комп'ютері не знайдено підтримуваного браузера.", "Auf diesem Computer wurde kein unterstützter Browser gefunden.", "Su questo computer non è stato trovato alcun browser supportato.", "No se encontró ningún navegador compatible en este equipo."]),
    ("Couldn't read the cookies from Firefox.", ["Не вдалося прочитати cookies із Firefox.", "Die Cookies aus Firefox konnten nicht gelesen werden.", "Impossibile leggere i cookie da Firefox.", "No se pudieron leer las cookies de Firefox."]),
    ("The browser window was closed before sign-in finished.", ["Вікно браузера закрили до завершення входу.", "Das Browserfenster wurde geschlossen, bevor die Anmeldung abgeschlossen war.", "La finestra del browser è stata chiusa prima del completamento dell'accesso.", "La ventana del navegador se cerró antes de terminar el inicio de sesión."]),
    ("Sign-in cancelled.", ["Вхід скасовано.", "Anmeldung abgebrochen.", "Accesso annullato.", "Inicio de sesión cancelado."]),
    ("Sign-in took too long and was stopped.", ["Вхід тривав надто довго, тому його зупинено.", "Die Anmeldung hat zu lange gedauert und wurde beendet.", "L'accesso ha richiesto troppo tempo ed è stato interrotto.", "El inicio de sesión tardó demasiado y se detuvo."]),
    ("Couldn't connect to the browser.", ["Не вдалося з'єднатися з браузером.", "Verbindung zum Browser fehlgeschlagen.", "Impossibile connettersi al browser.", "No se pudo conectar con el navegador."]),
    // photos and GIFs
    ("No photos or GIFs found at this link. For a video, switch to Video.", ["За цим посиланням не знайдено фото чи GIF. Для відео перемкніть на «Відео».", "Unter diesem Link wurden keine Fotos oder GIFs gefunden. Für ein Video wechsle zu „Video“.", "Nessuna foto o GIF trovata a questo link. Per un video, passa a «Video».", "No se encontraron fotos ni GIF en este enlace. Para un vídeo, cambia a «Vídeo»."]),
    ("The files were downloaded but couldn't be moved into the folder.", ["Файли завантажено, але не вдалося перемістити їх у папку.", "Die Dateien wurden geladen, konnten aber nicht in den Ordner verschoben werden.", "I file sono stati scaricati ma non è stato possibile spostarli nella cartella.", "Los archivos se descargaron, pero no se pudieron mover a la carpeta."]),
    ("Post not found, or it isn't public.", ["Допис не знайдено або він не публічний.", "Beitrag nicht gefunden oder nicht öffentlich.", "Post non trovato, oppure non è pubblico.", "Publicación no encontrada, o no es pública."]),
    ("This link isn't supported for photos.", ["Це посилання не підтримується для фото.", "Dieser Link wird für Fotos nicht unterstützt.", "Questo link non è supportato per le foto.", "Este enlace no es compatible para fotos."]),
    ("Can't create a folder in {}: {}", ["Не вдалося створити папку в {}: {}", "In {} kann kein Ordner erstellt werden: {}", "Impossibile creare una cartella in {}: {}", "No se puede crear una carpeta en {}: {}"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        for (i, (en, tr)) in TABLE.iter().enumerate() {
            assert!(!TABLE[..i].iter().any(|(k, _)| k == en), "duplicate: {en}");
            for t in tr {
                assert!(!t.trim().is_empty(), "empty translation for: {en}");
                assert_eq!(en.matches("{}").count(), t.matches("{}").count(), "placeholders differ: {en}");
            }
        }
    }

    /// Every text passed to tr()/trf() anywhere in the code must have a row in the table.
    #[test]
    fn every_used_text_is_translated() {
        let sources = [include_str!("main.rs"), include_str!("ytdlp.rs"), include_str!("gallery.rs"), include_str!("deps.rs"), include_str!("signin.rs")];
        let mut found = 0;
        for src in sources {
            for marker in ["tr(\"", "trf(\""] {
                for (pos, _) in src.match_indices(marker) {
                    // Skip longer identifiers that merely end in "tr".
                    let before = src[..pos].chars().last().unwrap_or(' ');
                    if before.is_alphanumeric() || before == '_' {
                        continue;
                    }
                    let rest = &src[pos + marker.len()..];
                    let text = &rest[..rest.find('"').unwrap()];
                    assert!(TABLE.iter().any(|(k, _)| *k == text), "no translation for: {text}");
                    found += 1;
                }
            }
        }
        assert!(found > 30, "expected to find the translated texts, found {found}");
    }

    #[test]
    fn lookup_and_fill() {
        assert_eq!(lookup(0, "Saved"), "Saved");
        assert_eq!(lookup(1, "Saved"), "Збережено");
        assert_eq!(lookup(2, "Cancelled"), "Abgebrochen");
        assert_eq!(lookup(3, "not in the table"), "not in the table");
        assert_eq!(fill(lookup(1, "{} of {}"), &["1 MB", "5 MB"]), "1 MB з 5 MB");
        assert_eq!(fill(lookup(2, "{} left"), &["0:14"]), "noch 0:14");
        assert_eq!((index_of("uk-UA"), index_of("de_DE.UTF-8"), index_of("fr"), index_of("ES")), (1, 2, 0, 4));
    }
}
